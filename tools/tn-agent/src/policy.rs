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
}
use Operation::*;

#[derive(Default)]
pub struct Target<'a> {
    pub network: Option<Id>,
    pub service: Option<Credential>,
    pub collection: Option<Id>,
    pub schema: Option<&'a str>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Scope {
    identity: Option<String>,
    key: Option<String>,
    network: Option<String>,
    service: Option<Credential>,
    collection: Option<String>,
    schema: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    operation: Operation,
    #[serde(default)]
    scope: Scope,
}
impl Rule {
    fn matches(&self, op: Operation, identity: &str, key: &str, target: &Target) -> bool {
        let s = &self.scope;
        self.operation == op
            && s.identity.as_ref().is_none_or(|i| i == identity)
            && s.key.as_ref().is_none_or(|k| k == key)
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
    applications: Vec<Application>,
    #[serde(default)]
    pub external: Vec<External>,
}
impl Policy {
    pub fn load(path: Option<&Path>) -> Result<Self> {
        let mut policy = if let Some(path) = path {
            serde_json::from_reader(File::open(path)?)?
        } else {
            Self {
                applications: vec![Application {
                    program: env::current_exe()?.with_file_name("tn"),
                    confirm_connect: false,
                    allow: [
                        List, Lock, Create, Import, Connect, Register, Rotate, Record, Schema,
                        Audit,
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
        let mut seen = std::collections::HashSet::new();
        for app in &mut policy.applications {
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
