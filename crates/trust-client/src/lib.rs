//! Resolve public endpoints and verify challenge-bound decisions.
pub mod activity;
pub mod direct;
pub mod directory;
pub mod federation;
pub mod invitation;
pub mod launch;
pub mod local_operator;
pub mod public;
pub mod recovery;
mod resources;
pub mod routing;
use activity::{
    Attempt, Category, Claim, Direction, Evidence, Operation, Outcome, Recipient, Scope, Trace,
};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use protocol::{
    Connect, Descriptor,
    resolution::{ChangeProof, KeyChange, Lookup, Resolution, ServiceMethod, ServiceRegistration},
};
pub use resources::{ResourceClient, resource_channel};
use routes::{LocalRoute, Policy, Routes};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path, sync::Arc};
pub use transport::endpoint::{ConnectionMethod, RoutedChannel, Stream};
pub use transport::routes::{self, Delivery};

impl Attempt {
    fn call<R: std::io::Read, W: std::io::Write, I: Serialize, O: serde::de::DeserializeOwned>(
        &self,
        channel: &mut transport::Channel<R, W>,
        pattern: protocol::Pattern,
        request: &I,
        outgoing: Category,
    ) -> Result<O> {
        self.circuit_actor(channel.actor());
        channel.call_with_frames(
            pattern,
            request,
            |bytes| self.sent_frame(bytes, outgoing),
            |bytes| self.received_frame(bytes),
        )
    }
}

// Keep failure classification local. No transport or application error text
// enters the participant's activity history.
fn checked<T>(attempt: &Attempt, work: impl FnOnce() -> Result<T>) -> Result<T> {
    let result = work();
    match &result {
        Ok(_) => attempt.finish(Outcome::Acknowledged),
        Err(error) => failed(attempt, error),
    }
    result
}

fn failed(attempt: &Attempt, error: &anyhow::Error) {
    attempt.finish(if error.is::<transport::Refusal>() {
        Outcome::Refused
    } else if attempt.was_sent() || error.is::<std::io::Error>() {
        Outcome::Unknown
    } else {
        Outcome::LocalFailure
    });
}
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
pub const PROFILE: &str = "tn/operators/1";

#[derive(Clone, Deserialize, Serialize)]
pub struct Authority {
    pub issuer: Credential,
    #[serde(with = "transport::endpoint::stored")]
    pub endpoint: ConnectionMethod,
    #[serde(skip)]
    via: Option<Arc<Routes>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    local_routes: Vec<LocalRoute>,
    #[serde(skip)]
    assigned_provider: bool,
    #[serde(skip)]
    delivery: Delivery,
    #[serde(skip)]
    trace: Trace,
}

