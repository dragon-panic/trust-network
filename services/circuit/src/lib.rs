//! The selected NCS checks its directory and both roles before creating a circuit.
//! Sessions have fresh keys. Only lasting connect permissions enter its stream.
use anyhow::{Result, ensure};
use crypto::{Credential, Id, Signed, Wallet};
use directory::Directory;
pub use protocol::{Connect, ConnectPermission, Opening, PROFILE, Pattern, Session, Welcome};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::BTreeMap, path::Path};
use store::{Aggregate, Stream};

#[derive(Serialize, Deserialize)]
pub enum CircuitEvent {
    PermissionChanged {
        actor: Id,
        service: Id,
        allowed: bool,
    },
}
#[derive(Default)]
struct Permissions(BTreeMap<(Id, Id), (bool, u64)>);
impl Permissions {
    fn current(&self, actor: Id, service: Id) -> (bool, u64) {
        self.0.get(&(actor, service)).copied().unwrap_or_default()
    }
}
impl Aggregate for Permissions {
    type Event = CircuitEvent;
    fn apply(&mut self, event: &CircuitEvent) {
        let CircuitEvent::PermissionChanged {
            actor,
            service,
            allowed,
        } = *event;
        let decision = self.0.entry((actor, service)).or_default();
        *decision = (allowed, decision.1 + 1);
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
    pub fn permit(
        &self,
        admin: &Wallet,
        actor: Id,
        service: Id,
        allowed: bool,
    ) -> Result<Signed<ConnectPermission>> {
        ensure!(
            admin.credential() == self.authority,
            "NCS authority required"
        );
        let revision = self.permissions.decide(|state, _| {
            let (prior, revision) = state.current(actor, service);
            let changed = prior != allowed;
            Ok((
                changed.then_some(CircuitEvent::PermissionChanged {
                    actor,
                    service,
                    allowed,
                }),
                revision + u64::from(changed),
            ))
        })?;
        admin.sign(ConnectPermission {
            actor,
            service,
            allowed,
            revision,
        })
    }
    pub fn check(&self, actor: Id, service: Id) -> Result<()> {
        ensure!(
            self.permissions.state()?.current(actor, service).0,
            "circuit permission denied"
        );
        Ok(())
    }
    pub fn establish(
        &self,
        directory: &Directory,
        actor: &impl crypto::Signer,
        service: &Wallet,
        profile: &str,
    ) -> Result<Circuit> {
        let opening = Opening::begin(directory.authority.id, actor, service.credential(), profile)?;
        let (mut circuit, welcome) = self.accept(directory, service, &opening.request)?;
        circuit.session = opening.finish(&welcome)?;
        Ok(circuit)
    }
    pub fn accept(
        &self,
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
                && request.body.service == directory.credential(service.id())?,
            "unrecognized service endpoint"
        );
        let actor = directory.credential(request.issuer.id)?;
        request.verify(actor)?;
        self.check(actor.id, service.id())?;
        Circuit::admitted(
            Gate::Local(self.clone(), directory.clone()),
            service,
            request,
        )
    }
}
enum Gate {
    Local(Ncs, Directory),
    Network(
        Box<(client::Authority, Signed<Connect>)>,
        std::time::Instant,
    ),
}
impl Circuit {
    pub fn accept_remote(
        authority: &client::Authority,
        service: &Wallet,
        request: &Signed<Connect>,
    ) -> Result<(Self, Signed<Welcome>)> {
        let until = std::time::Instant::now() + authority.admission(request)?;
        Self::admitted(
            Gate::Network(Box::new((authority.clone(), request.clone())), until),
            service,
            request,
        )
    }
    fn admitted(
        gate: Gate,
        service: &Wallet,
        request: &Signed<Connect>,
    ) -> Result<(Circuit, Signed<Welcome>)> {
        let actor = request.issuer;
        ensure!(
            request.body.profile == PROFILE
                && request.body.service == service.credential()
                && protocol::resources::versioned(&request.body.service_profile),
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
        let session = Session::server(id, key);
        Ok((
            Circuit {
                gate,
                profile: request.body.service_profile.clone(),
                actor,
                service: service.credential(),
                session,
                received: 0,
            },
            welcome,
        ))
    }
}

/// Available only inside an authenticated service dispatch.
pub struct Caller {
    profile: String,
    actor: Credential,
    target: Credential,
    pattern: Pattern,
}
impl Caller {
    pub fn profile(&self) -> &str {
        &self.profile
    }
    pub fn for_service(&self, target: Credential, pattern: Pattern) -> Result<Credential> {
        ensure!(
            self.target == target && self.pattern == pattern,
            "wrong circuit destination or interaction pattern"
        );
        Ok(self.actor)
    }
}

pub struct Circuit {
    profile: String,
    gate: Gate,
    actor: Credential,
    service: Credential,
    session: Session,
    received: u64,
}
impl Circuit {
    pub fn id(&self) -> Id {
        self.session.id()
    }
    pub fn close(&mut self) {
        self.session.close();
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
        let (sequence, pattern, body) = self.session.receive(self.received, bytes)?;
        match &mut self.gate {
            Gate::Local(ncs, directory) => {
                ncs.check(self.actor.id, self.service.id)?;
                ensure!(
                    directory.credential(self.actor.id)? == self.actor
                        && directory.credential(self.service.id)? == self.service,
                    "credential changed"
                );
            }
            Gate::Network(binding, until) => {
                use protocol::public::MirrorRequest;
                // Authenticate and parse the actual frame. The pattern alone
                // cannot distinguish a public read from another query.
                let now = std::time::Instant::now();
                let covered = now < *until
                    && self.profile == protocol::profiles::DIRECTORY
                    && pattern == Pattern::Query
                    && matches!(
                        self.session.receive::<MirrorRequest>(self.received, bytes),
                        Ok((
                            _,
                            _,
                            MirrorRequest::Discover { .. }
                                | MirrorRequest::Replica { .. }
                                | MirrorRequest::Bundle(_)
                        ))
                    );
                if !covered {
                    *until = now + binding.0.admission(&binding.1)?;
                }
            }
        }
        self.received = sequence;
        let caller = Caller {
            profile: self.profile.clone(),
            actor: self.actor,
            target: self.service,
            pattern,
        };
        let result = handler(&caller, body)?;
        self.session.reply(sequence, pattern, result)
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

impl Ncs {
    /// Called on an exclusively held recovery staging area. Existing
    /// permissions for missing installations cannot carry into service.
    pub fn restrict_recovered(&self, admin: &Wallet, keep: &[Id]) -> Result<()> {
        ensure!(
            admin.credential() == self.authority,
            "expected network authority"
        );
        for ((actor, service), (allowed, _)) in self.permissions.state()?.0 {
            if allowed && !keep.contains(&actor) {
                self.permit(admin, actor, service, false)?;
            }
        }
        Ok(())
    }
}
