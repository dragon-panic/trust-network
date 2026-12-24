//! Signed introductions, service descriptors and encrypted request frames.
pub mod authorization;
pub mod channel;
pub mod community;
pub mod contributions;
pub mod directory;
pub mod federation;
pub mod group;
pub mod profiles;
pub mod public;
pub mod recovery;
pub mod resolution;
pub mod resources;
use anyhow::{Result, ensure};
use crypto::{Address, Credential, EphemeralKey, Id, Signed, Signer, Statement};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Descriptor {
    pub profile: String,
    pub description: String,
}
impl Statement for Descriptor {
    const SCHEMA: &'static str = "ids/descriptor/1";
}

pub const PROFILE: &str = "trust-internet/circuit-json-secretbox/1";
/// The signed introduction requires the encrypted limit exchange on this circuit.
pub const RESTRICTED_PROFILE: &str = "trust-internet/circuit-json-secretbox-restricted/1";
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connect {
    pub profile: String,
    pub service_profile: String,
    pub network: Credential,
    pub service: Credential,
    pub recipient: [u8; 32],
}
impl Statement for Connect {
    const SCHEMA: &'static str = "ncs/connect/2";
}
impl Connect {
    pub fn supported(&self) -> bool {
        match self.profile.as_str() {
            PROFILE => {
                !matches!(
                    self.service_profile.as_str(),
                    profiles::RUNTIME
                        | profiles::AGENT
                        | profiles::CONTRIBUTIONS
                        | profiles::GROUP
                        | profiles::CHANNEL
                ) && resources::versioned(&self.service_profile)
            }
            RESTRICTED_PROFILE => {
                authorization::CircuitLimit::supports_profile(&self.service_profile)
            }
            _ => false,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Welcome {
    pub request: Address,
    pub circuit: Id,
    pub sealed_key: Vec<u8>,
}
impl Statement for Welcome {
    const SCHEMA: &'static str = "ncs/established/1";
}

/// The network's decision for this actor/service pair. The revision counts
/// changes to this pair alone, starting at zero for default denial.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConnectPermission {
    pub operation: Id,
    pub actor: Id,
    pub service: Id,
    pub allowed: bool,
    pub revision: u64,
}
impl Statement for ConnectPermission {
    const SCHEMA: &'static str = "ncs/permission/2";
}

pub struct Opening {
    pub request: Signed<Connect>,
    ephemeral: EphemeralKey,
}
impl Opening {
    pub fn begin(
        network: Credential,
        actor: &impl Signer,
        service: Credential,
        service_profile: &str,
    ) -> Result<Self> {
        Self::start(PROFILE, network, actor, service, service_profile)
    }

    /// Sign the requirement for an encrypted limit. Only the service receives
    /// the selected operations and resources after the welcome verifies.
    pub fn restricted(
        network: Credential,
        actor: &impl Signer,
        service: Credential,
        service_profile: &str,
    ) -> Result<Self> {
        Self::start(RESTRICTED_PROFILE, network, actor, service, service_profile)
    }

    fn start(
        profile: &str,
        network: Credential,
        actor: &impl Signer,
        service: Credential,
        service_profile: &str,
    ) -> Result<Self> {
        cost::count("circuit", "opening", 1);
        let ephemeral = EphemeralKey::generate()?;
        let connect = Connect {
            profile: profile.into(),
            service_profile: service_profile.into(),
            network,
            service,
            recipient: ephemeral.public,
        };
        ensure!(connect.supported(), "invalid service profile");
        let request = actor.sign(connect)?;
        Ok(Self { request, ephemeral })
    }
    pub fn finish(self, welcome: &Signed<Welcome>) -> Result<Session> {
        welcome.verify(self.request.body.service)?;
        ensure!(
            welcome.body.request == self.request.reference()?,
            "unrelated circuit introduction"
        );
        Ok(Session {
            id: welcome.body.circuit,
            key: self.ephemeral.receive(&welcome.body.sealed_key)?,
            sent: 0,
            closed: false,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pattern {
    Command,
    Query,
    Subscribe,
}
#[derive(Serialize, Deserialize)]
struct Frame<T> {
    circuit: Id,
    sequence: u64,
    pattern: Pattern,
    reply: bool,
    body: T,
}

pub struct Session {
    id: Id,
    key: [u8; 32],
    sent: u64,
    closed: bool,
}
impl Session {
    pub fn request<T: Serialize>(&mut self, pattern: Pattern, body: &T) -> Result<Vec<u8>> {
        ensure!(!self.closed, "closed circuit");
        let sequence = self
            .sent
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("session exhausted"))?;
        let frame = self.encode(sequence, pattern, false, body)?;
        self.sent = sequence;
        Ok(frame)
    }
    fn encode<T: Serialize>(
        &self,
        sequence: u64,
        pattern: Pattern,
        reply: bool,
        body: T,
    ) -> Result<Vec<u8>> {
        crypto::seal(
            &self.key,
            &serde_json::to_vec(&Frame {
                circuit: self.id,
                sequence,
                pattern,
                reply,
                body,
            })?,
        )
    }
    pub fn response<O: DeserializeOwned>(&self, pattern: Pattern, bytes: &[u8]) -> Result<O> {
        ensure!(!self.closed, "closed circuit");
        let frame: Frame<O> = serde_json::from_slice(&crypto::open(&self.key, bytes)?)?;
        ensure!(
            frame.circuit == self.id
                && frame.reply
                && frame.sequence == self.sent
                && frame.pattern == pattern,
            "uncorrelated response"
        );
        Ok(frame.body)
    }
}

impl Session {
    pub fn server(id: Id, key: [u8; 32]) -> Self {
        Self {
            id,
            key,
            sent: 0,
            closed: false,
        }
    }
    pub fn id(&self) -> Id {
        self.id
    }
    pub fn close(&mut self) {
        self.closed = true;
    }
    pub fn receive<I: DeserializeOwned>(
        &self,
        received: u64,
        bytes: &[u8],
    ) -> Result<(u64, Pattern, I)> {
        ensure!(!self.closed, "closed circuit");
        let frame: Frame<I> = serde_json::from_slice(&crypto::open(&self.key, bytes)?)?;
        ensure!(
            frame.circuit == self.id()
                && !frame.reply
                && Some(frame.sequence) == received.checked_add(1),
            "unexpected circuit frame"
        );

        Ok((frame.sequence, frame.pattern, frame.body))
    }
    pub fn reply<O: Serialize>(
        &self,
        sequence: u64,
        pattern: Pattern,
        result: O,
    ) -> Result<Vec<u8>> {
        self.encode(sequence, pattern, true, result)
    }
}
