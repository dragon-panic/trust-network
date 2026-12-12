//! Resolve public endpoints and verify challenge-bound decisions.
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use protocol::{Connect, Descriptor};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use transport::pipe::Pipe;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attachment {
    pub profile: String,
    pub collection: Id,
    pub roles: BTreeMap<String, Credential>,
}
impl Attachment {
    /// Decode a public role map obtained through a trusted channel.
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        let pins: Self = serde_json::from_slice(bytes)?;
        ensure!(
            matches!(pins.profile.as_str(), "trust-internet-lab/1" | PROFILE),
            "unsupported attachment profile"
        );
        Ok(pins)
    }

    pub fn role(&self, name: &str) -> Result<Credential> {
        self.roles
            .get(name)
            .copied()
            .with_context(|| format!("unknown role {name}"))
    }
}
pub const PROFILE: &str = "kerux/operators/1";

#[derive(Clone, Deserialize, Serialize)]
pub struct Authority {
    pub issuer: Credential,
    pub endpoint: PathBuf,
}

#[derive(Deserialize)]
pub struct Access {
    pub networks: BTreeMap<String, Authority>,
}
impl Access {
    pub fn authority(&self, id: Id) -> Result<&Authority> {
        self.networks
            .values()
            .find(|a| a.issuer.id == id)
            .context("network not accepted at this endpoint")
    }
}

pub fn connect(path: &Path) -> Result<Pipe> {
    Pipe::connect(path).with_context(|| format!("service unavailable at {}", path.display()))
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Record {
    pub credential: Credential,
    pub endpoint: Option<PathBuf>,
    pub identity: Authority,
}
#[derive(Serialize, Deserialize)]
pub struct Question {
    pub nonce: Id,
    pub decision: Decision,
}
#[derive(Serialize, Deserialize)]
pub enum Decision {
    Locate(Id),
    Admit(Box<Signed<Connect>>),
    Rotate {
        from: Signed<Rotation>,
        to: Box<Signed<Rotation>>,
    },
    Advertise(Signed<Descriptor>),
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rotation {
    pub provider: Credential,
    pub previous: Credential,
    pub next: Credential,
}
impl Statement for Rotation {
    const SCHEMA: &'static str = "kerux/credential-change/1";
}
#[derive(Serialize, Deserialize)]
pub struct Answer {
    pub question: Address,
    pub record: Record,
}
impl Statement for Answer {
    const SCHEMA: &'static str = "kerux/directory-decision/1";
}

impl Authority {
    /// Read and cross-check the network pin in an independent operator attachment.
    pub fn from_attachment(bytes: &[u8]) -> Result<Self> {
        let pins = Attachment::from_json(bytes)?;
        ensure!(pins.profile == PROFILE, "expected an operator attachment");
        let access: Access = serde_json::from_slice(bytes)?;
        let expected = pins.role("network")?;
        let authority = access.authority(expected.id)?;
        ensure!(
            authority.issuer == expected,
            "network differs from attachment"
        );
        Ok(authority.clone())
    }

    /// Resolve the service and open a circuit only if its credential matches the pin.
    pub fn channel(
        &self,
        actor: &crypto::Wallet,
        service: Credential,
    ) -> Result<transport::Channel<Pipe, Pipe>> {
        let record = self.resolve(service.id)?;
        ensure!(
            record.credential == service,
            "service differs from attachment"
        );
        let stream = connect(&record.endpoint.context("service has no route")?)?;
        transport::Channel::connect(stream.try_clone()?, stream, self.issuer.id, actor, service)
    }

    pub fn ask(&self, decision: Decision) -> Result<Record> {
        let request = Question {
            nonce: Id::new()?,
            decision,
        };
        let bytes = serde_json::to_vec(&request)?;
        let mut stream = connect(&self.endpoint)?;
        transport::send(&mut stream, &bytes)?;
        let msg = transport::packet(&mut stream)?.context("directory unavailable")?;
        let reply: std::result::Result<Signed<Answer>, String> = serde_json::from_slice(&msg)?;
        let signed = reply.map_err(anyhow::Error::msg)?;
        signed.verify(self.issuer)?;
        ensure!(
            signed.body.question == Address::of(&bytes),
            "unrelated directory answer"
        );
        Ok(signed.body.record)
    }
    pub fn resolve(&self, id: Id) -> Result<Record> {
        let record = self.ask(Decision::Locate(id))?;
        ensure!(record.credential.id == id, "wrong directory subject");
        Ok(record)
    }
    pub fn admit(&self, opening: &Signed<Connect>) -> Result<()> {
        ensure!(self.issuer.id == opening.body.network, "wrong network");
        let record = self.ask(Decision::Admit(Box::new(opening.clone())))?;
        ensure!(
            record.credential == opening.issuer,
            "caller differs from directory"
        );
        Ok(())
    }
}
