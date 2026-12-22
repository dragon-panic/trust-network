//! Local signing over a private Unix socket. Only public credentials and typed
//! statements cross this boundary. Applications never receive a signing seed.
pub mod backup;
pub mod private;
pub mod reader;
pub mod secrets;
pub mod transfer;
use crate::{Authority, Credential, Id, Signed, Signer, Statement};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    os::unix::net::UnixStream,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
/// A local name and its public signing credential.
pub struct Key {
    pub identity: String,
    pub name: String,
    pub credential: Credential,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
/// Management calls use fresh connections. A persona connection carries
/// Choose, Activate, then handle-scoped requests until disconnect.
/// Only the agent can decide whether that statement is supported.
pub enum Request {
    Secrets {
        domain: private::Domain,
        op: Box<secrets::Operation>,
    },
    Retention {
        key: Key,
        offer: Box<Signed<custody::Provider>>,
        agreement: Box<custody::Agreement>,
    },
    Backup(Box<backup::Operation>),
    Transfer(Box<transfer::Operation>),
    Reader {
        key: Key,
        details: Box<reader::Reader>,
        previous: Option<Box<Signed<crate::authorization::Grant>>>,
    },
    Private {
        domain: private::Domain,
        operation: private::Access,
    },
    Applications,
    Manage {
        application: String,
        change: Change,
    },
    Choose {
        different: bool,
    },
    Activate {
        recognized: Option<Credential>,
    },
    Check {
        handle: Id,
    },
    ReaderAs {
        handle: Id,
        details: Box<reader::Reader>,
        previous: Option<Box<Signed<crate::authorization::Grant>>>,
    },
    PrivateAs {
        handle: Id,
        domain: private::Domain,
        operation: private::Access,
    },
    SignAs {
        handle: Id,
        schema: String,
        body: String,
    },
    List,
    Lock,
    Create {
        identity: String,
        name: String,
    },
    Import {
        identity: String,
        name: String,
        path: PathBuf,
    },
    Sign {
        key: Key,
        schema: String,
        body: String,
    },
}

/// Management decisions refer to names known only to the trusted interface.
#[derive(Serialize, Deserialize)]
pub enum Change {
    Bind(String),
    Unbind(String),
    Use(String),
    Clear,
}

/// Local application policy and remembered choices, available only to managers.
#[derive(Serialize, Deserialize)]
pub struct Application {
    pub name: String,
    pub program: PathBuf,
    pub manager: bool,
    pub interactive: bool,
    pub confirm_connect: bool,
    /// Operator-configured rules.
    pub allow: serde_json::Value,
    /// Rules available with the current default, before target checks.
    pub effective: serde_json::Value,
    pub personas: Vec<String>,
    pub active: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub enum Reply {
    Secrets(Box<secrets::Outcome>),
    Backup(Box<backup::Outcome>),
    Transfer(Box<transfer::Outcome>),
    Private(private::Output),
    Applications(Vec<Application>),
    Selected(Id),
    Ready { credential: Credential, handle: Id },
    Keys(Vec<Key>),
    Installed(Key),
    Signature(Vec<u8>),
    Locked,
}
pub type Response = std::result::Result<Reply, String>;

#[derive(Clone)]
/// A client for a trusted agent socket. Applications use [Agent::persona].
/// Named keys, inventory and binding changes require a trusted manager.
pub struct Agent {
    socket: PathBuf,
}
impl Agent {
    pub fn new(socket: impl Into<PathBuf>) -> Self {
        Self {
            socket: socket.into(),
        }
    }
    fn connect(&self) -> Result<UnixStream> {
        let stream = UnixStream::connect(&self.socket).with_context(|| {
            format!(
                "signing agent unavailable at {}, run tn-agent serve",
                self.socket.display()
            )
        })?;
        stream.set_read_timeout(Some(Duration::from_secs(130)))?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;
        Ok(stream)
    }
    fn request(&self, request: Request) -> Result<Reply> {
        exchange(&mut self.connect()?, request)
    }
    pub fn applications(&self) -> Result<Vec<Application>> {
        let Reply::Applications(apps) = self.request(Request::Applications)? else {
            anyhow::bail!("expected application list")
        };
        Ok(apps)
    }
    pub fn manage(&self, application: &str, change: Change) -> Result<Application> {
        let Reply::Applications(mut apps) = self.request(Request::Manage {
            application: application.into(),
            change,
        })?
        else {
            anyhow::bail!("expected application")
        };
        apps.pop()
            .filter(|a| a.name == application)
            .context("unexpected application")
    }
    /// Ask for the remembered persona, or prompt in the agent terminal.
    /// Set `different` to ask again. Supply the trusted network for a fresh IRS
    /// lookup. Without a network this selects the initial credential.
    pub fn persona(&self, network: Option<&Authority>, different: bool) -> Result<Persona> {
        let mut stream = self.connect()?;
        let Reply::Selected(subject) = exchange(&mut stream, Request::Choose { different })? else {
            anyhow::bail!("expected selected subject")
        };
        let recognized = network
            .map(|n| n.resolve(subject).map(|r| r.credential))
            .transpose()?;
        let Reply::Ready { credential, handle } =
            exchange(&mut stream, Request::Activate { recognized })?
        else {
            anyhow::bail!("expected signing handle")
        };
        ensure!(
            credential.id == subject && recognized.is_none_or(|c| c == credential),
            "wrong persona credential"
        );
        Ok(Persona {
            stream: std::sync::Mutex::new(stream),
            credential,
            handle,
        })
    }
    /// List only the public keys visible to this executable.
    pub fn keys(&self) -> Result<Vec<Key>> {
        let Reply::Keys(keys) = self.request(Request::List)? else {
            anyhow::bail!("expected public credentials")
        };
        Ok(keys)
    }
    pub fn lock(&self) -> Result<()> {
        ensure!(
            matches!(self.request(Request::Lock)?, Reply::Locked),
            "expected agent lock"
        );
        Ok(())
    }
    /// Use `initial` for a new identity. Other names retain its GUID.
    pub fn create(&self, identity: &str, name: &str) -> Result<AgentSigner> {
        self.install(identity, name, None)
    }
    /// Supply a local path for the agent to open after confirmation.
    pub fn import(&self, identity: &str, name: &str, path: &Path) -> Result<AgentSigner> {
        self.install(identity, name, Some(std::path::absolute(path)?))
    }
    fn install(&self, identity: &str, name: &str, path: Option<PathBuf>) -> Result<AgentSigner> {
        let request = match path {
            Some(path) => Request::Import {
                identity: identity.into(),
                name: name.into(),
                path,
            },
            None => Request::Create {
                identity: identity.into(),
                name: name.into(),
            },
        };
        let Reply::Installed(key) = self.request(request)? else {
            anyhow::bail!("expected installed key")
        };
        ensure!(
            key.identity == identity && key.name == name,
            "agent returned the wrong key"
        );
        Ok(self.signer(key))
    }
    /// A manager can pin a known credential without a listing.
    pub fn signer(&self, key: Key) -> AgentSigner {
        AgentSigner {
            agent: self.clone(),
            key,
        }
    }
    pub fn select(&self, identity: &str, name: &str) -> Result<AgentSigner> {
        let key = self
            .keys()?
            .into_iter()
            .find(|k| k.identity == identity && k.name == name)
            .context("unknown agent key")?;
        Ok(self.signer(key))
    }
}

#[derive(Clone)]
/// A credential-bound signing handle. Every response must verify over the
/// original statement even if the process at the socket has changed.
pub struct AgentSigner {
    agent: Agent,
    key: Key,
}
impl AgentSigner {
    /// Ask for one priced retention agreement with its signed offer.
    pub fn retain(
        &self,
        offer: &Signed<custody::Provider>,
        agreement: custody::Agreement,
    ) -> Result<Signed<custody::Agreement>> {
        let reply = self.agent.request(Request::Retention {
            key: self.key.clone(),
            offer: Box::new(offer.clone()),
            agreement: Box::new(agreement.clone()),
        })?;
        verified(self.credential(), agreement, reply)
    }
}
impl Signer for AgentSigner {
    fn credential(&self) -> Credential {
        self.key.credential
    }
    fn sign<T: Statement>(&self, body: T) -> Result<Signed<T>> {
        let request = Request::Sign {
            key: self.key.clone(),
            schema: T::SCHEMA.into(),
            body: serde_json::to_string(&body)?,
        };
        verified(self.credential(), body, self.agent.request(request)?)
    }
}

fn exchange(mut stream: &mut UnixStream, request: Request) -> Result<Reply> {
    transport::send(&mut stream, &serde_json::to_vec(&request)?)?;
    let bytes = transport::packet(&mut stream)?.context("agent closed without replying")?;
    serde_json::from_slice::<Response>(&bytes)?.map_err(anyhow::Error::msg)
}

/// An opaque, connection-bound signer. Drop or close it to end this approval.
/// Lock, expiry, a changed selection or unbinding require a new request.
pub struct Persona {
    stream: std::sync::Mutex<UnixStream>,
    credential: Credential,
    handle: Id,
}

impl Persona {
    fn request(&self, request: Request) -> Result<Reply> {
        let mut stream = self
            .stream
            .lock()
            .map_err(|_| anyhow::anyhow!("agent connection failed"))?;
        exchange(&mut stream, request)
    }

    /// Recheck the live selection before using local data after a prompt.
    pub fn check(&self) -> Result<()> {
        ensure!(
            matches!(self.request(Request::Check { handle: self.handle })?,
                         Reply::Selected(id) if id == self.id()),
            "no active persona"
        );
        Ok(())
    }

    pub fn close(self) -> Result<()> {
        self.stream
            .into_inner()
            .map_err(|_| anyhow::anyhow!("agent connection failed"))?
            .shutdown(std::net::Shutdown::Both)?;
        Ok(())
    }
}

impl Signer for Persona {
    fn credential(&self) -> Credential {
        self.credential
    }
    fn sign<T: Statement>(&self, body: T) -> Result<Signed<T>> {
        let reply = self.request(Request::SignAs {
            handle: self.handle,
            schema: T::SCHEMA.into(),
            body: serde_json::to_string(&body)?,
        })?;
        verified(self.credential, body, reply)
    }
}

fn verified<T: Statement>(issuer: Credential, body: T, reply: Reply) -> Result<Signed<T>> {
    let Reply::Signature(signature) = reply else {
        anyhow::bail!("expected signature")
    };
    let signed = Signed {
        issuer,
        body,
        signature,
    };
    signed.verify(issuer)?;
    Ok(signed)
}
