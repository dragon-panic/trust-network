//! Load the operator's allowlist once and keep the executable inodes pinned.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    env,
    fs::{self, File},
    os::{
        fd::AsRawFd,
        unix::{fs::MetadataExt, net::UnixStream},
    },
    path::{Path, PathBuf},
};
use trust_network::{Credential, Id, agent::Key};

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Operation {
    Vault,
    Store,
    Reveal,
    Backup,
    Transfer,
    Reader,
    ItemReader,
    PrivateInit,
    PrivateValue,
    Private,
    List,
    Lock,
    Create,
    Import,
    Connect,
    Register,
    Rotate,
    Record,
    Schema,
    Audit,
    Retain,
    Delivery,
}
use Operation::*;
mod controls;
mod review;
pub(crate) use controls::{Choice, Choices};

#[derive(Default, Serialize)]
pub struct Target<'a> {
    pub network: Option<Id>,
    pub issuer: Option<Credential>,
    pub service: Option<Credential>,
    pub collection: Option<Id>,
    pub schema: Option<&'a str>,
    pub profile: Option<&'a str>,
    pub mode: Option<&'a str>,
    pub item: Option<trust_network::Address>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Scope {
    #[serde(skip_serializing_if = "Option::is_none")]
    identity: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    network: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    issuer: Option<Credential>,
    #[serde(skip_serializing_if = "Option::is_none")]
    service: Option<Credential>,
    #[serde(skip_serializing_if = "Option::is_none")]
    collection: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    schema: Option<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    operation: Operation,
    #[serde(default)]
    scope: Scope,
}
impl Rule {
    // Omitted target fields cannot satisfy a constraint. In particular a
    // network-scoped rule cannot authorize a portable record.
    fn possible(&self) -> bool {
        let s = &self.scope;
        (s.network.is_none()
            || matches!(
                self.operation,
                Register | Rotate | Private | PrivateValue | PrivateInit | Vault | Store | Reveal
            ))
            && (s.issuer.is_none() || matches!(self.operation, Connect | Record))
            && (s.service.is_none()
                || matches!(
                    self.operation,
                    Connect | Reader | ItemReader | Retain | Delivery
                ))
            && (s.collection.is_none()
                || matches!(
                    self.operation,
                    Record
                        | Private
                        | PrivateValue
                        | PrivateInit
                        | Reader
                        | ItemReader
                        | Vault
                        | Store
                        | Reveal
                ))
            && (s.schema.is_none() || matches!(self.operation, Record | Schema | PrivateValue))
    }
    fn names(&self, identity: &str, key: &str) -> bool {
        self.scope.identity.as_deref().is_none_or(|i| i == identity)
            && self.scope.key.as_deref().is_none_or(|k| k == key)
    }
    fn signing(&self) -> bool {
        matches!(
            self.operation,
            Connect | Register | Rotate | Record | Schema | Audit | PrivateValue | ItemReader
        )
    }
    fn matches(&self, op: Operation, identity: &str, key: &str, target: &Target) -> bool {
        let s = &self.scope;
        self.operation == op
            && self.names(identity, key)
            && s.network
                .as_ref()
                .is_none_or(|n| target.network.is_some_and(|id| id.to_string() == *n))
            && s.issuer.is_none_or(|c| target.issuer == Some(c))
            && s.service.is_none_or(|c| target.service == Some(c))
            && s.collection
                .as_ref()
                .is_none_or(|c| target.collection.is_some_and(|id| id.to_string() == *c))
            && s.schema.as_deref().is_none_or(|n| target.schema == Some(n))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Application {
    pub name: String,
    #[serde(default)]
    pub manager: bool,
    #[serde(default)]
    pub interactive: bool,
    pub program: PathBuf,
    #[serde(default)]
    pub confirm_connect: bool,
    allow: Vec<Rule>,
    #[serde(default)]
    controls: Vec<controls::Control>,
    #[serde(skip)]
    executable: Option<File>,
}
impl Application {
    fn desktop() -> Result<Self> {
        Ok(Self {
            name: "tn-app".into(),
            manager: false,
            interactive: true,
            program: env::current_exe()?.with_file_name("tn-app"),
            confirm_connect: false,
            allow: vec![
                Rule {
                    operation: Connect,
                    scope: Scope::default(),
                },
                Rule {
                    operation: Record,
                    scope: Scope {
                        schema: Some("personal/note/1".into()),
                        collection: Some(
                            Id::for_obligation(trust_network::Address::of(b"notes")).to_string(),
                        ),
                        ..Scope::default()
                    },
                },
            ],
            controls: Vec::new(),
            executable: None,
        })
    }

    fn scoped_value(&mut self, operation: Operation, collection: Option<Id>, schema: &str) {
        self.allow.push(Rule {
            operation,
            scope: Scope {
                collection: collection.map(|id| id.to_string()),
                schema: Some(schema.into()),
                ..Scope::default()
            },
        });
    }

    fn enable_orders(&mut self) {
        self.scoped_value(
            Record,
            Some(Id::for_obligation(trust_network::Address::of(b"orders"))),
            "trial/parts-operation/1",
        );
    }

    fn enable_publications(&mut self) {
        let works = Id::for_obligation(trust_network::Address::of(
            trust_network::publications::work::COLLECTION.as_bytes(),
        ));
        for schema in trust_network::publications::work::SCHEMAS {
            self.scoped_value(Record, Some(works), schema);
        }
        // A named publication can live outside the well-known home collection.
        self.scoped_value(Record, None, trust_network::publications::SCHEMA);
        self.scoped_value(
            Record,
            Some(Id::for_obligation(trust_network::Address::of(
                b"tn-reviews",
            ))),
            trust_network::publications::REVIEW,
        );
    }

    fn enable_reading(&mut self, collection: Id) {
        use trust_network::publications::{FOLLOW, READING, VIEW};
        for schema in [FOLLOW, READING, VIEW] {
            self.scoped_value(PrivateValue, Some(collection), schema);
        }
        self.scoped_value(
            Record,
            Some(collection),
            trust_network::resources::private::SCHEMA,
        );
    }

    fn enable_files(&mut self) {
        let mut grant = |operation, collection: &str, schema: Option<&str>| {
            self.allow.push(Rule {
                operation,
                scope: Scope {
                    collection: Some(
                        Id::for_obligation(trust_network::Address::of(collection.as_bytes()))
                            .to_string(),
                    ),
                    schema: schema.map(str::to_owned),
                    ..Scope::default()
                },
            });
        };
        let keys = "personal/library-keys/1";
        grant(PrivateInit, keys, None);
        grant(PrivateValue, keys, Some("personal/library-key/1"));
        grant(
            Record,
            keys,
            Some(trust_network::resources::private::SCHEMA),
        );
        for schema in [
            "personal/file-entry/1",
            "personal/sealed-webm/1",
            "personal/sealed-pdf/1",
            "personal/sealed-text/1",
            "personal/sealed-file/1",
        ] {
            grant(Record, "personal/library/1", Some(schema));
        }
        grant(ItemReader, "personal/shares/1", None);
        grant(Record, "personal/shares/1", Some("personal/share/1"));
    }

    pub fn allows(&self, op: Operation, identity: &str, key: &str, target: &Target) -> bool {
        self.allow
            .iter()
            .any(|r| r.matches(op, identity, key, target))
    }
    pub fn permissions(&self) -> Result<serde_json::Value> {
        Ok(serde_json::to_value(&self.allow)?)
    }
    pub fn offers_creation(&self) -> bool {
        self.interactive
            && self.allow.iter().any(|rule| {
                rule.operation == Create
                    && rule.possible()
                    && rule.scope.key.as_deref().is_none_or(|key| key == "initial")
            })
    }
    pub fn effective(&self, keys: &[Key], active: Option<Id>) -> Result<serde_json::Value> {
        let rules = self
            .allow
            .iter()
            .filter(|r| {
                r.possible()
                    && match r.operation {
                        Lock => r.names("", ""),
                        Vault | Backup | Transfer | Reader | Private | List | Import | Retain
                        | Delivery => self.manager,
                        Create => {
                            self.manager
                                || self.interactive
                                    && r.scope.key.as_deref().is_none_or(|n| n == "initial")
                        }
                        _ => {
                            self.manager
                                || keys.iter().any(|k| {
                                    Some(k.credential.id) == active && r.names(&k.identity, &k.name)
                                })
                        }
                    }
            })
            .collect::<Vec<_>>();
        Ok(serde_json::to_value(rules)?)
    }
    pub fn eligible(&self, identity: &str, name: &str) -> bool {
        self.allow
            .iter()
            .any(|r| r.signing() && r.possible() && r.names(identity, name))
    }
    pub fn list(&self, mut keys: Vec<Key>) -> Result<Vec<Key>> {
        ensure!(
            self.allow.iter().any(|r| r.operation == List),
            "list denied"
        );
        keys.retain(|k| self.allows(List, &k.identity, &k.name, &Target::default()));
        Ok(keys)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct External {
    pub key: Key,
    pub program: PathBuf,
    #[serde(default)]
    pub args: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub applications: Vec<Application>,
    #[serde(default)]
    pub external: Vec<External>,
}
impl Policy {
    pub fn load(path: Option<&Path>) -> Result<Self> {
        Self::for_console(path, false, false, false, false, false, None)
    }
    pub fn for_console(
        path: Option<&Path>,
        files: bool,
        desktop: bool,
        publications: bool,
        channels: bool,
        orders: bool,
        reading_collection: Option<Id>,
    ) -> Result<Self> {
        ensure!(
            desktop
                || (!orders
                    && !files
                    && !publications
                    && !channels
                    && reading_collection.is_none()),
            "select a desktop persona"
        );
        let mut policy = if let Some(path) = path {
            serde_json::from_reader(File::open(path)?)?
        } else {
            Self {
                applications: vec![Application {
                    name: "tn".into(),
                    manager: true,
                    interactive: false,
                    program: env::current_exe()?.with_file_name("tn"),
                    confirm_connect: false,
                    allow: [
                        Vault, Store, Reveal, Backup, Transfer, Reader, Private, List, Lock,
                        Create, Import, Connect, Register, Rotate, Record, Schema, Audit,
                    ]
                    .into_iter()
                    .map(|operation| Rule {
                        operation,
                        scope: Scope::default(),
                    })
                    .collect(),
                    controls: Vec::new(),
                    executable: None,
                }],
                external: vec![],
            }
        };
        if desktop {
            ensure!(path.is_none(), "choose one desktop policy");
            let mut app = Application::desktop()?;
            if files {
                app.enable_files();
            }
            if orders {
                app.enable_orders();
            }
            if channels {
                app.scoped_value(Record, None, trust_network::channel::EVENT);
            }
            if publications {
                app.enable_publications();
            }
            if let Some(collection) = reading_collection {
                app.enable_reading(collection);
            }
            policy.applications.push(app);
        }
        let mut seen = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        for app in &mut policy.applications {
            crate::sign::check_label(&app.name)?;
            app.validate_controls()?;
            ensure!(names.insert(app.name.clone()), "duplicate application name");
            ensure!(app.program.is_absolute(), "use absolute executable paths");
            let file = File::open(&app.program)
                .with_context(|| format!("open trusted executable {:?}", app.program))?;
            let m = file.metadata()?;
            ensure!(
                m.is_file() && seen.insert((m.dev(), m.ino())),
                "invalid or duplicate application"
            );
            app.executable = Some(file);
        }
        for signer in &policy.external {
            ensure!(
                signer.program.is_absolute() && signer.program.is_file(),
                "invalid signer program"
            );
        }
        Ok(policy)
    }

    pub fn peer(&self, stream: &UnixStream) -> Result<&Application> {
        let mut cred = std::mem::MaybeUninit::<libc::ucred>::uninit();
        let mut size = size_of::<libc::ucred>() as libc::socklen_t;
        // SAFETY: getsockopt is given a correctly sized ucred buffer and a
        // valid socket. Only read the buffer after verifying the output length.
        let peer = unsafe {
            ensure!(
                libc::getsockopt(
                    stream.as_raw_fd(),
                    libc::SOL_SOCKET,
                    libc::SO_PEERCRED,
                    cred.as_mut_ptr().cast(),
                    &mut size
                ) == 0
                    && size as usize == size_of::<libc::ucred>(),
                "unknown peer"
            );
            let peer = cred.assume_init();
            ensure!(peer.uid == libc::geteuid() && peer.pid > 0, "wrong account");
            peer
        };
        let m = fs::metadata(format!("/proc/{}/exe", peer.pid))?;
        self.applications
            .iter()
            .find(|app| {
                app.executable.as_ref().is_some_and(|f| {
                    f.metadata()
                        .is_ok_and(|a| a.dev() == m.dev() && a.ino() == m.ino())
                })
            })
            .context("application denied")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_network::resources::Collection;

    #[test]
    fn public_and_private_writing_require_separate_policies() -> Result<()> {
        let mut publisher = Application::desktop()?;
        publisher.enable_publications();
        let mut chat = Application::desktop()?;
        chat.scoped_value(Record, None, trust_network::channel::EVENT);
        let permits = |app: &Application, schema| {
            app.allows(
                Record,
                "mira",
                "initial",
                &Target {
                    schema: Some(schema),
                    collection: Some(Id::for_obligation(trust_network::Address::of(b"water"))),
                    ..Default::default()
                },
            )
        };
        assert!(permits(&publisher, trust_network::publications::SCHEMA));
        assert!(!permits(&publisher, trust_network::channel::EVENT));
        assert!(permits(&chat, trust_network::channel::EVENT));
        assert!(!permits(&chat, trust_network::publications::SCHEMA));
        Ok(())
    }

    #[test]
    fn listing_permissions_do_not_include_application_signing() -> Result<()> {
        let mut app = Application::desktop()?;
        app.enable_publications();
        let mut target = Target {
            collection: Some(Id::new()?),
            schema: Some(trust_network::publications::SCHEMA),
            ..Default::default()
        };
        assert!(app.allows(Record, "mira", "initial", &target));
        for name in [
            "tn/application/1",
            "tn/application-release/1",
            "tn/application-bundle/1",
        ] {
            target.schema = Some(name);
            assert!(!app.allows(Record, "mira", "initial", &target));
        }

        // Even a policy permitting every IDS record cannot enable a raw signer.
        app.allow.push(Rule {
            operation: Record,
            scope: Scope::default(),
        });
        assert!(app.allows(Record, "mira", "initial", &target));
        for operation in ["raw", "sign", "code", "tn-application-v1"] {
            let policy = serde_json::json!({"operation": operation});
            assert!(serde_json::from_value::<Rule>(policy).is_err());
        }
        Ok(())
    }

    #[test]
    fn file_access_is_limited_to_the_key_library_and_item_shares() -> Result<()> {
        let mut app = Application::desktop()?;
        let subject = Id::new()?;
        let collection = |name| Some(Collection::named(subject, name).collection);
        let mut target = Target {
            collection: collection("personal/library-keys/1"),
            schema: Some("personal/library-key/1"),
            ..Default::default()
        };
        assert!(!app.allows(PrivateValue, "mira", "initial", &target));
        app.enable_files();
        assert!(!app.manager);
        assert!(app.allows(PrivateValue, "mira", "initial", &target));
        assert!(!app.allows(Private, "mira", "initial", &target));
        target.schema = Some("other");
        assert!(!app.allows(PrivateValue, "mira", "initial", &target));
        target.collection = collection("personal/library/1");
        assert!(!app.allows(ItemReader, "mira", "initial", &target));
        target.collection = collection("personal/shares/1");
        assert!(app.allows(ItemReader, "mira", "initial", &target));
        for op in [List, Backup, Reader, Private, Transfer, Record] {
            assert!(!app.allows(op, "mira", "initial", &target));
        }
        Ok(())
    }

    #[test]
    fn reading_is_independent_of_publishing_and_collection_management() -> Result<()> {
        use trust_network::publications::{FOLLOW, READING, REVIEW, SCHEMA, VIEW};
        let mut app = Application::desktop()?;
        let owner = Id::new()?;
        let reading = Id::new()?;
        let other = Id::new()?;
        let reviews = Collection::named(owner, "tn-reviews").collection;
        let allows = |a: &Application, op, id, schema| {
            a.allows(
                op,
                "jo",
                "initial",
                &Target {
                    collection: Some(id),
                    schema: Some(schema),
                    ..Default::default()
                },
            )
        };
        assert!(!allows(&app, PrivateValue, reading, FOLLOW));
        app.enable_reading(reading);
        for schema in [FOLLOW, READING, VIEW] {
            assert!(allows(&app, PrivateValue, reading, schema));
            assert!(!allows(&app, PrivateValue, other, schema));
        }
        assert!(allows(
            &app,
            Record,
            reading,
            trust_network::resources::private::SCHEMA
        ));
        assert!(!allows(
            &app,
            Record,
            other,
            trust_network::resources::private::SCHEMA
        ));
        assert!(!allows(
            &app,
            PrivateValue,
            reading,
            "personal/library-key/1"
        ));
        assert!(!allows(&app, Record, other, SCHEMA));
        assert!(!allows(&app, Record, reviews, REVIEW));
        let works =
            Collection::named(owner, trust_network::publications::work::COLLECTION).collection;
        for schema in trust_network::publications::work::SCHEMAS {
            assert!(!allows(&app, Record, works, schema));
        }
        app.enable_publications();
        for schema in trust_network::publications::work::SCHEMAS {
            assert!(allows(&app, Record, works, schema));
            assert!(!allows(&app, Record, other, schema));
        }
        assert!(allows(&app, Record, other, SCHEMA));
        assert!(allows(&app, Record, reviews, REVIEW));
        assert!(!allows(&app, Record, other, REVIEW));
        assert!(!app.manager && app.interactive);
        for op in [
            List,
            Backup,
            Reader,
            Private,
            PrivateInit,
            Transfer,
            ItemReader,
        ] {
            assert!(!allows(&app, op, reading, FOLLOW));
        }
        Ok(())
    }

    #[test]
    fn order_policy_is_limited_to_the_order_schema_and_collection() -> Result<()> {
        let mut app = Application::desktop()?;
        let owner = Id::new()?;
        let permits = |app: &Application, collection: &str, schema: &str| {
            app.allows(
                Record,
                "jo",
                "initial",
                &Target {
                    collection: Some(Collection::named(owner, collection).collection),
                    schema: Some(schema),
                    ..Default::default()
                },
            )
        };
        let order = "trial/parts-operation/1";
        assert!(!permits(&app, "orders", order));
        app.enable_orders();
        assert!(permits(&app, "orders", order));
        assert!(!permits(&app, "notes", order));
        assert!(!permits(&app, "orders", "personal/note/1"));
        assert!(!app.manager);
        Ok(())
    }

    #[test]
    fn desktop_can_request_note_signatures_without_manager_access() -> Result<()> {
        let app = Application::desktop()?;
        assert!(!app.manager && app.interactive);
        let subject = Id::new()?;
        let allows = |op, name: &str, schema: &str| {
            app.allows(
                op,
                "mira",
                "initial",
                &Target {
                    collection: Some(Collection::named(subject, name).collection),
                    schema: Some(schema),
                    ..Default::default()
                },
            )
        };
        assert!(allows(Record, "notes", "personal/note/1"));
        assert!(!allows(Record, "other", "personal/note/1"));
        assert!(!allows(Record, "notes", "tn/publication/1"));
        assert!(!app.allows(Record, "mira", "initial", &Target::default()));
        for op in [
            List, Vault, Backup, Reader, Private, Register, Transfer, Audit,
        ] {
            assert!(!allows(op, "notes", "personal/note/1"));
        }
        Ok(())
    }
}
