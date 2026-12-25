//! Synthetic-only host. Runs in-process and has no dependency on the Linux runner.
mod limits;
mod messages;
mod presentation;
use limits::{Limits, Permissions};
use presentation::Target;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};
use wasmtime::{
    Config, Engine, Store, StoreLimitsBuilder,
    component::{Component, Linker},
};

wasmtime::component::bindgen!({path:"../../../guest-kit/wit-host",world:"sandbox"});
use exports::tn::host::application::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    network: [u8; 16],
    subject: [u8; 16],
    sequence: u64,
    description: String,
    app: String,
    interface: String,
    world: String,
    state: String,
    features: Vec<String>,
    optional: Vec<String>,
    list_on_open: Option<u32>,
    permissions: Option<Permissions>,
    inventory: Option<messages::Catalog>,
    release: String,
    offers: Vec<(String, Option<String>, Option<String>)>,
    publisher: [u8; 32],
    length: usize,
    sha256: [u8; 32],
}

struct Installed {
    component: Component,
    features: Vec<Feature>,
    limits: Limits,
    inventory: Option<messages::Catalog>,
}

fn inspect(
    engine: &Engine,
    root: &Path,
    stem: &str,
    core: bool,
) -> Result<Installed, &'static str> {
    let (name, expected) = match stem {
        "notes" => (
            "Notes",
            include_str!("../../../../applications/fixtures/notes.json"),
        ),
        "notes-readonly" => (
            "Notes",
            include_str!("../../../../applications/fixtures/notes-readonly.json"),
        ),
        "resources-nolist" => (
            "Resources",
            include_str!("../../../../applications/fixtures/resources-nolist.json"),
        ),
        "caller" => (
            "Caller",
            include_str!("../../../../applications/fixtures/caller.json"),
        ),
        "publisher" => (
            "Publisher",
            include_str!("../../../../applications/fixtures/publisher.json"),
        ),
        "reader" => (
            "Reader",
            include_str!("../../../../applications/fixtures/reader.json"),
        ),
        _ => return Err("unknown package"),
    };
    let data = fs::read(root.join(format!("{stem}.tnapp"))).map_err(|_| "missing")?;
    if data.len() < 68 {
        return Err("short");
    }
    let end = 68 + u32::from_le_bytes(data[64..68].try_into().unwrap()) as usize;
    let raw = data.get(68..end).ok_or("length")?;
    if raw.len() > 4096 || raw != expected.trim_end().as_bytes() {
        return Err("inspection");
    }
    let d: Declaration = serde_json::from_slice(raw).map_err(|_| "manifest")?;
    let bytes = &data[end..];
    let (release, sequence) = match stem {
        "notes" | "notes-readonly" => ("1.2.0", 3),
        "publisher" | "reader" | "resources-nolist" => ("1.1.0", 2),
        _ => ("1.0.0", 1),
    };
    if d.network == [0; 16]
        || d.subject == [0; 16]
        || d.sequence != sequence
        || d.list_on_open != (stem == "notes").then_some(11)
        || d.description.len() > 1024
        || d.app != name
        || d.release != release
        || d.offers.len() > 16
        || d.state != "private-1"
        || bytes.len() != d.length
        || d.sha256 != <[u8; 32]>::from(Sha256::digest(bytes))
    {
        return Err("declaration");
    }
    let key = ed25519_dalek::VerifyingKey::from_bytes(&d.publisher).map_err(|_| "publisher")?;
    key.verify_strict(
        &[b"tn-application-v1\0".as_slice(), raw].concat(),
        &ed25519_dalek::Signature::from_slice(&data[..64]).map_err(|_| "signature")?,
    )
    .map_err(|_| "signature")?;
    let features = negotiate(&d, core)?;
    let limits = Limits::inspect(&d, &features)?;
    let component = Component::new(engine, bytes).map_err(|_| "compile")?;
    let ty = component.component_type();
    if ty.imports(engine).len() != 0
        || ty.exports(engine).map(|x| x.0).collect::<Vec<_>>() != ["tn:host/application@1.0.0"]
    {
        return Err("interface");
    }
    Ok(Installed {
        inventory: d.inventory,
        limits,
        component,
        features,
    })
}

