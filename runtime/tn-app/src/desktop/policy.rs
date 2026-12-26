//! Local dispatch never contacts a service. A preference is only a release pin.
use super::{
    Context, Home,
    sandbox::{Declaration, Inspected, Intent},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::PathBuf,
};
use trust_network::{Address, Credential, Id};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Principal {
    pub network: [u8; 32],
    pub subject: [u8; 16],
}

impl Principal {
    pub(super) fn new(issuer: Credential, subject: Id) -> Self {
        Self {
            network: *Address::of(&serde_json::to_vec(&issuer).unwrap()).as_bytes(),
            subject: serde_json::from_value(serde_json::json!(subject)).unwrap(),
        }
    }
}

impl Context {
    pub fn principal(self) -> Principal {
        // Disjoint synthetic network pins and subjects. Display names never key preferences.
        Principal {
            network: [self.place as u8 + 1; 32],
            subject: [self.persona as u8 + 1; 16],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Pin {
    pub app: String,
    pub(super) network: Id,
    pub(super) subject: Id,
    pub(super) sequence: u64,
    pub(super) publisher: [u8; 32],
    release: String,
    digest: [u8; 32],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) lineage: Option<Id>,
    #[serde(default)]
    temporary: bool,
}

impl Pin {
    pub fn new(d: &Declaration, digest: [u8; 32]) -> Self {
        Self {
            app: d.app.clone(),
            network: Id::from_bytes(d.network),
            subject: Id::from_bytes(d.subject),
            sequence: d.sequence,
            publisher: d.publisher,
            release: d.release.clone(),
            digest,
            lineage: None,
            temporary: false,
        }
    }

    /// Only the host installation record can supply this continuity decision.
    /// Neither a signed declaration nor an operator approval establishes it.
    pub(super) fn participant(mut self, lineage: Id) -> Self {
        self.lineage = Some(lineage);
        self
    }

    pub(super) fn run_once(mut self) -> Self {
        self.temporary = true;
        self
    }

    pub(super) fn is_run_once(&self) -> bool {
        self.temporary
    }

    pub(super) fn same_application(&self, other: &Self) -> bool {
        self.lineage.is_some()
            && other.lineage.is_some()
            && self.network == other.network
            && self.subject == other.subject
    }

    pub(super) fn same_lineage(&self, other: &Self) -> bool {
        self.same_application(other) && self.lineage == other.lineage
    }

    pub(super) fn release_digest(&self) -> trust_network::Address {
        trust_network::Address::from_bytes(self.digest)
    }

    // The complete signed bundle digest pins the publisher, application
    // identity, version and code. Display names can be reused freely.
    pub(super) fn retired_manager(&self) -> bool {
        matches!(
            self.release_digest().to_string().as_str(),
            "7e81081dffe4af36419053ce16a2bc4b1e13ae03b3c2fd54eb3f9206c726aaa7"
                | "7d79b506ab0089dabd3e2e34ad02136ac989745a30beed22ab25662a569f226d"
        )
    }

    pub fn label(&self) -> String {
        self.identity("publisher")
    }

    pub(super) fn label_es(&self) -> String {
        self.identity("editor")
    }

    fn identity(&self, publisher: &str) -> String {
        let digest = self.digest[..6]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        format!(
            "{} {} {digest} / {publisher} {:02x}{:02x}{:02x}{:02x}",
            self.app,
            self.release,
            self.publisher[0],
            self.publisher[1],
            self.publisher[2],
            self.publisher[3]
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Verb {
    Pick,
    View,
    Edit,
    Create,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Action {
    pub verb: Verb,
    pub schema: String,
}

impl Action {
    pub fn parse(request: &Intent) -> Option<Self> {
        let verb = match request.action.as_str() {
            "Pick" => Verb::Pick,
            "View" | "Open" => Verb::View,
            "Edit" => Verb::Edit,
            "Create" => Verb::Create,
            _ => return None,
        };
        if request.schema.is_empty()
            || request.schema.len() > 128
            || !matches!(request.scope.as_str(), "Read" | "Reference" | "Revise")
            || matches!(verb, Verb::Edit | Verb::View) != request.input.is_some()
            || request
                .input
                .as_ref()
                .is_some_and(|i| i.schema != request.schema)
            || (verb == Verb::View && request.scope == "Revise")
        {
            return None;
        }
        Some(Self {
            verb,
            schema: request.schema.clone(),
        })
    }

    fn accepts(&self, d: &Declaration) -> bool {
        let schema = Some(self.schema.as_str());
        let (verb, input, result) = match self.verb {
            Verb::Pick => ("pick", None, schema),
            Verb::View => ("view", schema, None),
            Verb::Edit => ("edit", schema, schema),
            Verb::Create => ("create", None, schema),
        };
        d.offers
            .iter()
            .any(|(v, i, r)| v == verb && i.as_deref() == input && r.as_deref() == result)
    }
}

#[derive(Clone)]
pub struct Candidate {
    pub pin: Pin,
    pub missing: Vec<String>,
}

impl Candidate {
    pub fn matches(app: Inspected, action: &Action, features: &[&str]) -> Option<Self> {
        let d = app.declaration;
        if !action.accepts(&d) || d.features.iter().any(|f| !features.contains(&f.as_str())) {
            return None;
        }
        Some(Self {
            pin: app.pin,
            missing: d
                .optional
                .into_iter()
                .filter(|f| !features.contains(&f.as_str()))
                .collect(),
        })
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct DefaultFor {
    context: Principal,
    action: Action,
    handler: Pin,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Preferences {
    home: Option<Home>,
    defaults: Vec<DefaultFor>,
}

#[derive(Default)]
pub struct Profile {
    stored: Preferences,
    dir: Option<PathBuf>,
    _lock: Option<File>,
}

impl Profile {
    pub(super) fn directory(&self) -> Option<&std::path::Path> {
        self.dir.as_deref()
    }
    pub fn open(dir: PathBuf) -> io::Result<Self> {
        if !dir.try_exists()? {
            fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&dir)?;
        }
        let meta = dir.symlink_metadata()?;
        if !meta.is_dir() || meta.permissions().mode() & 0o077 != 0 {
            return Err(io::Error::other(
                "Use a private desktop profile directory (0700)",
            ));
        }
        let lock = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .mode(0o600)
            .open(dir.join("desktop.lock"))?;
        lock.try_lock()
            .map_err(|_| io::Error::other("Desktop profile already open"))?;
        let path = dir.join("desktop-v1.json");
        let stored = if path.try_exists()? {
            let raw = crate::release::read(&path)?;
            serde_json::from_slice(&raw)?
        } else {
            Preferences::default()
        };
        Ok(Self {
            stored,
            dir: Some(dir),
            _lock: Some(lock),
        })
    }

    fn update(&mut self, change: impl FnOnce(&mut Preferences)) -> io::Result<()> {
        let mut next = self.stored.clone();
        change(&mut next);
        if let Some(dir) = &self.dir {
            let tmp = dir.join("desktop-v1.new");
            let mut file = OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32)
                .open(&tmp)?;
            file.write_all(&serde_json::to_vec(&next)?)?;
            file.sync_all()?;
            fs::rename(tmp, dir.join("desktop-v1.json"))?;
            File::open(dir)?.sync_all()?;
        }
        self.stored = next;
        Ok(())
    }

    pub fn home(&self) -> Option<Home> {
        self.stored.home.clone()
    }
    pub fn set_home(&mut self, home: Home) -> io::Result<()> {
        if matches!(&home, Home::Installed(p) if p.is_run_once()) {
            return Err(io::Error::other("temporary Home"));
        }
        self.update(|p| p.home = Some(home))
    }

    /// Called after confirmation for this application across the whole profile.
    pub(super) fn forget_application(&mut self, pin: &Pin) -> io::Result<()> {
        if pin.lineage.is_none() || pin.is_run_once() {
            return Err(io::Error::other("expected a participant installation"));
        }
        self.update(|p| {
            p.defaults.retain(|d| !d.handler.same_application(pin));
            if matches!(&p.home, Some(Home::Installed(home)) if home.same_application(pin)) {
                p.home = Some(Home::None);
            }
        })
    }

    pub fn defaults_for(&self, context: &Principal) -> impl Iterator<Item = (&Action, &Pin)> {
        self.stored
            .defaults
            .iter()
            .filter(move |d| &d.context == context)
            .map(|d| (&d.action, &d.handler))
    }
    pub fn default_for(&self, context: &Principal, action: &Action) -> Option<&Pin> {
        self.stored
            .defaults
            .iter()
            .find(|d| &d.context == context && &d.action == action)
            .map(|d| &d.handler)
    }
    pub fn remember(
        &mut self,
        context: Principal,
        action: Action,
        pin: Option<Pin>,
    ) -> io::Result<()> {
        if pin.as_ref().is_some_and(Pin::is_run_once) {
            return Err(io::Error::other("temporary handler"));
        }
        self.update(|p| {
            p.defaults
                .retain(|d| d.context != context || d.action != action);
            if let Some(handler) = pin {
                p.defaults.push(DefaultFor {
                    context,
                    action,
                    handler,
                });
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        library::{Library, Operation},
        sandbox::Item,
    };
    use super::*;

    fn declaration() -> Declaration {
        serde_json::from_str(include_str!("../../../../applications/fixtures/notes.json")).unwrap()
    }

    #[test]
    fn match_both_sides_without_dispatch() {
        let mut req = Intent {
            action: "Create".into(),
            input: None,
            schema: "text/plain".into(),
            scope: "Read".into(),
        };
        let d = declaration();
        assert!(Action::parse(&req).unwrap().accepts(&d));
        req.input = Some(Item {
            token: 4,
            schema: "text/plain".into(),
        });
        assert!(Action::parse(&req).is_none());
        req.action = "Edit".into();
        assert!(Action::parse(&req).unwrap().accepts(&d));
        req.action = "Open".into();
        assert_eq!(Action::parse(&req).unwrap().verb, Verb::View);
        assert!(!Action::parse(&req).unwrap().accepts(&d));
        req.schema = "image/jpeg".into();
        assert!(Action::parse(&req).is_none());
        req.input = None;
        req.action = "Pick".into();
        assert_eq!(Action::parse(&req).unwrap().verb, Verb::Pick);
        req.action = "pay".into();
        assert!(Action::parse(&req).is_none());
    }

    #[test]
    fn handler_defaults_remain_exact_until_removed_across_personas() {
        let mut profile = Profile::default();
        let first = Context::default().principal();
        let mut second = first.clone();
        second.subject[0] ^= 1;
        let action = Action {
            verb: Verb::Edit,
            schema: "text/plain".into(),
        };
        let mut create = action.clone();
        create.verb = Verb::Create;
        let operator = Pin::new(&declaration(), [1; 32]);
        let lineage = Id::new().unwrap();
        let initial = operator.clone().participant(lineage);
        let mut successor = Pin::new(&declaration(), [2; 32]).participant(lineage);
        successor.sequence += 1;
        for principal in [&first, &second] {
            profile
                .remember(principal.clone(), action.clone(), Some(initial.clone()))
                .unwrap();
            assert_ne!(profile.default_for(principal, &action), Some(&successor));
        }
        profile
            .remember(first.clone(), create.clone(), Some(operator.clone()))
            .unwrap();
        profile.set_home(Home::Installed(initial.clone())).unwrap();
        assert!(
            profile
                .remember(
                    first.clone(),
                    action.clone(),
                    Some(initial.clone().run_once())
                )
                .is_err()
        );
        assert!(
            profile
                .set_home(Home::Installed(initial.run_once()))
                .is_err()
        );
        assert!(profile.forget_application(&operator).is_err());
        profile.forget_application(&successor).unwrap();
        assert_eq!(profile.home(), Some(Home::None));
        assert!(profile.default_for(&first, &action).is_none());
        assert!(profile.default_for(&second, &action).is_none());
        assert_eq!(profile.default_for(&first, &create), Some(&operator));
    }

    #[test]
    fn default_is_scoped_and_cannot_approve_a_read() {
        let context = Context::default();
        let mut profile = Profile::default();
        let mut service = Library::default();
        let notes = service.notes(context, &Default::default()).unwrap();
        let action = Action {
            verb: Verb::Edit,
            schema: "text/plain".into(),
        };
        let pin = Pin::new(&declaration(), [42; 32]);
        profile
            .remember(context.principal(), action.clone(), Some(pin.clone()))
            .unwrap();
        for other in [
            Context {
                place: 2,
                ..context
            },
            Context {
                persona: 1,
                ..context
            },
        ] {
            assert!(profile.default_for(&other.principal(), &action).is_none());
        }
        let mut replacement = pin.clone();
        replacement.digest[0] ^= 1;
        assert_ne!(
            profile.default_for(&context.principal(), &action),
            Some(&replacement)
        );
        let op = Operation {
            context,
            instance: 2,
            package: pin,
            resource: notes[0].clone(),
            verb: "read",
        };
        assert!(op.clone().decide(false).is_none());
        for mismatch in [
            Operation {
                instance: 3,
                ..op.clone()
            },
            Operation {
                resource: notes[1].clone(),
                ..op.clone()
            },
            Operation {
                package: replacement,
                ..op.clone()
            },
        ] {
            assert!(
                service
                    .read(
                        op.clone().decide(true).unwrap(),
                        &mismatch,
                        &Default::default()
                    )
                    .is_none()
            );
        }
        assert_eq!(service.reads, 0);
        assert_eq!(
            service
                .read(op.clone().decide(true).unwrap(), &op, &Default::default())
                .as_deref(),
            Some("Friday at six")
        );
        assert_eq!(service.reads, 1);
        profile
            .remember(context.principal(), action.clone(), None)
            .unwrap();
        assert!(profile.default_for(&context.principal(), &action).is_none());
        assert_eq!(service.notes(context, &Default::default()).unwrap(), notes);
    }
}
