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

#[derive(Default)]
pub struct Target<'a> {
    pub network: Option<Id>,
    pub service: Option<Credential>,
    pub collection: Option<Id>,
    pub schema: Option<&'a str>,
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
                Connect | Register | Rotate | Private | Vault | Store | Reveal
            ))
            && (s.service.is_none()
                || matches!(self.operation, Connect | Reader | Retain | Delivery))
            && (s.collection.is_none()
                || matches!(
                    self.operation,
                    Record | Private | Reader | Vault | Store | Reveal
                ))
            && (s.schema.is_none() || matches!(self.operation, Record | Schema))
    }
    fn names(&self, identity: &str, key: &str) -> bool {
        self.scope.identity.as_deref().is_none_or(|i| i == identity)
            && self.scope.key.as_deref().is_none_or(|k| k == key)
    }
    fn signing(&self) -> bool {
        matches!(
            self.operation,
            Connect | Register | Rotate | Record | Schema | Audit
        )
    }
    fn matches(&self, op: Operation, identity: &str, key: &str, target: &Target) -> bool {
        let s = &self.scope;
        self.operation == op
            && self.names(identity, key)
            && s.network
                .as_ref()
                .is_none_or(|n| target.network.is_some_and(|id| id.to_string() == *n))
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
    #[serde(skip)]
    executable: Option<File>,
}
impl Application {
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
        Self::for_console(path, false)
    }
    pub fn for_console(path: Option<&Path>, files: bool) -> Result<Self> {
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
                    executable: None,
                }],
                external: vec![],
            }
        };
        if files {
            ensure!(
                path.is_none(),
                "configure tn-app explicitly with a custom policy"
            );
            policy.applications.push(Application {
                name: "tn-app".into(),
                manager: true,
                interactive: false,
                program: env::current_exe()?.with_file_name("tn-app"),
                confirm_connect: false,
                allow: [List, Connect, Private, Reader, Record]
                    .into_iter()
                    .map(|operation| Rule {
                        operation,
                        scope: Scope::default(),
                    })
                    .collect(),
                executable: None,
            });
        }
        let mut seen = std::collections::HashSet::new();
        let mut names = std::collections::HashSet::new();
        for app in &mut policy.applications {
            crate::sign::check_label(&app.name)?;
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