fn negotiate(d: &Declaration, core: bool) -> Result<Vec<Feature>, &'static str> {
    if d.interface != "tn:host@1.0.0" || d.world != "sandbox" {
        return Err("interface");
    }
    if let Some(catalog) = &d.inventory {
        catalog.check()?;
    }
    let mut features = vec![];
    let mut seen = HashSet::new();
    for f in d.features.iter().chain(&d.optional) {
        if !seen.insert(f) {
            return Err("feature");
        }
        match (core, f.as_str()) {
            (false, "library") => features.push(Feature::Library),
            (false, "text") => features.push(Feature::Text),
            (false, "intents") => features.push(Feature::Intents),
            (false, "editions") => features.push(Feature::Editions),
            (false, "reading") => features.push(Feature::Reading),
            _ if d.features.contains(f) => return Err("incompatible"),
            _ => (),
        }
    }
    Ok(features)
}

#[derive(Default)]
struct View {
    values: Vec<String>,
    targets: HashMap<u32, Target>,
    composer: Option<presentation::Composer>,
    state: Vec<u8>,
    generation: u64,
    waiting: bool,
}

impl View {
    fn accept(
        &mut self,
        mut frame: Frame,
        activated: Option<u32>,
        inventory: Option<&messages::Catalog>,
    ) -> Result<Option<Effect>, &'static str> {
        if frame.controls.len() > 64 || frame.state.len() > 16384 {
            return Err("frame");
        }
        let mut next = Self {
            state: frame.state,
            generation: self.generation + 1,
            waiting: frame.proposal.is_some(),
            ..Self::default()
        };
        // Check the raw frame, install and check protected wording, then
        // apply the signed defaults. Neither rewrite can hide excess bytes.
        next.present(&mut frame.controls, frame.bindings)?;
        if let Some(effect) = &frame.proposal {
            self.check_effect(activated.ok_or("missing activation")?, effect)?;
        }
        messages::resolve(&mut frame.controls, &frame.messages, inventory)?;
        for control in frame.controls {
            match control {
                Control::Heading(t) | Control::Label(t) | Control::Status(t) => next.values.push(t),
                Control::TextField(f) | Control::Multiline(f) => next.values.push(f.value),
                _ => (),
            }
        }
        *self = next;
        Ok(frame.proposal)
    }
    fn turn(
        &mut self,
        app: &Installed,
        generation: u64,
        event: Event,
    ) -> Result<Option<Effect>, &'static str> {
        let activated = match event {
            Event::Activate(id) => Some(id),
            _ => None,
        };
        let valid = match &event {
            Event::Open(_) => self.generation == 0,
            Event::Activate(id) => {
                !self.waiting && matches!(self.targets.get(id), Some(Target::Button))
            }
            Event::Change((id, text)) => {
                !self.waiting
                    && matches!(self.targets.get(id), Some(Target::Edit))
                    && text.len() <= 4000
            }
            Event::Reply(_) => self.waiting,
        };
        if !valid || generation != self.generation {
            return Err("stale");
        }
        let post = activated.and_then(|action| self.bound_post(action));
        if post.is_some_and(|post| post.blank()) {
            return Ok(None);
        }
        let public_action = post.is_some();
        let engine = app.component.engine();
        let mut store = Store::new(
            engine,
            StoreLimitsBuilder::new()
                .memory_size(16 << 20)
                .instances(4)
                .memories(1)
                .tables(1)
                .table_elements(1024)
                .build(),
        );
        store.limiter(|s| s);
        store.set_fuel(200000).unwrap();
        store.set_hostcall_fuel(96 * 1024);
        let sandbox = Sandbox::instantiate(&mut store, &app.component, &Linker::new(engine))
            .map_err(|_| "binding")?;
        let frame = sandbox
            .tn_host_application()
            .call_step(&mut store, &self.state, &event)
            .map_err(|_| "trap")?
            .map_err(|_| "guest")?;
        let proposal = self.accept(frame, activated, app.inventory.as_ref())?;
        // An incomplete ordinary work form can also propose an empty entry ID.
        // Refuse that request without dispatching it or losing the live draft.
        if !public_action
            && matches!(&proposal, Some(Effect::Editions(EditionRequest::Work(w))) if w.entry_id.is_empty())
        {
            return self.turn(
                app,
                self.generation,
                Event::Reply(Outcome::Refused(Refusal::Denied)),
            );
        }
        Ok(proposal)
    }
    fn send(&mut self, app: &Installed, event: Event) -> Option<Effect> {
        self.turn(app, self.generation, event).unwrap()
    }
    fn open(app: &Installed, request: Option<Intent>) -> Self {
        let mut view = Self::default();
        view.send(
            app,
            Event::Open(Start {
                available: app.features.clone(),
                shortcuts: vec![],
                request,
            }),
        );
        view
    }
}

