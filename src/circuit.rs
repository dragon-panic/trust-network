//! The selected NCS checks its directory and both roles before creating a circuit.
//! Sessions have fresh keys. Only lasting connect permissions enter its stream.
use crate::{
    crypto::{self, Address, Credential, EphemeralKey, Id, Signed, Statement, Wallet},
    identity::{Directory, resolve_credential},
    store::{Aggregate, Stream},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::BTreeSet, path::Path};

#[derive(Serialize, Deserialize)]
pub enum CircuitEvent {
    PermissionChanged {
        actor: Id,
        service: Id,
        allowed: bool,
    },
}
#[derive(Default)]
struct Permissions(BTreeSet<(Id, Id)>);
impl Aggregate for Permissions {
    type Event = CircuitEvent;
    fn apply(&mut self, event: &CircuitEvent) {
        let CircuitEvent::PermissionChanged {
            actor,
            service,
            allowed,
        } = *event;
        if allowed {
            self.0.insert((actor, service));
        } else {
            self.0.remove(&(actor, service));
        }
    }
}

pub const PROFILE: &str = "trust-internet/circuit-json-secretbox/1";
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Connect {
    pub profile: String,
    pub network: Id,
    pub service: Credential,
    pub recipient: [u8; 32],
}
impl Statement for Connect {
    const SCHEMA: &'static str = "ncs/connect/1";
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

pub struct Opening {
    pub request: Signed<Connect>,
    ephemeral: EphemeralKey,
}
impl Opening {
    pub fn begin(network: Id, actor: &Wallet, service: Credential) -> Result<Self> {
        crate::cost::count("circuit", "opening", 1);
        let ephemeral = EphemeralKey::generate()?;
        let request = actor.sign(Connect {
            profile: PROFILE.to_owned(),
            network,
            service,
            recipient: ephemeral.public,
        })?;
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

#[derive(Clone)]
pub struct Ncs {
    authority: Credential,
    permissions: Stream<Permissions>,
}
impl Ncs {
    pub fn at(root: &Path, authority: Credential) -> Self {
        Self {
            authority,
            permissions: Stream::new(root.join(authority.id.to_string()).join("ncs")),
        }
    }
    pub fn permit(&self, admin: &Wallet, actor: Id, service: Id, allowed: bool) -> Result<()> {
        ensure!(
            admin.credential() == self.authority,
            "NCS authority required"
        );
        self.permissions.decide(|state, _| {
            let changed = state.0.contains(&(actor, service)) != allowed;
            Ok((
                changed.then_some(CircuitEvent::PermissionChanged {
                    actor,
                    service,
                    allowed,
                }),
                (),
            ))
        })
    }
    pub(crate) fn check(&self, actor: Id, service: Id) -> Result<()> {
        ensure!(
            self.permissions.state()?.0.contains(&(actor, service)),
            "circuit permission denied"
        );
        Ok(())
    }
    pub fn establish(
        &self,
        root: &Path,
        directory: &Directory,
        actor: &Wallet,
        service: &Wallet,
    ) -> Result<Circuit> {
        let opening = Opening::begin(directory.authority.id, actor, service.credential())?;
        let (mut circuit, welcome) = self.accept(root, directory, service, &opening.request)?;
        circuit.session = opening.finish(&welcome)?;
        Ok(circuit)
    }
    pub fn accept(
        &self,
        root: &Path,
        directory: &Directory,
        service: &Wallet,
        request: &Signed<Connect>,
    ) -> Result<(Circuit, Signed<Welcome>)> {
        ensure!(
            request.body.profile == PROFILE && request.body.network == directory.authority.id,
            "unsupported circuit profile or network"
        );
        ensure!(
            request.body.service == service.credential()
                && request.body.service == resolve_credential(root, directory, service.id())?,
            "unrecognized service endpoint"
        );
        let actor = resolve_credential(root, directory, request.issuer.id)?;
        request.verify(actor)?;
        self.check(actor.id, service.id())?;
        Circuit::admitted(Gate::Local(self.clone()), service, request)
    }
}
pub(crate) enum Gate {
    Local(Ncs),
    Network(Box<(crate::operators::Authority, Signed<Connect>)>),
}
impl Circuit {
    pub(crate) fn admitted(
        gate: Gate,
        service: &Wallet,
        request: &Signed<Connect>,
    ) -> Result<(Circuit, Signed<Welcome>)> {
        let actor = request.issuer;
        ensure!(
            request.body.profile == PROFILE && request.body.service == service.credential(),
            "wrong service or circuit profile"
        );
        request.verify(actor)?;
        let key = crypto::random()?;
        let id = Id::new()?;
        let welcome = service.sign(Welcome {
            request: request.reference()?,
            circuit: id,
            sealed_key: crypto::deliver_key(&request.body.recipient, &key)?,
        })?;
        let session = Session {
            id,
            key,
            sent: 0,
            closed: false,
        };
        Ok((
            Circuit {
                gate,
                actor,
                service: service.credential(),
                session,
                received: 0,
            },
            welcome,
        ))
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

/// Available only inside an authenticated service dispatch.
pub struct Caller {
    actor: Credential,
    target: Credential,
    pattern: Pattern,
}
impl Caller {
    pub fn for_service(&self, target: Credential, pattern: Pattern) -> Result<Credential> {
        ensure!(
            self.target == target && self.pattern == pattern,
            "wrong circuit destination or interaction pattern"
        );
        Ok(self.actor)
    }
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
pub struct Circuit {
    gate: Gate,
    actor: Credential,
    service: Credential,
    session: Session,
    received: u64,
}
impl Circuit {
    pub fn id(&self) -> Id {
        self.session.id
    }
    pub fn close(&mut self) {
        self.session.closed = true;
    }
    pub fn request<T: Serialize>(&mut self, pattern: Pattern, body: &T) -> Result<Vec<u8>> {
        self.session.request(pattern, body)
    }
    pub fn response<O: DeserializeOwned>(&self, pattern: Pattern, bytes: &[u8]) -> Result<O> {
        self.session.response(pattern, bytes)
    }
    pub fn dispatch<I: DeserializeOwned, O: Serialize>(
        &mut self,
        bytes: &[u8],
        handler: impl FnOnce(&Caller, I) -> Result<O>,
    ) -> Result<Vec<u8>> {
        ensure!(!self.session.closed, "closed circuit");
        let frame: Frame<I> = serde_json::from_slice(&crypto::open(&self.session.key, bytes)?)?;
        ensure!(
            frame.circuit == self.id()
                && !frame.reply
                && Some(frame.sequence) == self.received.checked_add(1),
            "unexpected circuit frame"
        );
        match &self.gate {
            Gate::Local(ncs) => ncs.check(self.actor.id, self.service.id)?,
            Gate::Network(binding) => binding.0.admit(&binding.1)?,
        }
        self.received = frame.sequence;
        let caller = Caller {
            actor: self.actor,
            target: self.service,
            pattern: frame.pattern,
        };
        let result = handler(&caller, frame.body)?;
        self.session
            .encode(frame.sequence, frame.pattern, true, result)
    }
    pub fn call<I: Serialize + DeserializeOwned, O: Serialize + DeserializeOwned>(
        &mut self,
        pattern: Pattern,
        input: &I,
        handler: impl FnOnce(&Caller, I) -> Result<O>,
    ) -> Result<O> {
        let bytes = self.request(pattern, input)?;
        let reply = self.dispatch(&bytes, handler)?;
        self.response(pattern, &reply)
    }
}