#[derive(Deserialize)]
pub struct Access {
    pub networks: BTreeMap<String, Authority>,
}
impl Access {
    pub fn authority(&self, pin: Credential) -> Result<&Authority> {
        let mut matches = self.networks.values().filter(|a| a.issuer.id == pin.id);
        let first = matches
            .next()
            .context("network not accepted at this endpoint")?;
        ensure!(
            matches.all(|a| a.same_pin(first)),
            "conflicting network pins"
        );
        ensure!(first.issuer == pin, "wrong network authority");
        Ok(first)
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Record {
    pub credential: Credential,
    #[serde(with = "transport::endpoint::stored")]
    pub endpoint: ConnectionMethod,
}

#[derive(Serialize, Deserialize)]
pub struct Question {
    pub nonce: Id,
    pub decision: Decision,
}
#[derive(Serialize, Deserialize)]
pub enum Decision {
    Observe(Lookup),
    Resolve(Lookup),
    Admit(Box<Signed<Connect>>),
    Change(Box<ChangeProof>),
    RegisterService(Box<Signed<ServiceRegistration>>),
    WithdrawService(Box<Signed<ServiceRegistration>>),
    Descriptor { subject: Id, profile: String },
}

#[derive(Serialize, Deserialize)]
pub enum Reply {
    PublicBusy(Signed<protocol::public::Busy>),
    Observed(Box<Signed<protocol::public::Recognition>>),
    Resolution(Box<Signed<Resolution>>),
    Changed(Credential),
    Admitted,
    DirectoryReadLease(u64),
    Registered(Address),
    Descriptor(Option<Box<protocol::resources::Stored>>),
}

#[derive(Serialize, Deserialize)]
pub struct Answer {
    pub question: Address,
    pub reply: Reply,
}
impl Statement for Answer {
    const SCHEMA: &'static str = "irs/directory-decision/1";
}

impl Authority {
    /// Observe this caller's operations without changing the stored authority.
    pub fn observed(&self, trace: &Trace) -> Self {
        Self {
            trace: trace.clone(),
            ..self.clone()
        }
    }

    /// Carry the caller's activity context into a service adapter.
    pub fn trace(&self) -> &Trace {
        &self.trace
    }

    pub fn local(issuer: Credential, path: &Path) -> Result<Self> {
        Self::bootstrap(issuer, &ConnectionMethod::from_path(path)?)
    }

    /// The caller obtains this expected credential independently of the endpoint.
    pub fn bootstrap(issuer: Credential, method: &ConnectionMethod) -> Result<Self> {
        let endpoint =
            Policy::Local(&[]).select(issuer, protocol::profiles::IRS, [method.clone()])?;
        Ok(Self::pinned(issuer, endpoint))
    }

    fn pinned(issuer: Credential, endpoint: ConnectionMethod) -> Self {
        Self {
            issuer,
            endpoint,
            via: None,
            local_routes: vec![],
            assigned_provider: false,
            delivery: Delivery::default(),
            trace: Trace::default(),
        }
    }

    pub fn same_pin(&self, other: &Self) -> bool {
        self.issuer == other.issuer
            && self.endpoint == other.endpoint
            && self.local_routes == other.local_routes
    }

    /// Apply tighter requirements to this handle and its service and collection calls.
    pub fn with_delivery(&self, requested: Delivery) -> Self {
        Self {
            delivery: self.delivery.narrow(requested),
            ..self.clone()
        }
    }

    pub fn delivery(&self) -> Delivery {
        self.delivery
    }

    fn policy(&self) -> Result<Policy<'_>> {
        match &self.via {
            Some(routes) => Ok(Policy::Routed(routes)),
            None if self.endpoint.method == transport::pipe::METHOD || self.assigned_provider => {
                Ok(Policy::Local(&self.local_routes))
            }
            None => anyhow::bail!("missing local route policy"),
        }
    }

    fn open(&self) -> Result<Stream> {
        let profile = if self.assigned_provider {
            protocol::profiles::IDS
        } else {
            protocol::profiles::IRS
        };
        self.policy()?
            .open(self.issuer, profile, &self.endpoint, self.delivery)
    }

    fn assigned(&self, locator: &protocol::resolution::Locator) -> Result<Self> {
        let endpoint = self.policy()?.select(
            locator.ids,
            protocol::profiles::IDS,
            [ConnectionMethod::decode(&locator.access_point)?],
        )?;
        Ok(Self {
            issuer: locator.ids,
            endpoint,
            delivery: self.delivery,
            trace: self.trace.clone(),
            via: self.via.clone(),
            assigned_provider: true,
            local_routes: self.local_routes.clone(),
        })
    }

    pub fn connection_method(&self) -> Result<ConnectionMethod> {
        self.endpoint.validate()?;
        Ok(self.endpoint.clone())
    }

    /// Read and cross-check the network pin in an independent operator attachment.
    pub fn from_attachment(bytes: &[u8]) -> Result<Self> {
        let pins = Attachment::from_json(bytes)?;
        ensure!(pins.profile == PROFILE, "expected an operator attachment");
        let access: Access = serde_json::from_slice(bytes)?;
        let expected = pins.role("network")?;
        let authority = access.authority(expected)?;
        authority.endpoint.local_path()?;
        Ok(authority.clone())
    }

    /// Resolve the service and open a circuit only if its credential matches the pin.
    pub fn channel(
        &self,
        actor: &impl crypto::Signer,
        service: Credential,
        profile: &str,
    ) -> Result<RoutedChannel> {
        self.service_channel(actor, service, profile, None)
    }

    /// Require the resolved service to accept this exact ceiling. The
    /// initial service lookup uses the pinned network independently.
    pub fn limited_channel(
        &self,
        actor: &impl crypto::Signer,
        service: Credential,
        profile: &str,
        limit: &protocol::authorization::CircuitLimit,
    ) -> Result<RoutedChannel> {
        ensure!(limit.supported(profile), "unsupported circuit limit");
        self.service_channel(actor, service, profile, Some(limit))
    }

    fn service_channel(
        &self,
        actor: &impl crypto::Signer,
        service: Credential,
        profile: &str,
        limit: Option<&protocol::authorization::CircuitLimit>,
    ) -> Result<RoutedChannel> {
        ensure!(
            !matches!(
                profile,
                protocol::profiles::CONTRIBUTIONS
                    | protocol::profiles::GROUP
                    | protocol::profiles::CHANNEL
            ),
            "open this profile through the assigned collection"
        );
        let record = self.locate(service.id, profile)?;
        ensure!(
            record.credential == service,
            "service differs from attachment"
        );
        let connect = || {
            self.policy()?
                .open(service, profile, &record.endpoint, self.delivery)
        };
        self.introduce(
            actor,
            service,
            profile,
            limit.map(|v| (v, Scope::Session)),
            connect,
        )
    }

    fn introduce(
        &self,
        actor: &impl crypto::Signer,
        service: Credential,
        profile: &str,
        limit: Option<(&protocol::authorization::CircuitLimit, Scope)>,
        connect: impl FnOnce() -> Result<Stream>,
    ) -> Result<RoutedChannel> {
        let recipient = match profile {
            protocol::profiles::IRS => Recipient::Irs(service.id),
            protocol::profiles::IDS => Recipient::Ids(service.id),
            protocol::profiles::GROUP => Recipient::Group(service.id),
            protocol::profiles::CHANNEL => Recipient::Channel(service.id),
            protocol::profiles::CONTRIBUTIONS => Recipient::Contributions(service.id),
            protocol::profiles::DIRECTORY => Recipient::Directory(service.id),
            protocol::profiles::ARCHIVE => Recipient::Archive(service.id),
            protocol::profiles::COLLECTION => Recipient::Collection(service.id),
            _ => {
                ensure!(limit.is_none(), "unsupported circuit limit");
                return connect()?.channel(self.issuer, actor, service, profile);
            }
        };
        let (operation, scope) = match limit {
            Some((_, scope)) => (Operation::OpenLimited, scope),
            None => (Operation::Open, Scope::Session),
        };
        let attempt = self.trace.attempt(operation, recipient, scope);
        checked(&attempt, || {
            let (input, output) = connect()?.split();
            let opening = if limit.is_some() {
                protocol::Opening::restricted(self.issuer, actor, service, profile)?
            } else {
                protocol::Opening::begin(self.issuer, actor, service, profile)?
            };
            let actor = opening.request.issuer.id;
            let mut channel = transport::Channel::open_with_dispatch(
                input,
                output,
                opening,
                limit.map(|l| l.0),
                || {
                    attempt.circuit_actor(actor);
                    attempt.sent(Direction::Out, Category::Introduction);
                },
                || {
                    attempt.access(Direction::Out, Category::Identifier);
                    if let Some((limit, _)) = limit {
                        attempt.limit(limit, activity::Authority::Requested);
                    }
                },
            )?;
            attempt.verified();
            attempt.trust(Claim::Credential, Evidence::CircuitReply);
            if let Some((limit, _)) = limit {
                attempt.trust(Claim::Limit, Evidence::CircuitReply);
                attempt.limit(limit, activity::Authority::Admitted);
            }
            if self.trace.enabled() {
                let trace = self.trace.clone();
                channel.on_close(move || {
                    trace
                        .attempt(Operation::Close, recipient, scope)
                        .finish(Outcome::Stopped);
                });
            }
            Ok(channel)
        })
    }

    pub fn ask(&self, decision: Decision) -> Result<Reply> {
        self.ask_with_dispatch(decision, || {})
    }

    fn ask_with_dispatch(&self, decision: Decision, sent: impl FnOnce()) -> Result<Reply> {
        let request = Question {
            nonce: Id::new()?,
            decision,
        };
        let bytes = serde_json::to_vec(&request)?;
        let mut stream = self.open()?;
        transport::send(&mut stream, &bytes)?;
        sent();
        let msg = transport::packet(&mut stream)?.context("directory unavailable")?;
        let reply: std::result::Result<Signed<Answer>, String> = serde_json::from_slice(&msg)?;
        let signed = reply.map_err(transport::Refusal::new)?;
        signed.verify(self.issuer)?;
        ensure!(
            signed.body.question == Address::of(&bytes),
            "unrelated directory answer"
        );
        Ok(signed.body.reply)
    }

    /// Submit a routine rotation. Keep both keys until the outcome is known.
    pub fn rotate(
        &self,
        old: &impl crypto::Signer,
        next: &impl crypto::Signer,
    ) -> Result<Credential> {
        let current = self.resolve(old.id())?;
        ensure!(
            old.id() == next.id() && current.credential == old.credential(),
            "invalid previous credential"
        );
        self.rotate_at(old, next, current.credential_revision)
    }

    /// Submit only at the recorded revision, including when retrying after a restart.
    pub fn rotate_at(
        &self,
        old: &impl crypto::Signer,
        next: &impl crypto::Signer,
        expected_revision: u64,
    ) -> Result<Credential> {
        ensure!(
            old.id() == next.id() && old.credential() != next.credential() && expected_revision > 0,
            "invalid key change"
        );
        let change = KeyChange {
            network: self.issuer.id,
            previous: old.credential(),
            next: next.credential(),
            expected_revision,
        };
        let proof = ChangeProof {
            approval: old.sign(change.clone())?,
            possession: next.sign(change)?,
        };
        let Reply::Changed(credential) = self.ask(Decision::Change(Box::new(proof)))? else {
            anyhow::bail!("expected credential change")
        };
        ensure!(
            credential == next.credential(),
            "wrong replacement credential"
        );
        Ok(credential)
    }

    pub fn lookup(&self, request: &Lookup) -> Result<Signed<Resolution>> {
        self.resolve_with(request, |attempt| {
            let Reply::Resolution(answer) = self
                .ask_with_dispatch(Decision::Resolve(request.clone()), || {
                    attempt.sent(Direction::Out, Category::Identifier)
                })?
            else {
                anyhow::bail!("expected a signed directory resolution")
            };
            Ok(*answer)
        })
    }

    fn resolve_with(
        &self,
        request: &Lookup,
        exchange: impl FnOnce(&Attempt) -> Result<Signed<Resolution>>,
    ) -> Result<Signed<Resolution>> {
        let (operation, scope) = match request.collection {
            Some(collection) => (Operation::ResolveCollection, Scope::Collection(collection)),
            None => (Operation::Resolve, Scope::Persona),
        };
        let attempt = self
            .trace
            .attempt(operation, Recipient::Irs(self.issuer.id), scope);
        checked(&attempt, || {
            let answer = exchange(&attempt)?;
            request.verify(&answer, self.issuer)?;
            attempt.verified();
            attempt.resolved(&answer.body);
            attempt.access(Direction::In, Category::Metadata);
            attempt.trust(Claim::Credential, Evidence::SignedResolution);
            if answer.body.assignment.is_some() {
                attempt.trust(Claim::Assignment, Evidence::SignedResolution);
            }
            Ok(answer)
        })
    }

    /// Keep private collection identifiers inside a circuit to the pinned IRS.
    pub fn private_lookup(
        &self,
        actor: &impl crypto::Signer,
        request: &Lookup,
    ) -> Result<Signed<Resolution>> {
        let mut channel =
            self.introduce(actor, self.issuer, protocol::profiles::IRS, None, || {
                self.open()
            })?;
        self.resolve_with(request, |attempt| {
            attempt.call(
                &mut channel,
                protocol::Pattern::Query,
                request,
                Category::Identifier,
            )
        })
    }

    pub fn resolve(&self, id: Id) -> Result<Resolution> {
        Ok(self.lookup(&Lookup::new(id, None)?)?.body)
    }

    pub fn public_provider(&self, id: Id) -> Result<(Credential, Authority, u64)> {
        let resolution = self.lookup(&Lookup::new(id, Some(id))?)?.body;
        let assignment = resolution.assignment.context("missing public assignment")?;
        let locator = assignment.locator;
        Ok((
            resolution.credential,
            self.assigned(&locator)?,
            assignment.revision,
        ))
    }

    /// Read an exact published profile. Check the original receipt and the
    /// currently recognized service key before trusting either statement.
    pub fn detailed_service(&self, id: Id, profile: &str) -> Result<(Signed<Descriptor>, Record)> {
        ensure!(
            protocol::resources::versioned(profile),
            "expected a versioned service profile"
        );
        let (credential, provider, _) = self.public_provider(id)?;
        let Reply::Descriptor(Some(stored)) = provider.ask(Decision::Descriptor {
            subject: id,
            profile: profile.to_owned(),
        })?
        else {
            anyhow::bail!("service profile unavailable")
        };
        stored.verify(
            self.issuer,
            provider.issuer,
            Descriptor::item(id, profile),
            Descriptor::SCHEMA,
        )?;
        let descriptor = Descriptor::open(&stored.record, credential, profile)?;
        let route = self.locate(id, profile)?;
        ensure!(
            route.credential == credential,
            "service key changed while verifying route"
        );
        Ok((descriptor, route))
    }

    /// Resolve the exact offering through the pinned IRS. Only a signed
    /// method using an installed adapter can supply the endpoint.
    pub fn locate(&self, id: Id, profile: &str) -> Result<Record> {
        ensure!(
            protocol::resources::versioned(profile),
            "invalid service profile"
        );
        let answer = self.resolve(id)?;
        let route = answer
            .services
            .iter()
            .find(|s| s.body.profile == profile)
            .context("service profile unavailable")?;
        let endpoint = self.policy()?.select(
            answer.credential,
            profile,
            route.body.methods.iter().map(|m| ConnectionMethod {
                method: m.method.clone(),
                endpoint: m.endpoint.clone(),
            }),
        )?;
        Ok(Record {
            credential: answer.credential,
            endpoint,
        })
    }

    /// Submit an exact signed change. Save the statement to retry a lost reply.
    pub fn register_service(&self, record: &Signed<ServiceRegistration>) -> Result<Address> {
        ServiceRegistration::verify(
            record,
            self.issuer.id,
            record.issuer,
            record.body.credential_revision,
        )?;
        let request = if record.body.methods.is_empty() {
            Decision::WithdrawService(Box::new(record.clone()))
        } else {
            Decision::RegisterService(Box::new(record.clone()))
        };
        let Reply::Registered(digest) = self.ask(request)? else {
            anyhow::bail!("expected service decision")
        };
        ensure!(
            digest == record.reference()?,
            "unrelated registration decision"
        );
        Ok(digest)
    }

    /// Prepare a conditional update. An empty list withdraws the named profile.
    pub fn service_change(
        &self,
        owner: &impl crypto::Signer,
        profile: &str,
        methods: Vec<ConnectionMethod>,
    ) -> Result<Signed<ServiceRegistration>> {
        let current = self.resolve(owner.id())?;
        ensure!(
            current.credential == owner.credential(),
            "unrecognized service key"
        );
        owner.sign(ServiceRegistration {
            network: self.issuer.id,
            subject: owner.id(),
            credential_revision: current.credential_revision,
            profile: profile.into(),
            methods: methods
                .into_iter()
                .map(|m| ServiceMethod {
                    method: m.method,
                    endpoint: m.endpoint,
                })
                .collect(),
            revision: current
                .service_revision
                .checked_add(1)
                .context("service revision exhausted")?,
        })
    }

    pub fn admit(&self, opening: &Signed<Connect>) -> Result<()> {
        self.admission(opening).map(|_| ())
    }

    /// The network can explicitly authorize a short interval of public
    /// mirror queries. All other messages require a new admission decision.
    pub fn admission(&self, opening: &Signed<Connect>) -> Result<std::time::Duration> {
        ensure!(self.issuer == opening.body.network, "wrong network");
        match self.ask(Decision::Admit(Box::new(opening.clone())))? {
            Reply::Admitted => Ok(std::time::Duration::ZERO),
            Reply::DirectoryReadLease(seconds)
                if opening.body.service_profile == protocol::profiles::DIRECTORY
                    && seconds <= 60 =>
            {
                Ok(std::time::Duration::from_secs(seconds))
            }
            _ => anyhow::bail!("expected circuit admission"),
        }
    }
}

impl Authority {
    /// Obtain the authenticated subject's own recognition history. The
    /// answer can be shared, including the recovery approval if one was used.
    pub fn key_history(
        &self,
        actor: &impl crypto::Signer,
    ) -> Result<Signed<protocol::resolution::KeyHistory>> {
        let request = protocol::resolution::KeyHistoryRequest {
            challenge: Id::new()?,
            subject: actor.id(),
        };
        let mut channel =
            self.introduce(actor, self.issuer, protocol::profiles::IRS, None, || {
                self.open()
            })?;
        let attempt = self.trace.attempt(
            Operation::KeyHistory,
            Recipient::Irs(self.issuer.id),
            Scope::Persona,
        );
        checked(&attempt, || {
            let answer = attempt.call(
                &mut channel,
                protocol::Pattern::Query,
                &request,
                Category::Identifier,
            )?;
            request.verify(&answer, self.issuer, actor.credential())?;
            attempt.verified();
            attempt.access(Direction::In, Category::Metadata);
            attempt.trust(Claim::Credential, Evidence::SignedResolution);
            Ok(answer)
        })
    }

