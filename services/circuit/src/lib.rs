//! The selected NCS checks its directory and both roles before creating a circuit.
//! Sessions have fresh keys. Only lasting connect permissions enter its stream.
use anyhow::{Result, ensure};
use crypto::{Credential, Id, Signed, Wallet};
use directory::Directory;
use protocol::authorization::{CircuitLimit, LimitRequest, Permission, Scope};
pub use protocol::{Connect, ConnectPermission, Opening, PROFILE, Pattern, Session, Welcome};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::BTreeMap, path::Path};
use store::{Aggregate, Stream};

#[derive(Serialize, Deserialize)]
pub enum CircuitEvent {
    PermissionDecided(Signed<ConnectPermission>),
}
#[derive(Default)]
struct Permissions {
    current: BTreeMap<(Id, Id), (bool, u64)>,
    decisions: BTreeMap<Id, Signed<ConnectPermission>>,
}
impl Permissions {
    fn current(&self, actor: Id, service: Id) -> (bool, u64) {
        self.current
            .get(&(actor, service))
            .copied()
            .unwrap_or_default()
    }
}
impl Aggregate for Permissions {
    type Event = CircuitEvent;
    fn apply(&mut self, event: &CircuitEvent) {
        let CircuitEvent::PermissionDecided(receipt) = event;
        let d = &receipt.body;
        self.current
            .insert((d.actor, d.service), (d.allowed, d.revision));
        self.decisions.insert(d.operation, receipt.clone());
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
    /// One initial admission per pair. Reopening a provisioned network or
    /// resubmitting enrollment must never undo a subsequent withdrawal.
    pub fn bootstrap(&self, admin: &Wallet, actor: Id, service: Id) -> Result<()> {
        let operation = Id::for_obligation(crypto::Address::of(
            format!("ncs/bootstrap/1/{actor}/{service}").as_bytes(),
        ));
        self.permit(admin, operation, actor, service, true)?;
        Ok(())
    }

    pub fn permit(
        &self,
        admin: &Wallet,
        operation: Id,
        actor: Id,
        service: Id,
        allowed: bool,
    ) -> Result<Signed<ConnectPermission>> {
        ensure!(
            admin.credential() == self.authority,
            "NCS authority required"
        );
        self.permissions.decide(|state, _| {
            if let Some(receipt) = state.decisions.get(&operation) {
                let d = &receipt.body;
                ensure!(
                    (d.actor, d.service, d.allowed) == (actor, service, allowed),
                    "circuit permission conflict"
                );
                return Ok((None, receipt.clone()));
            }
            let (prior, revision) = state.current(actor, service);
            let receipt = admin.sign(ConnectPermission {
                operation,
                actor,
                service,
                allowed,
                revision: revision + u64::from(prior != allowed),
            })?;
            Ok((
                Some(CircuitEvent::PermissionDecided(receipt.clone())),
                receipt,
            ))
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
        let opening = Opening::begin(directory.authority, actor, service.credential(), profile)?;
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
            request.body.supported() && request.body.network == directory.authority,
            "unsupported circuit profile or network"
        );
        ensure!(
            request.body.service == service.credential()
                && request.body.service == directory.admission_credential(service.id())?,
            "unrecognized service endpoint"
        );
        let actor = directory.admission_credential(request.issuer.id)?;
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
            request.body.supported() && request.body.service == service.credential(),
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
                authority: if request.body.profile == protocol::RESTRICTED_PROFILE {
                    Authority::Pending
                } else {
                    Authority::Ordinary
                },
            },
            welcome,
        ))
    }
}

/// Available only inside an authenticated service dispatch.
pub struct Caller {
    network: Credential,
    limit: Option<CircuitLimit>,
    profile: String,
    actor: Credential,
    target: Credential,
    pattern: Pattern,
}
impl Caller {
    /// The authority that admitted this circuit, including its pinned key.
    pub fn network(&self) -> Credential {
        self.network
    }

    pub fn profile(&self) -> &str {
        &self.profile
    }
    pub fn for_service(&self, target: Credential, pattern: Pattern) -> Result<Credential> {
        self.check_target(target, pattern)?;
        ensure!(self.limit.is_none(), "outside circuit limit");
        Ok(self.actor)
    }

    /// The IDS must retain both the caller and the limit while checking
    /// current authority, including optional snapshot bodies.
    pub fn for_ids(
        &self,
        target: Credential,
        pattern: Pattern,
    ) -> Result<(Credential, Option<&CircuitLimit>)> {
        ensure!(self.profile == protocol::profiles::IDS, "wrong IDS profile");
        self.check_target(target, pattern)?;
        Ok((self.actor, self.limit.as_ref()))
    }

