//! Portable guest instances. The host supplies an inspected release and
//! retains authority over each effect and each referenced service revision.
pub mod admission;
pub mod files;
pub mod helper;
pub mod publications;
pub mod selections;
pub mod worker;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    io,
};
use worker::Worker;

#[derive(Serialize)]
pub struct Shortcut {
    pub id: u32,
    pub label: String,
}

#[derive(Serialize)]
pub struct Start {
    available: Vec<String>,
    request: Option<Intent>,
    shortcuts: Vec<Shortcut>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub token: u64,
    pub schema: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Intent {
    pub action: String,
    pub input: Option<Item>,
    pub schema: String,
    pub scope: String,
}

#[derive(Serialize)]
pub struct Entry {
    pub target: Item,
    pub label: String,
}

#[derive(Serialize)]
pub enum Input {
    Open(Start),
    Change((u32, String)),
    Activate(u32),
    Reply(Outcome),
}

#[derive(Serialize)]
pub enum Outcome {
    Image(selections::Dimensions),
    Price(selections::UnitPrice),
    Stock((u32, u32)),
    Entries(Vec<Entry>),
    Files(files::FilePage),
    Content(String),
    Completed(Option<Item>),
    Refused(String),
}

#[derive(Deserialize)]
pub struct Field {
    pub id: u32,
    pub label: String,
    pub value: String,
}

#[derive(Deserialize)]
pub enum Control {
    Label(String),
    TextField(Field),
    Button((u32, String)),
}

impl Control {
    pub fn id(&self) -> Option<u32> {
        match self {
            Self::Label(_) => None,
            Self::TextField(field) => Some(field.id),
            Self::Button((id, _)) => Some(*id),
        }
    }
    fn text_len(&self) -> usize {
        match self {
            Self::Label(text) | Self::Button((_, text)) => text.len(),
            Self::TextField(field) => field.label.len() + 2 + field.value.len(),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub enum ScreeningAction {
    Quote,
    Admit,
    Status,
    Reconcile,
}

#[derive(Deserialize)]
pub struct ScreeningRequest {
    pub action: ScreeningAction,
    pub target: Item,
}

#[derive(Deserialize)]
pub enum Effect {
    Image(selections::ImageRequest),
    Price(u32),
    Order(selections::OrderRequest),
    Recordings,
    Screening(ScreeningRequest),
    Present(Item),
    StartJob,
    Invoke(Intent),
    ListItems,
    Files(files::FileRequest),
    Finish(Option<Item>),
    Editions(publications::EditionRequest),
    Reading(publications::ReadingRequest),
    ReadText(Item),
    Navigate(u32),
    Overview,
    SaveText {
        previous: Option<Item>,
        value: String,
    },
}

#[derive(Deserialize, Default)]
struct Frame {
    state: Vec<u8>,
    controls: Vec<Control>,
    proposal: Option<Effect>,
}

impl Frame {
    fn valid(&self, input: &Input) -> bool {
        let mut ids = HashSet::new();
        self.state.len() <= 16384
            && self.controls.len() <= 64
            && (self.proposal.is_none() || matches!(input, Input::Activate(_)))
            && self
                .controls
                .iter()
                .all(|c| c.id().is_none_or(|id| ids.insert(id)) && c.text_len() <= 4096)
            && match &self.proposal {
                Some(Effect::SaveText { previous, value }) => {
                    previous.as_ref().is_none_or(|p| p.schema == "text/plain")
                        && value.len() <= 4096
                }
                _ => true,
            }
    }
}

pub struct Features(Vec<String>);

impl Features {
    pub fn negotiate(
        required: Vec<String>,
        optional: Vec<String>,
        supported: &[&str],
    ) -> io::Result<Self> {
        if required.iter().any(|f| !supported.contains(&f.as_str())) {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let mut available = Vec::new();
        for mut feature in required.into_iter().chain(optional) {
            if supported.contains(&feature.as_str()) {
                let first = feature.get_mut(..1).ok_or(io::ErrorKind::InvalidInput)?;
                first.make_ascii_uppercase();
                available.push(feature);
            }
        }
        Ok(Self(available))
    }

    fn supports(&self, effect: &Effect) -> bool {
        let feature = match effect {
            Effect::Image(selections::ImageRequest::SaveRecipe) => {
                return self.0.iter().any(|f| f == "Images")
                    && self.0.iter().any(|f| f == "Recipes");
            }
            Effect::Image(_) => "Images",
            Effect::Price(_) => "Prices",
            Effect::Order(_) => "Orders",
            Effect::Navigate(_) | Effect::Overview => "Navigation",
            Effect::Recordings => "Recordings",
            Effect::Screening(_) => "Screening",
            Effect::Present(_) => "Presentation",
            Effect::StartJob => "Jobs",
            Effect::ListItems => "Library",
            Effect::Files(request) if request.action.organizes() => {
                return self.0.iter().any(|f| f == "Files")
                    && self.0.iter().any(|f| f == "Organize");
            }
            Effect::Files(_) => "Files",
            Effect::Invoke(_) => "Intents",
            Effect::ReadText(_) | Effect::SaveText { .. } => "Text",
            Effect::Editions(_) => "Editions",
            Effect::Reading(_) => "Reading",
            Effect::Finish(_) => return true,
        };
        self.0.iter().any(|f| f == feature)
    }
}

// Start each instance in a fresh token range, even across host restarts.
// A guess never confers authority outside this instance's own bindings.
struct References<R> {
    next: u64,
    entries: HashMap<u64, (String, R)>,
}

impl<R> References<R> {
    fn new() -> io::Result<Self> {
        let mut seed = [0; 8];
        getrandom::getrandom(&mut seed).map_err(|_| io::Error::other("missing OS randomness"))?;
        Ok(Self {
            next: u64::from_le_bytes(seed) >> 1,
            entries: HashMap::new(),
        })
    }
    fn bind(&mut self, schema: String, value: R) -> Item {
        self.next += 1;
        let token = self.next;
        self.entries.insert(token, (schema.clone(), value));
        Item { token, schema }
    }
    fn resolve(&self, item: &Item) -> Option<&R> {
        let (schema, value) = self.entries.get(&item.token)?;
        (schema == &item.schema).then_some(value)
    }
}

pub struct Instance<P, R> {
    pub pin: P,
    worker: Worker,
    features: Features,
    frame: Frame,
    generation: u64,
    pending: bool,
    references: References<R>,
}

impl<P, R> Instance<P, R> {
    pub fn open(
        pin: P,
        release: Vec<u8>,
        features: Features,
        state: Vec<u8>,
        shortcuts: Vec<Shortcut>,
        request: Option<(Intent, Option<R>)>,
    ) -> io::Result<Self> {
        if state.len() > 16384 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut references = References::new()?;
        let request = match request {
            Some((mut intent, input)) => {
                intent.input = match (intent.input, input) {
                    (Some(item), Some(resource)) if item.schema == intent.schema => {
                        Some(references.bind(item.schema, resource))
                    }
                    (None, None) => None,
                    _ => return Err(io::ErrorKind::InvalidInput.into()),
                };
                Some(intent)
            }
            None => None,
        };
        let available = features.0.clone();
        let mut app = Self {
            pin,
            features,
            references,
            worker: Worker::spawn(&release)?,
            frame: Frame {
                state,
                ..Default::default()
            },
            generation: 0,
            pending: false,
        };
        app.send(
            0,
            Input::Open(Start {
                available,
                request,
                shortcuts,
            }),
        )?;
        Ok(app)
    }
    pub fn bind(&mut self, schema: String, resource: R) -> Item {
        self.references.bind(schema, resource)
    }
    pub fn resolve(&self, item: &Item) -> Option<&R> {
        if !self.live() {
            return None;
        }
        self.references.resolve(item)
    }
    pub fn holds(&self, resource: &R) -> bool
    where
        R: PartialEq,
    {
        self.live() && self.references.entries.values().any(|(_, r)| r == resource)
    }
    pub fn revoke_all(&mut self) {
        self.references.entries.clear();
    }
    pub fn waiting(&self) -> bool {
        self.pending
    }
    pub fn watch(&self) -> io::Result<worker::Watch> {
        self.worker.watch()
    }
    pub fn supports(&self, feature: &str) -> bool {
        self.features.0.iter().any(|f| f == feature)
    }
    pub fn live(&self) -> bool {
        self.worker.idle()
    }
    pub fn state(&self) -> &[u8] {
        &self.frame.state
    }
    pub fn controls(&self) -> &[Control] {
        &self.frame.controls
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn send(&mut self, generation: u64, input: Input) -> io::Result<Option<Effect>> {
        if generation != self.generation
            || !accepts(&self.frame.controls, generation, self.pending, &input)
        {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let result = self.turn(input);
        if result.is_err() {
            self.worker.stop();
            self.pending = false;
            self.revoke_all();
        }
        result
    }

    fn turn(&mut self, input: Input) -> io::Result<Option<Effect>> {
        let result: Result<Frame, String> = self.worker.call(&(&self.frame.state, &input))?;
        let mut frame = result.map_err(|_| io::ErrorKind::InvalidData)?;
        if !frame.valid(&input) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let effect = frame.proposal.take();
        self.pending = effect.is_some();
        self.frame = frame;
        self.generation += 1;
        if effect.as_ref().is_some_and(|e| !self.features.supports(e)) {
            // A reply cannot itself propose another effect.
            return self.turn(Input::Reply(Outcome::Refused("Unavailable".into())));
        }
        Ok(effect)
    }
}

fn accepts(controls: &[Control], generation: u64, pending: bool, input: &Input) -> bool {
    if generation == 0 {
        return matches!(input, Input::Open(_));
    }
    if pending {
        return matches!(input, Input::Reply(_));
    }
    match input {
        Input::Change((id, text)) => {
            text.len() <= 4000
                && controls
                    .iter()
                    .any(|c| matches!(c,Control::TextField(f) if f.id==*id))
        }
        Input::Activate(id) => controls
            .iter()
            .any(|c| matches!(c,Control::Button((b,_)) if b==id)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_local_to_one_instance_and_schema() {
        let mut editor = References::new().unwrap();
        let mut caller = References::new().unwrap();
        let item = editor.bind("text/plain".into(), 7);
        let returned = caller.bind("text/plain".into(), 7);
        assert_ne!(item, returned);
        assert_eq!(editor.resolve(&item), Some(&7));
        assert_eq!(caller.resolve(&item), None);
        assert_eq!(
            editor.resolve(&Item {
                token: item.token,
                schema: "audio/ogg".into()
            }),
            None
        );
        editor.entries.clear();
        assert_eq!(editor.resolve(&item), None);
        assert_eq!(caller.resolve(&returned), Some(&7));
    }

    #[test]
    fn unavailable_requirements_prevent_opening() {
        let required = vec!["intents".into()];
        assert!(Features::negotiate(required.clone(), vec![], &[]).is_err());
        let features = Features::negotiate(required, vec!["jobs".into()], &["intents"]).unwrap();
        assert!(!features.supports(&Effect::StartJob));
        assert!(!features.supports(&Effect::Overview));
    }

    #[test]
    fn selection_does_not_confer_write_or_spending_authority() {
        use selections::{ImageRequest, OrderRequest};
        let supported = ["images", "recipes", "prices", "orders"];
        let features = |names: &[&str]| {
            Features::negotiate(
                names.iter().map(|s| s.to_string()).collect(),
                vec![],
                &supported,
            )
            .unwrap()
        };
        let save = Effect::Image(ImageRequest::SaveRecipe);
        let read = features(&["images", "prices"]);
        assert!(read.supports(&Effect::Image(ImageRequest::Select)));
        assert!(!read.supports(&save));
        assert!(!features(&["recipes"]).supports(&save));
        assert!(features(&["images", "recipes"]).supports(&save));
        assert!(read.supports(&Effect::Price(7)));
        for request in [
            OrderRequest::Stock(7),
            OrderRequest::Reserve(7),
            OrderRequest::Purchase,
            OrderRequest::Cancel,
            OrderRequest::Reconcile,
        ] {
            let order = Effect::Order(request);
            assert!(!read.supports(&order));
            assert!(features(&["orders"]).supports(&order));
        }
    }

    #[test]
    fn file_organization_requires_both_features() {
        use files::{FileAction::*, FileRequest};
        let request = |action| {
            Effect::Files(FileRequest {
                action,
                target: None,
            })
        };
        let features = |names: &[&str]| {
            Features::negotiate(vec![], vec!["files".into(), "organize".into()], names).unwrap()
        };
        let viewer = features(&["files"]);
        let organizer = features(&["files", "organize"]);
        for action in [Browse, Unlock, Play, Download, OpenLink] {
            assert!(viewer.supports(&request(action)));
            assert!(!features(&[]).supports(&request(action)));
        }
        for action in [
            Setup, Shares, Share, Save, Replace, Retain, Retry, Withdraw, Link,
        ] {
            assert!(!viewer.supports(&request(action)));
            assert!(!features(&["organize"]).supports(&request(action)));
            assert!(organizer.supports(&request(action)));
        }
    }

    #[test]
    fn reject_invalid_frames_and_unsolicited_effects() {
        let mut frame = Frame {
            controls: vec![
                Control::Button((9, "Save".into())),
                Control::Label("a".into()),
            ],
            ..Frame::default()
        };
        let input = Input::Change((7, "Friday".into()));
        assert!(frame.valid(&input));
        frame.proposal = Some(Effect::Overview);
        assert!(!frame.valid(&input));
        frame.proposal = None;
        frame.controls.push(Control::TextField(Field {
            id: 9,
            label: String::new(),
            value: String::new(),
        }));
        assert!(!frame.valid(&input));
        frame.controls.clear();
        frame.state.resize(16385, 0);
        assert!(!frame.valid(&input));
    }

    #[test]
    fn only_one_reply_and_only_matching_control_kinds() {
        let controls = [Control::Button((9, "Save".into()))];
        let reply = Input::Reply(Outcome::Refused("Denied".into()));
        assert!(accepts(&controls, 2, true, &reply));
        assert!(!accepts(&controls, 2, false, &reply));
        assert!(!accepts(
            &controls,
            1,
            false,
            &Input::Change((9, "Friday".into()))
        ));
        assert!(!accepts(&controls, 2, true, &Input::Activate(9)));
        assert!(!accepts(&controls, 1, false, &Input::Activate(7)));
    }
}