    /// Discover only the authenticated owner's collections. Pages are independent.
    pub fn assignments(
        &self,
        actor: &impl crypto::Signer,
        after: Option<Id>,
    ) -> Result<Signed<protocol::resolution::Assignments>> {
        let request = protocol::resolution::ListAssignments {
            nonce: Id::new()?,
            subject: actor.id(),
            after,
        };
        let recipient = Recipient::Irs(self.issuer.id);
        let mut channel =
            self.introduce(actor, self.issuer, protocol::profiles::IRS, None, || {
                self.open()
            })?;
        let attempt = self
            .trace
            .attempt(Operation::ListAssignments, recipient, Scope::Persona);
        checked(&attempt, || {
            let page = attempt.call(
                &mut channel,
                protocol::Pattern::Query,
                &request,
                Category::Identifier,
            )?;
            request.verify(&page, self.issuer, actor.credential())?;
            attempt.verified();
            attempt.access(Direction::In, Category::Metadata);
            Ok(page)
        })
    }
}
pub use resources::data;

/// Install an operator-supplied route table for one network. An attachment
/// alone grants no authority over local files or link contacts.
pub fn routed(
    issuer: Credential,
    method: &ConnectionMethod,
    routes: Arc<Routes>,
) -> Result<Authority> {
    ensure!(issuer == routes.network, "wrong network route table");
    let endpoint =
        Policy::Routed(&routes).select(issuer, protocol::profiles::IRS, [method.clone()])?;
    Ok(Authority {
        issuer,
        endpoint,
        via: Some(routes),
        assigned_provider: false,
        local_routes: vec![],
        delivery: Delivery::default(),
        trace: Trace::default(),
    })
}

/// Only a trusted local installation can install path mappings. They never
/// come from the invitation, a service registration or a signed locator.
pub fn install_local(authority: &mut Authority, mapping: LocalRoute) -> Result<()> {
    authority.endpoint.local_path()?;
    mapping.contact.local_path()?;
    ensure!(
        protocol::resources::versioned(&mapping.target.profile),
        "invalid local service profile"
    );
    ensure!(
        local_contact(authority, mapping.target.service, &mapping.target.profile)?.is_none(),
        "duplicate local route"
    );
    authority.local_routes.push(mapping);
    Ok(())
}

pub fn local_contact<'a>(
    authority: &'a Authority,
    service: Credential,
    profile: &str,
) -> Result<Option<&'a LocalRoute>> {
    authority.endpoint.local_path()?;
    LocalRoute::find(&authority.local_routes, service, profile)
}

