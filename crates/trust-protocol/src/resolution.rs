//! Fresh, single-subject answers signed by the selected network.
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use serde::{Deserialize, Serialize};

mod history;
pub use history::{KeyHistory, KeyHistoryRequest, MAX_KEY_CHANGES};

/// Local enrollment begins active. Only the enrolling authority signs transitions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Participation {
    Active,
    Suspended,
    Expelled,
}

/// The issuer, subject and next revision identify one local operator instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectStatus {
    pub subject: Id,
    pub revision: u64,
    pub status: Participation,
}
impl Statement for SubjectStatus {
    const SCHEMA: &'static str = "irs/subject-status/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Locator {
    pub ids: Credential,
    pub access_point: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assignment {
    pub collection: Id,
    pub locator: Locator,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LookupPermission {
    pub operation: Id,
    pub collection: crate::resources::Collection,
    pub reader: Id,
    pub allowed: bool,
    pub revision: u64,
}
impl Statement for LookupPermission {
    const SCHEMA: &'static str = "irs/lookup-permission/2";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lookup {
    pub nonce: Id,
    pub subject: Id,
    pub collection: Option<Id>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceMethod {
    pub method: String,
    pub endpoint: String,
}

/// A subject orders all its profile changes with one counter. An empty
/// method list withdraws this profile without changing any other route.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceRegistration {
    pub network: Id,
    pub subject: Id,
    pub credential_revision: u64,
    pub profile: String,
    pub methods: Vec<ServiceMethod>,
    pub revision: u64,
}
impl Statement for ServiceRegistration {
    const SCHEMA: &'static str = "irs/service-registration/1";
}

pub const MAX_SERVICES: usize = 32;
impl ServiceRegistration {
    pub fn verify(
        signed: &Signed<Self>,
        network: Id,
        credential: Credential,
        credential_revision: u64,
    ) -> Result<()> {
        let body = &signed.body;
        ensure!(
            body.network == network
                && body.subject == credential.id
                && body.credential_revision == credential_revision
                && credential_revision > 0
                && body.revision > 0
                && crate::resources::versioned(&body.profile),
            "wrong service registration"
        );
        ensure!(
            body.methods.len() <= 8 && serde_json::to_vec(signed)?.len() <= 8192,
            "service registration too large"
        );
        for (index, m) in body.methods.iter().enumerate() {
            ensure!(
                crate::resources::versioned(&m.method)
                    && (1..=1024).contains(&m.endpoint.len())
                    && !m.endpoint.chars().any(char::is_control)
                    && !body.methods[..index].contains(m),
                "invalid service method"
            );
        }
        signed.verify(credential)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resolution {
    pub request: Address,
    pub credential: Credential,
    pub credential_revision: u64,
    pub assignment: Option<Assignment>,
    pub service_revision: u64,
    pub services: Vec<Signed<ServiceRegistration>>,
}

impl Statement for Resolution {
    const SCHEMA: &'static str = "irs/resolution/1";
}

impl Lookup {
    pub fn new(subject: Id, collection: Option<Id>) -> Result<Self> {
        Ok(Self {
            nonce: Id::new()?,
            subject,
            collection,
        })
    }

    pub fn reference(&self) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(self)?))
    }

    pub fn verify(&self, reply: &Signed<Resolution>, network: Credential) -> Result<()> {
        reply.verify(network)?;
        let answer = &reply.body;
        ensure!(
            answer.request == self.reference()?
                && answer.credential.id == self.subject
                && answer.credential_revision > 0,
            "wrong credential answer"
        );
        ensure!(
            answer.assignment.as_ref().map(|a| a.collection) == self.collection
                && answer.assignment.as_ref().is_none_or(
                    |a| a.revision > 0 && (1..=1024).contains(&a.locator.access_point.len())
                ),
            "wrong collection answer"
        );
        ensure!(answer.services.len() <= MAX_SERVICES, "too many services");
        if self.collection.is_some() {
            ensure!(
                answer.services.is_empty() && answer.service_revision == 0,
                "unexpected service registrations"
            );
        }
        let mut profiles = std::collections::BTreeSet::new();
        let mut revisions = std::collections::BTreeSet::new();
        for service in &answer.services {
            ServiceRegistration::verify(
                service,
                network.id,
                answer.credential,
                answer.credential_revision,
            )?;
            ensure!(
                !service.body.methods.is_empty()
                    && service.body.revision <= answer.service_revision
                    && profiles.insert(&service.body.profile)
                    && revisions.insert(service.body.revision),
                "invalid service set"
            );
        }
        Ok(())
    }
}

/// Proof of control at enrollment. The network independently selects whom to admit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registration {
    pub network: Id,
    pub recovery: Credential,
}