    /// A contribution always requires a confirmed ceiling, including for the owner.
    pub fn for_contributions(
        &self,
        target: Credential,
        pattern: Pattern,
    ) -> Result<(Credential, &CircuitLimit)> {
        ensure!(
            self.profile == protocol::profiles::CONTRIBUTIONS,
            "wrong contribution profile"
        );
        self.check_target(target, pattern)?;
        let Some(limit) = &self.limit else {
            anyhow::bail!("missing contribution limit")
        };
        Ok((self.actor, limit))
    }

    fn check_target(&self, target: Credential, pattern: Pattern) -> Result<()> {
        ensure!(
            self.target == target && self.pattern == pattern,
            "wrong circuit destination or interaction pattern"
        );
        Ok(())
    }

    /// Check one operation derived by the service from its decoded request.
    /// Compound replies must check each permission they use separately.
    pub fn for_capability(
        &self,
        target: Credential,
        profile: &str,
        permission: &Permission,
        scope: &Scope,
    ) -> Result<Credential> {
        self.check_target(target, permission.pattern())?;
        ensure!(self.profile == profile, "wrong service profile");
        if let Some(limit) = &self.limit {
            ensure!(
                limit
                    .capabilities
                    .iter()
                    .any(|(p, s)| p == permission && s == scope),
                "outside circuit limit"
            );
        }
        Ok(self.actor)
    }
}

enum Authority {
    Ordinary,
    Pending,
    Restricted(CircuitLimit),
}

pub struct Circuit {
    authority: Authority,
    profile: String,
    gate: Gate,
    actor: Credential,
    service: Credential,
    session: Session,
    received: u64,
}
impl Circuit {
    pub fn awaiting_limit(&self) -> bool {
        matches!(self.authority, Authority::Pending)
    }

    /// Only a signed restricted opening admits this exchange. A failed
    /// negotiation cannot become an ordinary service session.
    pub fn bind_limit(&mut self, frame: &[u8]) -> Result<Vec<u8>> {
        let result = self.negotiate(frame);
        if result.is_err() || self.awaiting_limit() {
            self.close();
        }
        result
    }

    fn negotiate(&mut self, frame: &[u8]) -> Result<Vec<u8>> {
        ensure!(
            self.awaiting_limit() && self.received == 0,
            "unexpected limit"
        );
        ensure!(
            frame.len() <= LimitRequest::MAX_FRAME,
            "oversized circuit limit"
        );
        let (sequence, pattern, request) = self.receive::<LimitRequest>(frame)?;
        ensure!(pattern == Pattern::Command, "expected a limit command");
        let outcome = match request.validate(&self.profile) {
            Ok(limit) => {
                self.authority = Authority::Restricted(limit);
                Ok(request)
            }
            Err(_) => Err("unsupported circuit limit"),
        };
        self.session.reply(sequence, pattern, outcome)
    }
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
    fn receive<I: DeserializeOwned>(&mut self, bytes: &[u8]) -> Result<(u64, Pattern, I)> {
        let (sequence, pattern, body) = self.session.receive(self.received, bytes)?;
        match &mut self.gate {
            Gate::Local(ncs, directory) => {
                ncs.check(self.actor.id, self.service.id)?;
                ensure!(
                    directory.admission_credential(self.actor.id)? == self.actor
                        && directory.admission_credential(self.service.id)? == self.service,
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
        Ok((sequence, pattern, body))
    }

    pub fn dispatch<I: DeserializeOwned, O: Serialize>(
        &mut self,
        bytes: &[u8],
        handler: impl FnOnce(&Caller, I) -> Result<O>,
    ) -> Result<Vec<u8>> {
        let limit = match &self.authority {
            Authority::Pending => {
                self.close();
                anyhow::bail!("unconfirmed circuit limit")
            }
            Authority::Ordinary => None,
            Authority::Restricted(limit) => Some(limit.clone()),
        };
        let (sequence, pattern, body) = self.receive(bytes)?;
        let caller = Caller {
            network: match &self.gate {
                Gate::Local(_, directory) => directory.authority,
                Gate::Network(binding, _) => binding.0.issuer,
            },
            limit,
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
        for ((actor, service), (allowed, _)) in self.permissions.state()?.current {
            if allowed && !keep.contains(&actor) {
                self.permit(admin, Id::new()?, actor, service, false)?;
            }
        }
        Ok(())
    }
}
