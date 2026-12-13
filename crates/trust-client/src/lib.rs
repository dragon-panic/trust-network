//! Resolve public endpoints and verify challenge-bound decisions.
pub mod federation;
pub mod invitation;
pub mod local_operator;
pub mod recovery;
mod resources;
pub mod routing;
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use protocol::{
    Connect, Descriptor,
    resolution::{ChangeProof, KeyChange, Lookup, Resolution},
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
    Resolve(Lookup),
    Admit(Box<Signed<Connect>>),
    Change(Box<ChangeProof>),
    Route(Id),
    Descriptor {
        subject: Id,
        profile: String,
    },
    Advertise {
        network: Id,
        submission: Box<protocol::resources::Submission>,
    },
}

#[derive(Serialize, Deserialize)]
pub enum Reply {
    Resolution(Box<Signed<Resolution>>),
    Changed(Credential),
    Admitted,
    Route(Option<Box<Signed<protocol::resources::Record>>>),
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
    ) -> Result<RoutedChannel> {
        let record = self.locate(service.id)?;
        ensure!(
            record.credential == service,
            "service differs from attachment"
        );
        let stream = connect(&record.endpoint)?;
        transport::Channel::connect(stream.try_clone()?, stream, self.issuer.id, actor, service)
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
    pub fn service(&self, id: Id, profile: &str) -> Result<(Signed<Descriptor>, Record)> {
        ensure!(
            protocol::resources::versioned(profile) && profile != Descriptor::ROUTE,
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
        let route = self.locate(id)?;
        ensure!(
            route.credential == credential,
            "service key changed while verifying route"
        );
        Ok((descriptor, route))
    }

    /// Discover a public service endpoint separately from credential recognition.
    pub fn locate(&self, id: Id) -> Result<Record> {
        let (credential, provider, _) = self.public_provider(id)?;
        let Reply::Route(route) = provider.ask(Decision::Route(id))? else {
            anyhow::bail!("expected a signed route")
        };
        let route = Descriptor::open(
            route.as_deref().context("missing service route")?,
            credential,
            Descriptor::ROUTE,
        )?;
        ensure!(
            route.body.profile == Descriptor::ROUTE,
            "invalid service route"
        );
        let endpoint = ConnectionMethod::decode(&route.body.description)?.local_path()?;
        Ok(Record {
            credential,
            endpoint,
        })
    }

    pub fn admit(&self, opening: &Signed<Connect>) -> Result<()> {
        ensure!(self.issuer.id == opening.body.network, "wrong network");
        ensure!(
            matches!(
                self.ask(Decision::Admit(Box::new(opening.clone())))?,
                Reply::Admitted
            ),
            "expected circuit admission"
        );
        Ok(())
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
        )?;
        let page = channel.call(protocol::Pattern::Query, &request)?;
        request.verify(&page, self.issuer, actor.credential())?;
        Ok(page)
    }
}
