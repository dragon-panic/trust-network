//! Portable guest instances. The host supplies an inspected release and
//! retains authority over each effect and each referenced service revision.
pub mod admission;
pub mod child_io;
pub mod files;
pub mod helper;
pub mod publications;
pub mod selections;
mod view;
pub mod worker;
use admission::{Declaration, Operation, Package};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io};
pub use view::{Control, Field, Group, GroupKind, validate_controls};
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
    Work(publications::AcceptedWork),
    Edition((String, Vec<Shortcut>)),
    Image(selections::Dimensions),
    Price(selections::UnitPrice),
    Stock((u32, u32)),
    Entries(Vec<Entry>),
    Files(files::FilePage),
    Content(String),
    Address(String),
    Completed(Option<Item>),
    Refused(String),
}

#[derive(Deserialize)]
pub enum Effect {
    Image(selections::ImageRequest),
    Price(u32),
    Order(selections::OrderRequest),
    Recordings,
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
        self.state.len() <= 16384
            && (self.proposal.is_none() || matches!(input, Input::Activate(_)))
            && validate_controls(&self.controls)
            && match &self.proposal {
                Some(Effect::SaveText { previous, value }) => {
                    previous.as_ref().is_none_or(|p| p.schema == "text/plain")
                        && value.len() <= 4096
                }
                _ => true,
            }
    }
}

/// Host implementation support, independent of the guest's signed requests.
pub struct Support<'a> {
    pub features: &'a [&'a str],
    pub operations: &'a [Operation],
}

struct Features {
    available: Vec<String>,
    requested: Vec<Operation>,
    permitted: Vec<Operation>,
}

impl Features {
    fn negotiate(declaration: Declaration, support: Support<'_>) -> io::Result<Self> {
        if !declaration.compatible(support.features, support.operations) {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let requested: Vec<_> = declaration
            .permissions
            .into_iter()
            .flat_map(|limits| limits.required.into_iter().chain(limits.optional))
            .map(|(op, _)| op)
            .collect();
        let permitted = requested
            .iter()
            .copied()
            .filter(|op| {
                support.features.contains(&op.feature()) && support.operations.contains(op)
            })
            .collect();
        let supported = support.features;
        let required = declaration.features;
        let optional = declaration.optional;
        let mut available = Vec::new();
        for mut feature in required.into_iter().chain(optional) {
            if supported.contains(&feature.as_str()) {
                let first = feature.get_mut(..1).ok_or(io::ErrorKind::InvalidInput)?;
                first.make_ascii_uppercase();
                available.push(feature);
            }
        }
        Ok(Self {
            available,
            requested,
            permitted,
        })
    }

    fn check_operation(&self, op: Operation) -> Result<(), &'static str> {
        if !self.requested.contains(&op) {
            return Err("Denied");
        }
        self.permitted
            .contains(&op)
            .then_some(())
            .ok_or("Unavailable")
    }

    fn operation(&self, effect: &Effect) -> Option<Operation> {
        match effect {
            Effect::ReadText(_) if self.requested.contains(&Operation::ReadSnapshot) => {
                Some(Operation::ReadSnapshot)
            }
            Effect::ReadText(_) => Some(Operation::ReadText),
            Effect::SaveText { previous: None, .. } => Some(Operation::CreateText),
            Effect::SaveText {
                previous: Some(_), ..
            } => Some(Operation::ReviseText),
            Effect::ListItems => Some(Operation::ListItems),
            Effect::Finish(Some(item)) if item.schema == "text/plain" => {
                Some(Operation::ReturnReference)
            }
            _ => None,
        }
    }

    fn check(&self, effect: &Effect) -> Result<(), &'static str> {
        if let Some(operation) = self.operation(effect) {
            if matches!(effect, Effect::ReadText(item) if item.schema != "text/plain") {
                return Err("Denied");
            }
            return self.check_operation(operation);
        }
        let feature = match effect {
            Effect::ReadText(_) | Effect::SaveText { .. } | Effect::ListItems => {
                return Err("Denied");
            }
            Effect::Finish(_) => return Ok(()),
            Effect::Image(selections::ImageRequest::SaveRecipe) if !self.has("Recipes") => {
                return Err("Unavailable");
            }
            Effect::Image(_) => "Images",
            Effect::Price(_) => "Prices",
            Effect::Order(_) => "Orders",
            Effect::Navigate(_) | Effect::Overview => "Navigation",
            Effect::Recordings => "Recordings",
            Effect::Present(_) => "Presentation",
            Effect::StartJob => "Jobs",
            Effect::Files(request) if request.action.organizes() && !self.has("Organize") => {
                return Err("Unavailable");
            }
            Effect::Files(_) => "Files",
            Effect::Invoke(_) => "Intents",
            Effect::Editions(_) => "Editions",
            Effect::Reading(_) => "Reading",
        };
        self.has(feature).then_some(()).ok_or("Unavailable")
    }

    fn has(&self, feature: &str) -> bool {
        self.available.iter().any(|f| f == feature)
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

    fn check(&self, effect: &Effect) -> Result<(), &'static str> {
        let item = match effect {
            Effect::ReadText(item)
            | Effect::SaveText {
                previous: Some(item),
                ..
            } => item,
            Effect::Finish(Some(item)) if item.schema == "text/plain" => item,
            _ => return Ok(()),
        };
        self.resolve(item).map(|_| ()).ok_or("Denied")
    }
}

