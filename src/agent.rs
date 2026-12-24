//! Local signing over a private Unix socket. Only public credentials and typed
//! statements cross this boundary. Applications never receive a signing seed.
pub mod backup;
mod observations;
use crate::activity::Trace;
pub use observations::activity_from_audit;
use observations::exchange;
pub mod private;
pub mod reader;
pub mod review;
pub mod secrets;
pub mod task;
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
    ApplicationsAt(Credential),
    Manage {
        network: Option<Credential>,
        application: String,
        change: Change,
    },
    Choose {
        network: Option<Credential>,
        different: bool,
    },
    Activate {
        recognized: Option<Credential>,
    },
    Check {
        handle: Id,
    },
    ManagerReadTask {
        key: Key,
        route: task::ReadTask,
    },
    PrepareTask {
        handle: Id,
        task: Box<task::Task>,
    },
    ActivateTask {
        ticket: Id,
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
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fresh: Option<Id>,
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
    /// Inspection only. A binding change can invalidate current connections.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<review::Review>,
}

#[derive(Serialize, Deserialize)]
pub enum Reply {
    Secrets(Box<secrets::Outcome>),
    Backup(Box<backup::Outcome>),
    Transfer(Box<transfer::Outcome>),
    Private(private::Output),
    Applications(Vec<Application>),
    Selected(Id),
    TaskTicket(Id),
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
    trace: Trace,
    socket: PathBuf,
}
impl Agent {
    pub fn new(socket: impl Into<PathBuf>) -> Self {
        Self {
            socket: socket.into(),
            trace: Trace::default(),
        }
    }
    /// Attribute requests on this client and the signers it creates.
    pub fn observed(&self, trace: &Trace) -> Self {
        Self {
            socket: self.socket.clone(),
            trace: trace.clone(),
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
    fn request<T>(&self, request: Request, check: impl FnOnce(Reply) -> Result<T>) -> Result<T> {
        exchange(&self.trace, || self.connect(), request, check).map(|(_, value)| value)
    }
    pub fn applications(&self) -> Result<Vec<Application>> {
        self.applications_at(None)
    }
    /// Inspect only bindings for this exact issuer, or the separate unscoped bindings.
    pub fn applications_at(&self, network: Option<Credential>) -> Result<Vec<Application>> {
        let request = network.map_or(Request::Applications, Request::ApplicationsAt);
        self.request(request, |reply| match reply {
            Reply::Applications(apps) => Ok(apps),
            _ => anyhow::bail!("expected application list"),
        })
    }
    pub fn manage(&self, application: &str, change: Change) -> Result<Application> {
        self.manage_at(None, application, change)
    }
    /// Change a binding without contacting a directory or enrolling the persona.
    pub fn manage_at(
        &self,
        network: Option<Credential>,
        application: &str,
        change: Change,
    ) -> Result<Application> {
        self.request(
            Request::Manage {
                network,
                application: application.into(),
                change,
            },
            |reply| {
                let Reply::Applications(mut apps) = reply else {
                    anyhow::bail!("expected application")
                };
                apps.pop()
                    .filter(|a| a.name == application)
                    .context("unexpected application")
            },
        )
    }
    /// Ask for the remembered persona, or prompt in the agent terminal.
    /// Set `different` to ask again. Supply the trusted network for a fresh IRS
    /// lookup. Without a network this uses a separate, unscoped binding.
    pub fn persona(&self, network: Option<&Authority>, different: bool) -> Result<Persona> {
        self.choose(
            network.map(|authority| authority.issuer),
            network,
            different,
        )
    }
    /// Select the initial key in this issuer's scope without a directory lookup.
    pub fn offline_persona(&self, issuer: Credential, different: bool) -> Result<Persona> {
        self.choose(Some(issuer), None, different)
    }
    fn choose(
        &self,
        issuer: Option<Credential>,
        network: Option<&Authority>,
        different: bool,
    ) -> Result<Persona> {
        let (stream, subject) = exchange(
            &self.trace,
            || self.connect(),
            Request::Choose {
                network: issuer,
                different,
            },
            |reply| match reply {
                Reply::Selected(subject) => Ok(subject),
                _ => anyhow::bail!("expected selected subject"),
            },
        )?;
        let (recognized, trace) = match network {
            Some(n) if self.trace.enabled() => {
                let trace = self.trace.context(n.issuer.id, subject);
                let recognized = n.observed(&trace).resolve(subject)?.credential;
                (Some(recognized), trace)
            }
            Some(n) => (Some(n.resolve(subject)?.credential), self.trace.clone()),
            None => (None, self.trace.clone()),
        };
        let (stream, (credential, handle)) = exchange(
            &trace,
            || Ok(stream),
            Request::Activate { recognized },
            |reply| {
                let Reply::Ready { credential, handle } = reply else {
                    anyhow::bail!("expected signing handle")
                };
                ensure!(
                    credential.id == subject && recognized.is_none_or(|c| c == credential),
                    "wrong persona credential"
                );
                Ok((credential, handle))
            },
        )?;
        Ok(Persona {
            agent: self.clone(),
            stream: std::sync::Mutex::new(stream),
            credential,
            handle,
            trace,
        })
    }
    /// List only the public keys visible to this executable.
    pub fn keys(&self) -> Result<Vec<Key>> {
        self.request(Request::List, |reply| match reply {
            Reply::Keys(keys) => Ok(keys),
            _ => anyhow::bail!("expected public credentials"),
        })
    }
    pub fn lock(&self) -> Result<()> {
        self.request(Request::Lock, |reply| match reply {
            Reply::Locked => Ok(()),
            _ => anyhow::bail!("expected agent lock"),
        })
    }
    /// Use `initial` for a new identity. Other names retain its GUID.
    pub fn create(&self, identity: &str, name: &str) -> Result<AgentSigner> {
        self.install(identity, name, None, None)
    }
    /// Reserve a random GUID before creating a new persona. A manager can
    /// recover a lost reply with the same name and GUID.
    pub fn create_fresh(&self, identity: &str, subject: Id) -> Result<AgentSigner> {
        self.install(identity, "initial", None, Some(subject))
    }
    /// Supply a local path for the agent to open after confirmation.
    pub fn import(&self, identity: &str, name: &str, path: &Path) -> Result<AgentSigner> {
        self.install(identity, name, Some(std::path::absolute(path)?), None)
    }
    fn install(
        &self,
        identity: &str,
        name: &str,
        path: Option<PathBuf>,
        fresh: Option<Id>,
    ) -> Result<AgentSigner> {
        let request = match path {
            Some(path) => Request::Import {
                identity: identity.into(),
                name: name.into(),
                path,
            },
            None => Request::Create {
                identity: identity.into(),
                name: name.into(),
                fresh,
            },
        };
        self.request(request, |reply| {
            let Reply::Installed(key) = reply else {
                anyhow::bail!("expected installed key")
            };
            ensure!(
                key.identity == identity
                    && key.name == name
                    && fresh.is_none_or(|id| key.credential.id == id),
                "agent returned the wrong key"
            );
            Ok(self.signer(key))
        })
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
    /// Observe this key's requests without changing the manager or key.
    pub fn observed(&self, trace: &Trace) -> Self {
        Self {
            agent: self.agent.observed(trace),
            key: self.key.clone(),
        }
    }
    /// Ask for one priced retention agreement with its signed offer.
    pub fn retain(
        &self,
        offer: &Signed<custody::Provider>,
        agreement: custody::Agreement,
    ) -> Result<Signed<custody::Agreement>> {
        self.agent.request(
            Request::Retention {
                key: self.key.clone(),
                offer: Box::new(offer.clone()),
                agreement: Box::new(agreement.clone()),
            },
            |reply| verified(self.credential(), agreement, reply),
        )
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
        self.agent
            .request(request, |reply| verified(self.credential(), body, reply))
    }
}

/// An opaque, connection-bound signer. Drop or close it to end this approval.
/// Lock, expiry, a changed selection or unbinding require a new request.
pub struct Persona {
    agent: Agent,
    trace: Trace,
    stream: std::sync::Mutex<UnixStream>,
    credential: Credential,
    handle: Id,
}

impl Persona {
    /// Observe just this action while borrowing the existing live connection.
    pub fn observed(&self, trace: &Trace) -> impl Signer + '_ {
        ObservedPersona {
            persona: self,
            trace: trace.clone(),
        }
    }

    fn request<T>(&self, request: Request, check: impl FnOnce(Reply) -> Result<T>) -> Result<T> {
        self.request_with(&self.trace, request, check)
    }

    fn request_with<T>(
        &self,
        trace: &Trace,
        request: Request,
        check: impl FnOnce(Reply) -> Result<T>,
    ) -> Result<T> {
        let stream = self
            .stream
            .lock()
            .map_err(|_| anyhow::anyhow!("agent connection failed"))?;
        exchange(trace, || Ok(&*stream), request, check).map(|(_, value)| value)
    }

    /// Recheck the live selection before using local data after a prompt.
    pub fn check(&self) -> Result<()> {
        self.check_observed(&self.trace)
    }

    /// Recheck the selection on the existing connection for this action.
    pub fn check_observed(&self, trace: &Trace) -> Result<()> {
        self.request_with(
            trace,
            Request::Check {
                handle: self.handle,
            },
            |reply| {
                ensure!(
                    matches!(reply, Reply::Selected(id) if id == self.id()),
                    "no active persona"
                );
                Ok(())
            },
        )
    }

    fn sign_with<T: Statement>(&self, trace: &Trace, body: T) -> Result<Signed<T>> {
        self.request_with(
            trace,
            Request::SignAs {
                handle: self.handle,
                schema: T::SCHEMA.into(),
                body: serde_json::to_string(&body)?,
            },
            |reply| verified(self.credential, body, reply),
        )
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
        self.sign_with(&self.trace, body)
    }
}

struct ObservedPersona<'a> {
    persona: &'a Persona,
    trace: Trace,
}
impl Signer for ObservedPersona<'_> {
    fn credential(&self) -> Credential {
        self.persona.credential
    }
    fn sign<T: Statement>(&self, body: T) -> Result<Signed<T>> {
        self.persona.sign_with(&self.trace, body)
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