fn item(token: u64) -> Item {
    Item {
        token,
        schema: "text/plain".into(),
    }
}
fn matches_item(reference: &Item, expected: u64) -> bool {
    reference.token == expected && reference.schema == "text/plain"
}

#[derive(Deserialize)]
struct Bundle {
    text: String,
    cases: Vec<Case>,
    subscription: SubscriptionCase,
}

#[derive(Deserialize)]
struct SubscriptionCase {
    sessions: Vec<Vec<String>>,
    expect: serde_json::Value,
}

// One synthetic stream. A local stop invalidates the receiving session,
// including any reply still in the queue when a new session starts.
fn subscription(case: SubscriptionCase) {
    let (mut polls, mut deliveries, mut stops) = (vec![], vec![], vec![]);
    let mut cursor = 1;
    let mut queued = None;
    for (session, events) in case.sessions.into_iter().enumerate() {
        let mut live = true;
        for event in events {
            match event.as_str() {
                "poll" if live => {
                    polls.push(cursor);
                    assert!(queued.replace((session, cursor + 1)).is_none());
                }
                "poll" => (),
                "deliver" => {
                    let (origin, revision) = queued.take().unwrap();
                    if live && origin == session {
                        cursor = revision;
                        deliveries.push(Some(revision));
                    } else {
                        deliveries.push(None);
                    }
                }
                "stop" => {
                    live = false;
                    stops.push(cursor);
                }
                _ => panic!("unknown subscription event {event}"),
            }
        }
    }
    let actual = json!({"polls":polls, "deliveries":deliveries, "stops":stops});
    assert_eq!(actual, case.expect);
    println!("{}", json!({"name":"subscription","observed":actual}));
}

#[derive(Deserialize)]
struct Case {
    name: String,
    events: Vec<String>,
    expect: serde_json::Value,
}

fn main() {
    let root = std::env::args_os().nth(1).expect("fixture directory");
    let bundle = serde_json::from_reader(std::io::stdin()).unwrap();
    exercise(Path::new(&root), bundle);
}

#[test]
fn exercise_pinned_releases() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../applications/fixtures");
    let bundle =
        serde_json::from_str(include_str!("../../../../guest-kit/compat/cases.json")).unwrap();
    exercise(&fixtures, bundle);
}