pub fn installed_provider(
    authority: &Authority,
    service: Credential,
    path: &Path,
) -> Result<Authority> {
    if let Some(local) = local_contact(authority, service, protocol::profiles::IDS)? {
        ensure!(
            local.contact.local_path()? == path,
            "wrong local provider path"
        );
        return authority.assigned(&protocol::resolution::Locator {
            ids: service,
            access_point: ConnectionMethod::routed(local.target.destination).locator()?,
        });
    }
    Authority::local(service, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use activity::{Capture, Detail, Source};
    use crypto::Wallet;

    #[test]
    fn a_trace_stays_local_and_requires_verified_directory_evidence() -> Result<()> {
        let issuer = Wallet::new()?;
        let provider = Wallet::new()?;
        let actor = provider.credential();
        let network = Authority::local(issuer.credential(), Path::new("/unused/endpoint"))?;
        let capture = Capture::new(Source::Cli, 32);
        let trace = capture.action(None, Operation::Get, Some(issuer.id()), Some(actor.id));
        let observed = network.observed(&trace);
        let wire = serde_json::to_vec(&observed)?;
        assert_eq!(wire, serde_json::to_vec(&network)?);
        assert!(!serde_json::from_slice::<Authority>(&wire)?.trace.enabled());

        let request = Lookup::new(actor.id, None)?;
        let answer = issuer.sign(Resolution {
            request: request.reference()?,
            credential: actor,
            credential_revision: 1,
            assignment: None,
            service_revision: 7,
            services: vec![provider.sign(protocol::resolution::ServiceRegistration {
                network: issuer.id(),
                subject: actor.id,
                credential_revision: 1,
                profile: "example/1".into(),
                methods: vec![protocol::resolution::ServiceMethod {
                    method: "local-fifo/1".into(),
                    endpoint: "/private/endpoint".into(),
                }],
                revision: 7,
            })?],
        })?;
        let exchange = |attempt: &Attempt| {
            attempt.sent(Direction::Out, Category::Identifier);
            Ok(answer.clone())
        };
        let fresh = Lookup::new(actor.id, None)?;
        assert!(observed.resolve_with(&fresh, exchange).is_err());
        assert!(capture.inspect().1.values().all(|i| i.resolution.is_none()));
        let snapshot = capture.snapshot();
        assert!(
            !snapshot
                .events
                .iter()
                .any(|e| matches!(e.detail, Detail::Trust { .. }))
        );
        assert_eq!(
            snapshot.events.last().unwrap().detail,
            Detail::Outcome(Outcome::Unknown)
        );

        assert_eq!(observed.resolve_with(&request, exchange)?, answer);
        let (snapshot, info) = capture.inspect();
        assert_eq!(
            info.values()
                .filter_map(|i| i.resolution.as_ref())
                .collect::<Vec<_>>(),
            [&activity::ResolutionInfo {
                subject: actor.id,
                credential_revision: 1,
                offerings: vec![("example/1".into(), 7)],
            }]
        );
        assert!(!format!("{info:?}").contains("/private/endpoint"));
        assert!(!serde_json::to_string(&snapshot)?.contains("example/1"));
        assert!(snapshot.events.iter().any(|e| e.detail
            == Detail::Trust {
                claim: Claim::Credential,
                evidence: Evidence::SignedResolution
            }));
        assert_eq!(
            snapshot.events.last().unwrap().detail,
            Detail::Outcome(Outcome::Acknowledged)
        );
        Ok(())
    }
}
