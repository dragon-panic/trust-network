//! Synthetic-only host. Runs in-process and has no dependency on the Linux runner.
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{collections::HashSet, fs, path::Path};
use wasmtime::{
    Config, Engine, Store, StoreLimitsBuilder,
    component::{Component, Linker},
};

wasmtime::component::bindgen!({path:"../../../applications/guest-kit/wit-host",world:"sandbox"});
use exports::tn::host_trial::application::*;

#[derive(Deserialize)]
struct Declaration {
    app: String,
    interface: String,
    world: String,
    state: String,
    features: Vec<String>,
    optional: Vec<String>,
    publisher: [u8; 32],
    length: usize,
    sha256: [u8; 32],
}

struct Installed {
    component: Component,
    features: Vec<Feature>,
}

fn inspect(
    engine: &Engine,
    root: &Path,
    name: &str,
    core: bool,
) -> Result<Installed, &'static str> {
    let expected = match name {
        "Notes" => include_str!("../../../../applications/guest-kit/fixtures/notes.json"),
        "Caller" => include_str!("../../../../applications/guest-kit/fixtures/caller.json"),
        _ => return Err("unknown package"),
    };
    let data =
        fs::read(root.join(format!("{}.tnapp", name.to_lowercase()))).map_err(|_| "missing")?;
    if data.len() < 68 {
        return Err("short");
    }
    let end = 68 + u32::from_le_bytes(data[64..68].try_into().unwrap()) as usize;
    let raw = data.get(68..end).ok_or("length")?;
    if raw != expected.trim_end().as_bytes() {
        return Err("inspection");
    }
    let d: Declaration = serde_json::from_slice(raw).map_err(|_| "manifest")?;
    let bytes = &data[end..];
    if d.interface != "tn:host-trial@0.9.0"
        || d.world != "sandbox"
        || d.app != name
        || d.state != "private-1"
        || bytes.len() != d.length
        || d.sha256 != <[u8; 32]>::from(Sha256::digest(bytes))
    {
        return Err("declaration");
    }
    let key = ed25519_dalek::VerifyingKey::from_bytes(&d.publisher).map_err(|_| "publisher")?;
    key.verify_strict(
        &[b"tn-local-fixture-v1\0".as_slice(), raw].concat(),
        &ed25519_dalek::Signature::from_slice(&data[..64]).map_err(|_| "signature")?,
    )
    .map_err(|_| "signature")?;
    let mut features = vec![];
    for f in d.features.iter().chain(&d.optional) {
        match (core, f.as_str()) {
            (false, "text") => features.push(Feature::Text),
            (false, "intents") => features.push(Feature::Intents),
            _ if d.features.contains(f) => return Err("incompatible"),
            _ => (),
        }
    }
    let component = Component::new(engine, bytes).map_err(|_| "compile")?;
    let ty = component.component_type();
    if ty.imports(engine).len() != 0
        || ty.exports(engine).map(|x| x.0).collect::<Vec<_>>()
            != ["tn:host-trial/application@0.9.0"]
    {
        return Err("interface");
    }
    Ok(Installed {
        component,
        features,
    })
}

#[derive(Default)]
struct View {
    values: Vec<String>,
    fields: HashSet<u32>,
    buttons: HashSet<u32>,
    state: Vec<u8>,
    generation: u64,
    waiting: bool,
}

impl View {
    fn accept(&mut self, frame: Frame, activated: bool) -> Result<Option<Effect>, &'static str> {
        if frame.controls.len() > 64
            || frame.state.len() > 16384
            || (!activated && frame.proposal.is_some())
        {
            return Err("frame");
        }
        let mut fields = HashSet::new();
        let mut buttons = HashSet::new();
        let mut values = vec![];
        for control in frame.controls {
            let valid = match control {
                Control::Label(t) => {
                    values.push(t.clone());
                    t.len() <= 4096
                }
                Control::Button((id, t)) => buttons.insert(id) && t.len() <= 4096,
                Control::TextField(f) => {
                    values.push(f.value.clone());
                    fields.insert(f.id) && f.label.len() + f.value.len() + 2 <= 4096
                }
            };
            if !valid {
                return Err("control");
            }
        }
        if !fields.is_disjoint(&buttons) {
            return Err("duplicate");
        }
        self.values = values;
        self.fields = fields;
        self.buttons = buttons;
        self.state = frame.state;
        self.generation += 1;
        self.waiting = frame.proposal.is_some();
        Ok(frame.proposal)
    }
    fn turn(
        &mut self,
        app: &Installed,
        generation: u64,
        event: Event,
    ) -> Result<Option<Effect>, &'static str> {
        let activated = matches!(event, Event::Activate(_));
        let valid = match &event {
            Event::Open(_) => self.generation == 0,
            Event::Activate(id) => !self.waiting && self.buttons.contains(id),
            Event::Change((id, text)) => {
                !self.waiting && self.fields.contains(id) && text.len() <= 4000
            }
            Event::Reply(_) => self.waiting,
        };
        if !valid || generation != self.generation {
            return Err("stale");
        }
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
            .tn_host_trial_application()
            .call_step(&mut store, &self.state, &event)
            .map_err(|_| "trap")?
            .map_err(|_| "guest")?;
        self.accept(frame, activated)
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
}
#[derive(Deserialize)]
struct Case {
    name: String,
    events: Vec<String>,
    expect: serde_json::Value,
}

fn main() {
    let root = std::env::args_os().nth(1).expect("fixture directory");
    let root = Path::new(&root);
    let bundle: Bundle = serde_json::from_reader(std::io::stdin()).unwrap();
    let mut config = Config::new();
    config.consume_fuel(true).wasm_component_model(true);
    let engine = Engine::new(&config).unwrap();
    let notes = inspect(&engine, root, "Notes", false).unwrap();
    let basic = inspect(&engine, root, "Notes", true).unwrap();
    let caller = inspect(&engine, root, "Caller", false).unwrap();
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
                        inspect(&engine, root, "Caller", true),
                        Err("incompatible")
                    ));
                    result = "incompatible";
                }
                "caller" => composer = View::open(&caller, None),
                "editor" | "core-editor" => {
                    if event == "core-editor" {
                        active = &basic;
                    }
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
                "save" | "deny-save" | "lose" => {
                    save_generation = editor.generation;
                    let Some(Effect::SaveText(write)) = editor.send(active, Event::Activate(9))
                    else {
                        panic!("write")
                    };
                    assert!(write.previous.is_none() && write.value == bundle.text);
                    let reply = if !active.features.contains(&Feature::Text) {
                        result = "unavailable";
                        Outcome::Refused(Refusal::Unavailable)
                    } else if event == "deny-save" {
                        result = "denied";
                        Outcome::Refused(Refusal::Denied)
                    } else {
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
                    let Some(Effect::Finish(Some(reference))) =
                        editor.send(active, Event::Activate(10))
                    else {
                        panic!("finish")
                    };
                    assert!(composer.waiting && matches_item(&reference, 91) && stored.is_some());
                    editor = View::default();
                    composer.send(&caller, Event::Reply(Outcome::Completed(Some(item(114)))));
                    assert!(!composer.values.contains(&bundle.text));
                    returned = true;
                }
                "read" | "deny-read" => {
                    let Some(Effect::ReadText(reference)) =
                        composer.send(&caller, Event::Activate(5))
                    else {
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
                proposal: None
            },
            false
        )
        .is_err()
    );
    assert!(view.state.is_empty());
}
