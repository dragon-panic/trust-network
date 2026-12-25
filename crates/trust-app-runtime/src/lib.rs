//! Portable guest instances. The host supplies an inspected release and
//! retains authority over each effect and each referenced service revision.
pub mod a2ui;
pub mod admission;
pub mod child_io;
pub mod files;
pub mod helper;
pub mod messages;
pub mod publications;
pub mod resources;
pub mod selections;
mod view;
pub mod worker;
use admission::{Declaration, Operation, Package};
use messages::{Message, MessageInventory};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    io,
};
pub use view::{
    Binding, Control, Field, Group, GroupKind, PERSONAL_FEED, PublicPost, prepare_controls,
    valid_feed_name, validate_controls,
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

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplicationView {
    Installed,
    Updates,
    Permissions,
    Storage,
}

#[derive(Deserialize)]
pub enum ApplicationRequest {
    Show(ApplicationView),
    Inspect(Item),
    OpenLink(String),
}

#[derive(Deserialize)]
pub enum Effect {
    Manage(ApplicationRequest),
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
    bindings: Vec<Binding>,
    messages: Vec<Message>,
    proposal: Option<Effect>,
}

impl Frame {
    fn resolve_default(&mut self, inventory: Option<&MessageInventory>) -> bool {
        self.messages.is_empty()
            || inventory
                .is_some_and(|i| i.resolve(&mut self.controls, &self.messages, &[], "en-US"))
    }

    fn prepare(&mut self, shown: &Frame, input: &Input, shortcuts: &HashSet<u32>) -> bool {
        if self.state.len() > 16384
            || !prepare_controls(&mut self.controls, &self.bindings)
            || self
                .bindings
                .iter()
                .any(|b| matches!(b, Binding::Navigate((_, id)) if !shortcuts.contains(id)))
        {
            return false;
        }
        let Some(effect) = &self.proposal else {
            return true;
        };
        let Input::Activate(action) = input else {
            return false;
        };
        // A new view cannot supply or change the authority for its own effect.
        let binding = shown.bindings.iter().find(|b| b.action() == *action);
        match (binding, effect) {
            (Some(Binding::Navigate((_, id))), Effect::Navigate(target)) => {
                target == id && shortcuts.contains(id)
            }
            (
                Some(Binding::PublicPost(post)),
                Effect::Editions(publications::EditionRequest::Work(work)),
            ) => post.matches(&shown.controls, work),
            (Some(_), _) | (None, Effect::Navigate(_)) => false,
            (None, Effect::SaveText { previous, value }) => {
                previous
                    .as_ref()
                    .is_none_or(|p| p.schema == "text/plain" || p.schema == "tn/channel-draft/1")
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
            Effect::Invoke(intent)
                if intent.schema == "tn/channel/1" && intent.action == "Pick" =>
            {
                Some(Operation::ListChannels)
            }
            Effect::Invoke(intent) if intent.schema == "tn/channel/1" && intent.scope == "Read" => {
                Some(Operation::ViewChannel)
            }
            Effect::Invoke(intent) if intent.schema == "tn/channel-file/1" => {
                Some(Operation::SaveChannelFile)
            }
            Effect::Invoke(intent) if intent.schema == "tn/channel-write/1" => {
                Some(Operation::PostChannel)
            }
            Effect::Invoke(intent) if intent.schema == "tn/channel-view/1" => {
                Some(Operation::ViewChannel)
            }
            Effect::SaveText {
                previous: Some(item),
                ..
            } if item.schema == "tn/channel-draft/1" => Some(Operation::PostChannel),
            Effect::ReadText(_) if self.requested.contains(&Operation::ReadSnapshot) => {
                Some(Operation::ReadSnapshot)
            }
            Effect::ReadText(_) => Some(Operation::ReadText),
            Effect::SaveText { previous: None, .. } => Some(Operation::CreateText),
            Effect::SaveText {
                previous: Some(_), ..
            } => Some(Operation::ReviseText),
            Effect::ListItems => Some(Operation::ListItems),
            Effect::Manage(ApplicationRequest::Show(_)) => Some(Operation::ListApplications),
            Effect::Manage(_) => Some(Operation::ReviewApplication),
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
            Effect::ReadText(_)
            | Effect::SaveText { .. }
            | Effect::ListItems
            | Effect::Manage(_) => {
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
            // Private host panels use the intent shape without enabling
            // handler dispatch, inventory reads or release changes.
            Effect::Invoke(intent) if intent.schema.starts_with("tn/desktop/") => "Applications",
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
    _session: Option<std::fs::File>,
    features: Features,
    shortcuts: HashSet<u32>,
    inventory: Option<MessageInventory>,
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
        Self::launch(pin, release, support, state, shortcuts, request, None)
    }

    /// The session lock lives at least as long as the restricted worker.
    /// Only a participant installation has a shared lease on its selection.
    pub fn launch(
        pin: P,
        release: Vec<u8>,
        support: Support<'_>,
        state: Vec<u8>,
        shortcuts: Vec<Shortcut>,
        request: Option<(Intent, Option<R>)>,
        session: Option<std::fs::File>,
    ) -> io::Result<Self> {
        let shortcut_ids: HashSet<_> = shortcuts.iter().map(|s| s.id).collect();
        if state.len() > 16384 || shortcut_ids.len() != shortcuts.len() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        // Negotiate from the same immutable bytes that the installed worker
        // independently admits. A second declaration cannot widen the release.
        let mut declaration = Package::parse(&release)?.declaration;
        let inventory = declaration.inventory.take();
        let features = Features::negotiate(declaration, support)?;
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
            shortcuts: shortcut_ids,
            inventory,
            references,
            worker: if session.is_some() {
                Worker::reviewed(&release)?
            } else {
                Worker::spawn(&release)?
            },
            _session: session,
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
    pub fn scheduled(&self) -> Option<(u64, u64)> {
        self.worker.scheduled()
    }
    pub fn footprint(&self) -> Option<(u64, u64, usize)> {
        self.worker.footprint()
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
    pub fn bindings(&self) -> &[Binding] {
        &self.frame.bindings
    }
    pub fn inventory(&self) -> Option<&MessageInventory> {
        self.inventory.as_ref()
    }
    pub fn messages(&self) -> &[Message] {
        &self.frame.messages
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
        if !frame.prepare(&self.frame, &input, &self.shortcuts)
            || !frame.resolve_default(self.inventory())
        {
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
    fn channel_tokens_cannot_borrow_note_or_public_permissions() -> io::Result<()> {
        let mut references = References::new()?;
        let draft = references.bind("tn/channel-draft/1".into(), 7);
        let private = Effect::SaveText {
            previous: Some(draft.clone()),
            value: "Friday".into(),
        };
        let note = Effect::SaveText {
            previous: Some(Item {
                schema: "text/plain".into(),
                ..draft
            }),
            value: "Friday".into(),
        };
        let public = Effect::Editions(publications::EditionRequest::Reconcile);
        let policy = |features: &[&str], operations: &[Operation]| Features {
            available: features.iter().map(|f| (*f).into()).collect(),
            requested: operations.to_vec(),
            permitted: operations.to_vec(),
        };
        let composer = policy(
            &["Editions", "Intents", "Text"],
            &[Operation::ReviseText, Operation::ViewChannel],
        );
        assert!(composer.supports(&public) && composer.supports(&note));
        assert_eq!(composer.check(&private), Err("Denied"));
        assert_eq!(references.check(&note), Err("Denied"));
        let chat = policy(&["Intents"], &[Operation::PostChannel]);
        assert!(chat.supports(&private));
        assert!(!chat.supports(&note) && !chat.supports(&public));
        assert!(references.check(&private).is_ok());
        assert!(References::<u64>::new()?.check(&private).is_err());
        Ok(())
    }

    #[test]
    fn private_navigation_grants_no_inventory_or_handler_access() {
        let view = |schema: &str| {
            Effect::Invoke(Intent {
                action: "View".into(),
                input: None,
                schema: schema.into(),
                scope: "Reference".into(),
            })
        };
        let manager = Features {
            available: vec!["Applications".into()],
            requested: vec![],
            permitted: vec![],
        };
        let panel = view("tn/desktop/activity/1");
        assert!(manager.supports(&panel));
        assert!(!manager.supports(&view("text/plain")));
        assert_eq!(
            manager.check(&Effect::Manage(ApplicationRequest::Show(
                ApplicationView::Installed
            ))),
            Err("Denied")
        );
        let caller = negotiate(vec!["intents".into()], vec![], &["intents"]).unwrap();
        assert!(!caller.supports(&panel));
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
        declaration["interface"] = serde_json::json!("tn:host@0.10.0");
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
        let valid = |frame: &mut Frame| frame.prepare(&Frame::default(), &input, &HashSet::new());
        assert!(valid(&mut frame));
        frame.proposal = Some(Effect::Overview);
        assert!(!valid(&mut frame));
        frame.proposal = None;
        frame.controls.push(Control::TextField(Field {
            id: 9,
            label: String::new(),
            value: String::new(),
        }));
        assert!(!valid(&mut frame));
        frame.controls.clear();
        frame.state.resize(16385, 0);
        assert!(!valid(&mut frame));
    }

    #[test]
    fn navigation_requires_the_live_shortcut_bound_before_activation() {
        let shortcuts = HashSet::from([8, 9]);
        let mut shown = Frame {
            controls: vec![
                Control::Button((302, "Abrir".into())),
                Control::Button((301, "Abrir".into())),
            ],
            bindings: vec![Binding::Navigate((302, 8))],
            ..Frame::default()
        };
        let input = Input::Activate(302);
        assert!(!shown.prepare(&Frame::default(), &input, &HashSet::from([9])));
        assert!(shown.prepare(&Frame::default(), &input, &shortcuts));
        let mut next = Frame {
            controls: vec![Control::Button((302, "Moved".into()))],
            bindings: vec![Binding::Navigate((302, 9))],
            proposal: Some(Effect::Navigate(9)),
            ..Frame::default()
        };
        assert!(!next.prepare(&shown, &input, &shortcuts));
        next.proposal = Some(Effect::Navigate(8));
        assert!(next.prepare(&shown, &input, &shortcuts));
        assert!(!next.prepare(&shown, &Input::Activate(301), &shortcuts));
        assert!(!next.prepare(&shown, &input, &HashSet::from([9])));
        next.proposal = Some(Effect::Overview);
        assert!(!next.prepare(&shown, &input, &shortcuts));
    }

    #[test]
    fn public_activation_cannot_substitute_a_draft_destination_or_operation() {
        use publications::{EditionRequest, WorkSource, WriteWork};
        let mut shown: Frame = serde_json::from_value(serde_json::json!({
            "state": [], "proposal": null, "messages": [],
            "bindings": [{"PublicPost":{"action":12,"draft":53,"destination":"home"}}],
            "controls": [
                {"Group":{"kind":"PublicFeed","label":"Example","count":3}},
                {"Label":""}, {"Button":[12,""]},
                {"Multiline":{"id":53,"label":"","value":"Orchard\n🌹"}}
            ]
        }))
        .unwrap();
        let input = Input::Activate(12);
        let shortcuts = HashSet::new();
        assert!(shown.prepare(&Frame::default(), &input, &shortcuts));
        let work = || WriteWork {
            destination: "home".into(),
            entry_id: String::new(),
            name: "post".into(),
            source: WorkSource::Text("Orchard\n🌹".into()),
            expected: 0,
            publish: Some(0),
        };
        let check = |effect| {
            Frame {
                proposal: Some(effect),
                ..Frame::default()
            }
            .prepare(&shown, &input, &shortcuts)
        };
        let valid = |work| check(Effect::Editions(EditionRequest::Work(work)));
        assert!(valid(work()));
        assert!(!valid(WriteWork {
            destination: "feed:Orchard".into(),
            ..work()
        }));
        assert!(!valid(WriteWork {
            source: WorkSource::Text("Orchard".into()),
            ..work()
        }));
        assert!(!valid(WriteWork {
            publish: None,
            ..work()
        }));
        assert!(!valid(WriteWork {
            expected: 1,
            ..work()
        }));
        assert!(!valid(WriteWork {
            entry_id: "existing".into(),
            ..work()
        }));
        assert!(!check(Effect::Editions(EditionRequest::Reconcile)));
        assert!(!check(Effect::StartJob));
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