impl Statement for Registration {
    const SCHEMA: &'static str = "irs/registration/1";
}

/// The proposed key must countersign even when the old wallet is lost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyChange {
    pub network: Id,
    pub previous: Credential,
    pub next: Credential,
    pub expected_revision: u64,
}

impl Statement for KeyChange {
    const SCHEMA: &'static str = "irs/key-change/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeProof {
    pub approval: Signed<KeyChange>,
    pub possession: Signed<KeyChange>,
}

impl ChangeProof {
    pub fn verify(
        &self,
        network: Id,
        current: Credential,
        revision: u64,
        recovery: Credential,
    ) -> Result<Credential> {
        let proposed = &self.possession.body;
        ensure!(
            self.approval.body == *proposed
                && proposed.network == network
                && proposed.previous == current
                && proposed.next.id == current.id
                && proposed.next != current
                && proposed.expected_revision == revision,
            "stale or unrelated key change"
        );
        self.possession.verify(proposed.next)?;
        if self.approval.issuer == current {
            self.approval.verify(current)?;
        } else {
            self.approval.verify(recovery)?;
        }
        Ok(proposed.next)
    }
}

/// Directory queries available only inside the authenticated network circuit.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum PrivateQuery {
    Disclose(crate::public::Disclosure),
    KeyHistory(KeyHistoryRequest),
    One(Lookup),
    List(ListAssignments),
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum PrivateAnswer {
    Disclosed(Signed<crate::public::Recognition>),
    KeyHistory(Box<Signed<KeyHistory>>),
    One(Signed<Resolution>),
    List(Signed<Assignments>),
}

pub const ASSIGNMENT_PAGE: usize = 16;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListAssignments {
    pub nonce: Id,
    pub subject: Id,
    pub after: Option<Id>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Placement {
    Assigned(Assignment),
    Unresolved(Id),
}
impl Placement {
    pub fn id(&self) -> Id {
        match self {
            Self::Assigned(a) => a.collection,
            Self::Unresolved(id) => *id,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Assignments {
    pub request: Address,
    pub owner: Credential,
    pub entries: Vec<Placement>,
    pub next: Option<Id>,
}
impl Statement for Assignments {
    const SCHEMA: &'static str = "irs/assignments/1";
}
impl ListAssignments {
    pub fn reference(&self) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(self)?))
    }
    pub fn verify(
        &self,
        page: &Signed<Assignments>,
        network: Credential,
        caller: Credential,
    ) -> Result<()> {
        page.verify(network)?;
        let body = &page.body;
        ensure!(
            body.request == self.reference()?
                && body.owner == caller
                && caller.id == self.subject
                && body.entries.len() <= ASSIGNMENT_PAGE,
            "wrong assignment page"
        );
        let mut previous = self.after;
        for entry in &body.entries {
            ensure!(
                previous.is_none_or(|before| before < entry.id()),
                "unordered assignment"
            );
            if let Placement::Assigned(a) = entry {
                ensure!(
                    a.revision > 0 && (1..=1024).contains(&a.locator.access_point.len()),
                    "invalid assignment"
                );
            }
            previous = Some(entry.id());
        }
        ensure!(
            body.next.is_none() || (body.entries.len() == ASSIGNMENT_PAGE && body.next == previous),
            "invalid assignment continuation"
        );
        Ok(())
    }
}