fn exercise(root: &Path, bundle: Bundle) {
    subscription(bundle.subscription);
    let mut config = Config::new();
    config.consume_fuel(true).wasm_component_model(true);
    let engine = Engine::new(&config).unwrap();
    presentation::feed(&engine, root);
    let notes = inspect(&engine, root, "notes", false).unwrap();
    let readonly = inspect(&engine, root, "notes-readonly", false).unwrap();
    let resources = inspect(&engine, root, "resources-nolist", false).unwrap();
    let basic = inspect(&engine, root, "notes", true).unwrap();
    let caller = inspect(&engine, root, "caller", false).unwrap();
    for case in bundle.cases {
        let mut editor = View::default();
        let mut composer = View::default();
        let mut active = &notes;
        let mut result = "idle";
        let mut stored = None;
        let mut reads = 0;
        let mut returned = false;
        let mut unresolved = false;
        let mut save_generation = 0;
        for event in case.events {
            match event.as_str() {
                "core-caller" => {
                    assert!(matches!(
                        inspect(&engine, root, "caller", true),
                        Err("incompatible")
                    ));
                    result = "incompatible";
                }
                "caller" => composer = View::open(&caller, None),
                "editor" | "core-editor" | "readonly-editor" | "resources" => {
                    active = match event.as_str() {
                        "core-editor" => &basic,
                        "readonly-editor" => &readonly,
                        "resources" => &resources,
                        _ => &notes,
                    };
                    editor = View::open(active, None);
                }
                "create" => {
                    let Some(Effect::Invoke(request)) = composer.send(&caller, Event::Activate(1))
                    else {
                        panic!("invoke")
                    };
                    assert!(
                        matches!(request.action, Verb::Create)
                            && request.input.is_none()
                            && request.schema == "text/plain"
                            && matches!(request.scope, Access::Read)
                    );
                    editor = View::open(active, Some(request));
                }
                "type" => {
                    editor.send(active, Event::Change((7, bundle.text.clone())));
                    assert!(editor.values.contains(&bundle.text));
                    result = "draft";
                }
                "cancel" => {
                    editor = View::default();
                    composer.send(&caller, Event::Reply(Outcome::Refused(Refusal::Cancelled)));
                    result = "cancelled";
                }
                "redraw" => (),
                "attempt-list" => {
                    let proposal = editor.send(active, Event::Activate(1)).unwrap();
                    assert!(matches!(proposal, Effect::ListItems));
                    assert_eq!(active.limits.check(&proposal, None), Err(Refusal::Denied));
                    editor.send(active, Event::Reply(Outcome::Refused(Refusal::Denied)));
                    result = "denied";
                }
                "save" | "deny-save" | "attempt-save" | "lose" => {
                    save_generation = editor.generation;
                    let proposal = editor.send(active, Event::Activate(9)).unwrap();
                    let allowed = active.limits.check(&proposal, None);
                    let Effect::SaveText(write) = proposal else {
                        panic!("write")
                    };
                    assert!(write.previous.is_none() && write.value == bundle.text);
                    let reply = if let Err(reason) = allowed {
                        result = if reason == Refusal::Denied {
                            "denied"
                        } else {
                            "unavailable"
                        };
                        Outcome::Refused(reason)
                    } else if event == "deny-save" {
                        result = "denied";
                        Outcome::Refused(Refusal::Denied)
                    } else {
                        assert_ne!(event, "attempt-save", "unexpected prompt");
                        assert!(stored.is_none() && !unresolved);
                        stored = Some((1, write.value));
                        if event == "lose" {
                            unresolved = true;
                            editor = View::default();
                            continue;
                        }
                        result = "saved";
                        Outcome::Completed(Some(item(91)))
                    };
                    editor.send(active, Event::Reply(reply));
                    assert!(editor.values.contains(&bundle.text));
                }
                "replay" => {
                    assert!(
                        editor
                            .turn(active, save_generation, Event::Activate(9))
                            .is_err()
                    );
                    assert!(
                        editor
                            .turn(
                                active,
                                editor.generation,
                                Event::Reply(Outcome::Completed(Some(item(91))))
                            )
                            .is_err()
                    );
                }
                "return" => {
                    let proposal = editor.send(active, Event::Activate(10)).unwrap();
                    active
                        .limits
                        .check(&proposal, stored.is_some().then_some(91))
                        .unwrap();
                    let Effect::Finish(Some(reference)) = proposal else {
                        panic!("finish")
                    };
                    assert!(composer.waiting && matches_item(&reference, 91) && stored.is_some());
                    editor = View::default();
                    composer.send(&caller, Event::Reply(Outcome::Completed(Some(item(114)))));
                    assert!(!composer.values.contains(&bundle.text));
                    returned = true;
                }
                "read" | "deny-read" => {
                    let proposal = composer.send(&caller, Event::Activate(5)).unwrap();
                    caller
                        .limits
                        .check(&proposal, returned.then_some(114))
                        .unwrap();
                    let Effect::ReadText(reference) = proposal else {
                        panic!("read")
                    };
                    assert!(
                        returned && matches_item(&reference, 114) && !matches_item(&item(91), 114)
                    );
                    let reply = if event == "deny-read" {
                        result = "denied";
                        Outcome::Refused(Refusal::Denied)
                    } else {
                        result = "content";
                        reads += 1;
                        Outcome::Content(stored.as_ref().unwrap().1.clone())
                    };
                    composer.send(&caller, Event::Reply(reply));
                    assert_eq!(composer.values.contains(&bundle.text), reads == 1);
                }
                "switch" => {
                    editor = View::default();
                    composer = View::default();
                    assert!(
                        composer
                            .turn(
                                &caller,
                                0,
                                Event::Reply(Outcome::Completed(Some(item(114))))
                            )
                            .is_err()
                    );
                    result = "discarded";
                }
                "reconcile" => {
                    assert!(unresolved && stored.as_ref() == Some(&(1, bundle.text.clone())));
                    unresolved = false;
                    result = "recovered";
                }
                other => panic!("unknown event {other}"),
            }
        }
        let actual = json!([result, usize::from(stored.is_some()), reads, returned]);
        assert_eq!(actual, case.expect);
        println!("{}", json!({"name":case.name,"observed":actual}));
    }
    let mut view = View::default();
    let duplicate = Control::Button((1, "bad".into()));
    assert!(
        view.accept(
            Frame {
                state: vec![1],
                controls: vec![duplicate.clone(), duplicate],
                bindings: vec![],
                messages: vec![],
                proposal: None
            },
            None,
            None
        )
        .is_err()
    );
    assert!(view.state.is_empty());
}
