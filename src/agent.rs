//! Local signing over a private Unix socket. Only public credentials and typed
//! statements cross this boundary. Applications never receive a signing seed.
use crate::{Credential, Signed, Signer, Statement};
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
/// One request per connection. A sign request carries compact typed JSON.
/// Only the agent can decide whether that statement is supported.
pub enum Request {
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

#[derive(Serialize, Deserialize)]
pub enum Reply {
    Keys(Vec<Key>),
    Installed(Key),
    Signature(Vec<u8>),
    Locked,
}
pub type Response = std::result::Result<Reply, String>;

#[derive(Clone)]
/// A client for a trusted agent socket. Each operation reconnects so that
/// locking the agent also disables previously issued signing handles.
pub struct Agent {
    socket: PathBuf,
}
impl Agent {
    pub fn new(socket: impl Into<PathBuf>) -> Self {
        Self {
            socket: socket.into(),
        }
    }
    fn request(&self, request: Request) -> Result<Reply> {
        let mut stream = UnixStream::connect(&self.socket).with_context(|| {
            format!(
                "signing agent unavailable at {}, run tn-agent serve",
                self.socket.display()
            )
        })?;
        stream.set_read_timeout(Some(Duration::from_secs(130)))?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;
        transport::send(&mut stream, &serde_json::to_vec(&request)?)?;
        let bytes = transport::packet(&mut stream)?.context("agent closed without replying")?;
        serde_json::from_slice::<Response>(&bytes)?.map_err(anyhow::Error::msg)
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
    /// A caller that already knows the credential can pin it without a listing.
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
        let Reply::Signature(signature) = self.agent.request(request)? else {
            anyhow::bail!("expected signature")
        };
        let signed = Signed {
            issuer: self.credential(),
            body,
            signature,
        };
        signed.verify(self.credential())?;
        Ok(signed)
    }
}