pub struct Instance<P, R> {
    pub pin: P,
    worker: Worker,
    features: Features,
    frame: Frame,
    generation: u64,
    pending: bool,
    refusal: Option<(&'static str, Option<Operation>)>,
    references: References<R>,
}

impl<P, R> Instance<P, R> {
    pub fn open(
        pin: P,
        release: Vec<u8>,
        support: Support<'_>,
        state: Vec<u8>,
        shortcuts: Vec<Shortcut>,
        request: Option<(Intent, Option<R>)>,
    ) -> io::Result<Self> {
        if state.len() > 16384 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // Negotiate from the same immutable bytes that the installed worker
        // independently admits. A second declaration cannot widen the release.
        let features = Features::negotiate(Package::parse(&release)?.declaration, support)?;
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
        let available = features.available.clone();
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
            refusal: None,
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
    /// A local refusal in the last turn remains visible even if the guest
    /// chooses to omit it from its controls.
    pub fn refusal(&self) -> Option<&'static str> {
        self.refusal.map(|(reason, _)| reason)
    }
    pub fn refused_operation(&self) -> Option<Operation> {
        self.refusal.and_then(|(_, operation)| operation)
    }
    pub fn requested(&self, operation: Operation) -> bool {
        self.features.requested.contains(&operation)
    }
    pub fn watch(&self) -> io::Result<worker::Watch> {
        self.worker.watch()
    }
    pub fn supports(&self, feature: &str) -> bool {
        self.features.has(feature)
    }
    /// The live instance can propose this operation. The host still checks
    /// the actual resource, current policy and approval before dispatch.
    pub fn permits(&self, operation: Operation) -> bool {
        self.live() && self.features.permitted.contains(&operation)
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
        if !accepts(
            &self.frame.controls,
            self.generation,
            generation,
            self.pending,
            &input,
        ) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.refusal = None;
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
        if let Some(proposal) = &effect
            && let Err(reason) = self
                .features
                .check(proposal)
                .and_then(|()| self.references.check(proposal))
        {
            self.refusal = Some((reason, self.features.operation(proposal)));
            // A reply cannot itself propose another effect.
            return self.turn(Input::Reply(Outcome::Refused(reason.into())));
        }
        Ok(effect)
    }
}

fn accepts(
    controls: &[Control],
    current: u64,
    generation: u64,
    pending: bool,
    input: &Input,
) -> bool {
    if generation != current {
        return false;
    }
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
                    .filter_map(Control::editable)
                    .any(|field| field.id == *id)
        }
        Input::Activate(id) => controls
            .iter()
            .any(|c| matches!(c, Control::Button((button, _)) if button == id)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Features {
        fn supports(&self, effect: &Effect) -> bool {
            self.check(effect).is_ok()
        }
    }

    fn negotiate(
        required: Vec<String>,
        optional: Vec<String>,
        supported: &[&str],
    ) -> io::Result<Features> {
        let mut declaration = admission::tests::fixture();
        declaration["features"] = serde_json::json!(required);
        declaration["optional"] = serde_json::json!(optional);
        let d = serde_json::from_value(declaration)?;
        Features::negotiate(
            d,
            Support {
                features: supported,
                operations: &[],
            },
        )
    }

    #[test]
    fn tokens_are_local_to_one_instance_and_schema() {
        let mut editor = References::new().unwrap();
        let mut caller = References::new().unwrap();
        let item = editor.bind("text/plain".into(), 7);
        let returned = caller.bind("text/plain".into(), 7);
        assert_ne!(item, returned);
        assert_eq!(editor.resolve(&item), Some(&7));
        let read = Effect::ReadText(item.clone());
        assert_eq!(editor.check(&read), Ok(()));
        assert_eq!(caller.check(&read), Err("Denied"));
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
        assert_eq!(editor.check(&read), Err("Denied"));
        assert_eq!(caller.resolve(&returned), Some(&7));
    }

    #[test]
    fn text_operations_are_independent_even_with_every_feature_available() {
        use serde_json::json;
        let mut declaration = admission::tests::fixture();
        declaration["features"] = json!(["library"]);
        declaration["optional"] = json!(["text"]);
        declaration["offers"] = json!([["edit", "text/plain", "text/plain"]]);
        declaration["permissions"] = json!({
            "profile":"application-runtime/1",
            "required":[["read-text","selected"]],
            "optional":[["create-text","collection"]]
        });
        let bytes = admission::tests::envelope(&declaration);
        let negotiate = |features: &[&str], operations: &[Operation]| {
            Features::negotiate(
                Package::parse(&bytes)?.declaration,
                Support {
                    features,
                    operations,
                },
            )
        };
        let both = ["text", "library"];
        assert!(matches!(negotiate(&both, &[]), Err(e) if e.kind() == io::ErrorKind::Unsupported));
        assert!(negotiate(&["library"], &Operation::ALL).is_err());
        let read = negotiate(&both, &[Operation::ReadText]).unwrap();
        let item = Item {
            token: 1,
            schema: "text/plain".into(),
        };
        let create = Effect::SaveText {
            previous: None,
            value: "Friday".into(),
        };
        assert_eq!(read.check(&Effect::ReadText(item.clone())), Ok(()));
        assert_eq!(read.check(&create), Err("Unavailable"));
        let available = negotiate(&both, &Operation::ALL).unwrap();
        assert_eq!(available.check(&create), Ok(()));
        for proposal in [
            Effect::SaveText {
                previous: Some(item.clone()),
                value: "Saturday".into(),
            },
            Effect::Finish(Some(item)),
            Effect::ListItems,
        ] {
            assert_eq!(available.check(&proposal), Err("Denied"));
        }
    }

    #[test]
    fn unavailable_requirements_prevent_opening() {
        let required = vec!["intents".into()];
        assert!(negotiate(required.clone(), vec![], &[]).is_err());
        let features = negotiate(required, vec!["jobs".into()], &["intents"]).unwrap();
        assert!(!features.supports(&Effect::StartJob));
        assert!(!features.supports(&Effect::Overview));
    }

    #[test]
    fn reject_other_worlds_and_missing_bindings_before_starting_a_worker() {
        let open = |declaration: &serde_json::Value| {
            Instance::<(), ()>::open(
                (),
                admission::tests::envelope(declaration),
                Support {
                    features: &[],
                    operations: &[],
                },
                b"private draft".to_vec(),
                Vec::new(),
                None,
            )
            .err()
            .expect("incompatible guest")
            .kind()
        };
        let mut declaration = admission::tests::fixture();
        declaration["interface"] = serde_json::json!("tn:host-trial@0.9.0");
        assert_eq!(open(&declaration), io::ErrorKind::InvalidData);
        let mut declaration = admission::tests::fixture();
        declaration["features"] = serde_json::json!(["editions"]);
        assert_eq!(open(&declaration), io::ErrorKind::Unsupported);
    }

    #[test]
    fn selection_does_not_confer_write_or_spending_authority() {
        use selections::{ImageRequest, OrderRequest};
        let supported = ["images", "recipes", "prices", "orders"];
        let features = |names: &[&str]| {
            negotiate(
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
            negotiate(vec![], vec!["files".into(), "organize".into()], names).unwrap()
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
    fn inputs_belong_to_the_current_generation_and_control_kind() {
        let field = |id| Field {
            id,
            label: String::new(),
            value: String::new(),
        };
        let controls = [
            Control::Button((9, "Save".into())),
            Control::Multiline(field(10)),
            Control::Address(Field {
                value: "ids:sample".into(),
                ..field(11)
            }),
        ];
        let change = |id| Input::Change((id, "Friday\n🌹".into()));
        let reply = Input::Reply(Outcome::Address("ids:sample".into()));
        let accept =
            |generation, pending, input: &Input| accepts(&controls, 2, generation, pending, input);
        assert!(accept(2, true, &reply));
        assert!(!accept(1, true, &reply));
        assert!(!accept(2, false, &reply));
        assert!(accept(2, false, &change(10)));
        assert!(accept(2, false, &Input::Activate(9)));
        assert!(!accept(1, false, &change(10)));
        assert!(!accept(1, false, &Input::Activate(9)));
        assert!(!accept(2, true, &Input::Activate(9)));
        assert!(!accept(2, false, &change(9)));
        assert!(!accept(2, false, &Input::Activate(10)));
        assert!(!accept(2, false, &Input::Activate(7)));
        assert!(!accept(2, false, &change(11)));
        assert!(!accept(2, false, &Input::Activate(11)));
    }
}
