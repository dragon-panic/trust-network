//! Private pipe encoding for the worker's generated sandbox binding.
use crate::{
    release,
    worker::{Release, Worker},
};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, io, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    pub app: String,
    pub release: String,
    pub publisher: [u8; 32],
    pub sha256: [u8; 32],
    length: usize,
    interface: String,
    world: String,
    state: String,
    pub features: Vec<String>,
    pub optional: Vec<String>,
    pub offers: Vec<(String, Option<String>, Option<String>)>,
}

pub fn inspect(dir: &Path, name: &str) -> io::Result<(Declaration, Release)> {
    // The signature key is a published test vector. Pin the full declaration too.
    let expected = match name {
        "Sessions" => {
            include_str!("../../../../experiments/local-applications/fixtures/sessions.json")
        }
        "Sidebar" => {
            include_str!("../../../../experiments/local-applications/fixtures/sidebar.json")
        }
        "Shortcuts" => {
            include_str!("../../../../experiments/local-applications/fixtures/shortcuts.json")
        }
        "Quill" => include_str!("../../../../experiments/local-applications/fixtures/quill.json"),
        "Caller" => include_str!("../../../../experiments/local-applications/fixtures/caller.json"),
        "Publisher" => {
            include_str!("../../../../experiments/local-applications/fixtures/publisher.json")
        }
        "Resources" => {
            include_str!("../../../../experiments/local-applications/fixtures/resources.json")
        }
        "Notes" => include_str!("../../../../experiments/local-applications/fixtures/notes.json"),
        _ => return Err(io::ErrorKind::PermissionDenied.into()),
    };
    let bytes = release::read(&dir.join(format!("{}.tnapp", name.to_ascii_lowercase())))?;
    let invalid = || io::Error::other("Unapproved desktop package");
    let header = bytes.get(..68).ok_or_else(invalid)?;
    let signature = Signature::from_slice(&header[..64]).map_err(|_| invalid())?;
    let n = u32::from_le_bytes(header[64..].try_into().unwrap()) as usize;
    if n > 4096 || bytes.len() < 68 + n {
        return Err(invalid());
    }
    let (raw, component) = bytes[68..].split_at(n);
    if raw != expected.trim_end().as_bytes() {
        return Err(invalid());
    }
    let d: Declaration = serde_json::from_slice(raw)?;
    let key = VerifyingKey::from_bytes(&release::PUBLISHER).map_err(|_| invalid())?;
    key.verify_strict(
        &[b"tn-local-fixture-v1\0".as_slice(), raw].concat(),
        &signature,
    )
    .map_err(|_| invalid())?;
    if d.app != name
        || d.publisher != release::PUBLISHER
        || d.release != "1.0.0"
        || d.interface != "tn:host-trial@0.2.0"
        || d.world != "sandbox"
        || d.state != "private-1"
        || d.length != component.len()
        || d.sha256 != <[u8; 32]>::from(Sha256::digest(component))
        || d.offers.len() > 16
    {
        return Err(invalid());
    }
    Ok((
        d,
        Release {
            name: name.into(),
            bytes: component.to_vec(),
        },
    ))
}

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
    Entries(Vec<Entry>),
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
    pub fn display(&self) -> String {
        match self {
            Self::Label(text) | Self::Button((_, text)) => text.clone(),
            Self::TextField(field) => format!("{}: {}", field.label, field.value),
        }
    }
}

#[derive(Deserialize)]
pub struct Edition {
    pub title: String,
    pub invitation: Item,
    pub recording: Item,
    pub photograph: Item,
}

#[derive(Deserialize)]
pub enum Effect {
    Present(Item),
    StartJob,
    Invoke(Intent),
    ListItems,
    Finish(Option<Item>),
    Publish(Edition),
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
                .all(|c| c.id().is_none_or(|id| ids.insert(id)) && c.display().len() <= 4096)
            && match &self.proposal {
                Some(Effect::SaveText { previous, value }) => {
                    previous.as_ref().is_none_or(|p| p.schema == "text/plain")
                        && value.len() <= 4096
                }
                _ => true,
            }
    }
}

pub struct Sandbox {
    pub pin: super::policy::Pin,
    worker: Worker,
    available: Vec<String>,
    frame: Frame,
    generation: u64,
    pending: bool,
}

impl Sandbox {
    pub fn open(
        dir: &Path,
        name: &str,
        state: Vec<u8>,
        shortcuts: Vec<Shortcut>,
        request: Option<Intent>,
        supported: &[&str],
    ) -> io::Result<Self> {
        let (d, release) = inspect(dir, name)?;
        let pin = super::policy::Pin::from(&d);
        if d.features.iter().any(|f| !supported.contains(&f.as_str())) {
            return Err(io::ErrorKind::Unsupported.into());
        }
        let available: Vec<_> = d
            .features
            .into_iter()
            .chain(d.optional)
            .filter(|f| supported.contains(&f.as_str()))
            .map(|f| {
                let mut name = f;
                name[..1].make_ascii_uppercase();
                name
            })
            .collect();
        let mut app = Self {
            pin,
            available: available.clone(),
            worker: Worker::spawn(Some(release.into()))?,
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

    pub fn supports(&self, effect: &Effect) -> bool {
        let feature = match effect {
            Effect::Navigate(_) | Effect::Overview => "Navigation",
            Effect::Present(_) => "Presentation",
            Effect::StartJob => "Jobs",
            Effect::ListItems => "Library",
            Effect::Invoke(_) => "Intents",
            Effect::ReadText(_) | Effect::SaveText { .. } => "Text",
            Effect::Publish(_) => "Publication",
            Effect::Finish(_) => return true,
        };
        self.available.iter().any(|f| f == feature)
    }
    pub fn waiting(&self) -> bool {
        self.pending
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
        let result: Result<Frame, String> = self.worker.call(&(&self.frame.state, &input))?;
        let mut frame = result.map_err(|_| io::ErrorKind::InvalidData)?;
        if !frame.valid(&input) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let effect = frame.proposal.take();
        self.pending = effect.is_some();
        self.frame = frame;
        self.generation += 1;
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
