//! Resolve public endpoints and verify challenge-bound decisions.
pub mod directory;
pub mod federation;
pub mod invitation;
pub mod local_operator;
pub mod public;
pub mod recovery;
mod resources;
pub mod routing;
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use protocol::{
    Connect, Descriptor,
    resolution::{ChangeProof, KeyChange, Lookup, Resolution, ServiceMethod, ServiceRegistration},
};
pub use resources::{ResourceClient, resource_channel};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
pub use transport::endpoint::{ConnectionMethod, RoutedChannel, Stream};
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
        let mut matches = self.networks.values().filter(|a| a.issuer.id == id);
        let first = matches
            .next()
            .context("network not accepted at this endpoint")?;
        ensure!(
            matches.all(|a| a.issuer == first.issuer && a.endpoint == first.endpoint),
            "conflicting network pins"
        );
        Ok(first)
    }
}

pub fn connect(path: &Path) -> Result<Stream> {
    ConnectionMethod::from_path(path)?.connect()
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Record {
    pub credential: Credential,
    pub endpoint: PathBuf,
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
    const SCHEMA: &'static str = "kerux/directory-decision/1";
}

impl Authority {
    /// The caller obtains this expected credential independently of the endpoint.
    pub fn bootstrap(issuer: Credential, method: &ConnectionMethod) -> Result<Self> {
        Ok(Self {
            issuer,
            endpoint: method.local_path()?,
        })
    }
    pub fn connection_method(&self) -> Result<ConnectionMethod> {
        ConnectionMethod::from_path(&self.endpoint)
    }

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
        Self::bootstrap(expected, &authority.connection_method()?)
    }

    /// Resolve the service and open a circuit only if its credential matches the pin.
    pub fn channel(
        &self,
        actor: &impl crypto::Signer,
        service: Credential,
        profile: &str,
    ) -> Result<RoutedChannel> {
        let record = self.locate(service.id, profile)?;
        ensure!(
            record.credential == service,
            "service differs from attachment"
        );
        let stream = connect(&record.endpoint)?;
        transport::Channel::connect(
            stream.try_clone()?,
            stream,
            self.issuer.id,
            actor,
            service,
            profile,
        )
    }

    pub fn ask(&self, decision: Decision) -> Result<Reply> {
        let request = Question {
            nonce: Id::new()?,
            decision,
        };
        let bytes = serde_json::to_vec(&request)?;
        let mut stream = connect(&self.endpoint)?;
        transport::send(&mut stream, &bytes)?;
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
        let Reply::Resolution(answer) = self.ask(Decision::Resolve(request.clone()))? else {
            anyhow::bail!("expected a signed directory resolution")
        };
        request.verify(&answer, self.issuer)?;
        Ok(*answer)
    }

    /// Keep private collection identifiers inside a circuit to the pinned IRS.
    pub fn private_lookup(
        &self,
        actor: &impl crypto::Signer,
        request: &Lookup,
    ) -> Result<Signed<Resolution>> {
        let stream = connect(&self.endpoint)?;
        let mut channel = transport::Channel::connect(
            stream.try_clone()?,
            stream,
            self.issuer.id,
            actor,
            self.issuer,
            protocol::profiles::IRS,
        )?;
        let answer = channel.call(protocol::Pattern::Query, request)?;
        request.verify(&answer, self.issuer)?;
        Ok(answer)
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
            Authority::bootstrap(
                locator.ids,
                &ConnectionMethod::decode(&locator.access_point)?,
            )?,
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
        let method = route
            .body
            .methods
            .iter()
            .find(|m| m.method == transport::pipe::METHOD)
            .context("unsupported connection method")?;
        let endpoint = ConnectionMethod {
            method: method.method.clone(),
            endpoint: method.endpoint.clone(),
        }
        .local_path()?;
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
        ensure!(self.issuer.id == opening.body.network, "wrong network");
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
        let stream = connect(&self.endpoint)?;
        let mut channel = transport::Channel::connect(
            stream.try_clone()?,
            stream,
            self.issuer.id,
            actor,
            self.issuer,
            protocol::profiles::IRS,
        )?;
        let page = channel.call(protocol::Pattern::Query, &request)?;
        request.verify(&page, self.issuer, actor.credential())?;
        Ok(page)
    }
}
pub use resources::data;
