//! Signed authorization intent. The relying service selects the authority,
//! derives the requested operation and resource, and orders uses against withdrawals.
mod limits;
pub use limits::{CircuitLimit, LimitRequest};

use crate::{Pattern, resources::versioned};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Permission {
    Command(String),
    Query(String),
    /// Names a public event in the profile, never a provider journal.
    Subscribe(String),
}

impl Permission {
    pub fn pattern(&self) -> Pattern {
        match self {
            Self::Command(_) => Pattern::Command,
            Self::Query(_) => Pattern::Query,
            Self::Subscribe(_) => Pattern::Subscribe,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Command(n) | Self::Query(n) | Self::Subscribe(n) => n,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Resource {
    Service,
    Id(String),
    Reference(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scope {
    Service,
    Id(String, Id),
    Reference(String, Address),
}

impl Scope {
    fn resource(&self) -> Resource {
        match self {
            Self::Service => Resource::Service,
            Self::Id(kind, _) => Resource::Id(kind.clone()),
            Self::Reference(kind, _) => Resource::Reference(kind.clone()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum KeyRule {
    Service,
    Guid,
    Address,
    #[serde(rename = "sha256/raw-bytes/1")]
    Sha256Raw {
        input_schema: String,
    },
    #[serde(rename = "ids/item/1")]
    Item,
    #[serde(rename = "ids/collection/1")]
    Collection,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceDefinition {
    pub resource: Resource,
    pub key: KeyRule,
}

impl ResourceDefinition {
    pub fn raw_scope(&self, bytes: &[u8]) -> Result<Scope> {
        let (Resource::Reference(kind), KeyRule::Sha256Raw { input_schema }) =
            (&self.resource, &self.key)
        else {
            anyhow::bail!("expected a raw byte resource")
        };
        ensure!(versioned(input_schema), "invalid raw byte schema");
        Ok(Scope::Reference(kind.clone(), Address::of(bytes)))
    }

    fn valid(&self) -> bool {
        match (&self.resource, &self.key) {
            (Resource::Service, KeyRule::Service) | (Resource::Id(_), KeyRule::Guid) => true,
            (Resource::Reference(kind), rule) => match kind.as_str() {
                "IdsItem" => rule == &KeyRule::Item,
                "IdsCollection" => rule == &KeyRule::Collection,
                _ => match rule {
                    KeyRule::Address => true,
                    KeyRule::Sha256Raw { input_schema } => versioned(input_schema),
                    _ => false,
                },
            },
            _ => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operation {
    pub permission: Permission,
    pub resource: Resource,
    pub event_schema: Option<String>,
    pub requires: Vec<String>,
    pub optional: Vec<String>,
    pub produces: Vec<String>,
}

/// A versioned vocabulary. A service can publish its own signed profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceProfile {
    pub name: String,
    pub subjects: Vec<SubjectForm>,
    pub resources: Vec<ResourceDefinition>,
    pub operations: Vec<Operation>,
}

impl Statement for ServiceProfile {
    const SCHEMA: &'static str = "authorization/profile/2";
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Role {
    pub profile: String,
    pub name: String,
    pub version: u64,
    pub permissions: Vec<Permission>,
}

impl Statement for Role {
    const SCHEMA: &'static str = "authorization/role/1";
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rights {
    Direct(Vec<Permission>),
    /// Embedding the exact signed definition pins its contents across role edits.
    Role(Signed<Role>),
}

impl Rights {
    pub fn permissions(&self) -> &[Permission] {
        match self {
            Self::Direct(list) => list,
            Self::Role(role) => &role.body.permissions,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum SubjectForm {
    Identity,
    DirectMembers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Membership {
    Direct,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Subject {
    Identity(Id),
    MembersOf(Id, Membership),
}

impl From<Id> for Subject {
    fn from(id: Id) -> Self {
        Self::Identity(id)
    }
}

impl Subject {
    pub fn identity(self) -> Result<Id> {
        match self {
            Self::Identity(id) => Ok(id),
            Self::MembersOf(..) => anyhow::bail!("individual grant required"),
        }
    }

    fn form(self) -> SubjectForm {
        match self {
            Self::Identity(_) => SubjectForm::Identity,
            Self::MembersOf(_, Membership::Direct) => SubjectForm::DirectMembers,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grant {
    pub issuance: Id,
    pub network: Credential,
    pub subject: Subject,
    pub service: Id,
    pub profile: String,
    pub scope: Scope,
    pub rights: Rights,
    /// Inclusive Unix seconds, evaluated on the recipient's clock.
    pub through: u64,
}

impl Statement for Grant {
    const SCHEMA: &'static str = "authorization/grant/2";
}

impl Grant {
    /// Match a live grant already verified for this service, profile and scope.
    pub fn covers(&self, subject: Id, permission: &Permission, at: u64) -> bool {
        self.subject == Subject::Identity(subject) && self.permits(permission, at)
    }

    /// Filter by operation before checking the caller's membership.
    pub fn permits(&self, permission: &Permission, at: u64) -> bool {
        at <= self.through && self.rights.permissions().contains(permission)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Revoke {
    pub grant: Address,
}

impl Statement for Revoke {
    const SCHEMA: &'static str = "authorization/revoke/1";
}

/// A relying service attests that it has retired this exact grant. The
/// envelope issuer identifies the service. Never trust a caller-supplied pin.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevocationReceipt {
    pub profile: String,
    pub grant: Address,
}
impl Statement for RevocationReceipt {
    const SCHEMA: &'static str = "authorization/revoked/1";
}
impl RevocationReceipt {
    pub fn sign(service: &crypto::Wallet, profile: &str, grant: Address) -> Result<Signed<Self>> {
        ensure!(versioned(profile), "invalid receipt profile");
        service.sign(Self {
            profile: profile.into(),
            grant,
        })
    }

    pub fn verify(
        receipt: &Signed<Self>,
        service: Credential,
        profile: &str,
        grant: Address,
    ) -> Result<()> {
        receipt.verify(service)?;
        ensure!(
            receipt.body.profile == profile && receipt.body.grant == grant,
            "unrelated revocation receipt"
        );
        Ok(())
    }
}

impl ServiceProfile {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            versioned(&self.name) && !self.operations.is_empty(),
            "expected a versioned profile with operations"
        );
        ensure!(
            self.subjects
                .iter()
                .enumerate()
                .all(|(i, form)| !self.subjects[..i].contains(form)),
            "duplicate subject form"
        );
        for (index, definition) in self.resources.iter().enumerate() {
            ensure!(
                definition.valid()
                    && !self.resources[..index]
                        .iter()
                        .any(|r| r.resource == definition.resource)
                    && self
                        .operations
                        .iter()
                        .any(|op| op.resource == definition.resource),
                "invalid, duplicate or unused resource definition"
            );
        }
        for (index, op) in self.operations.iter().enumerate() {
            ensure!(
                !op.permission.name().trim().is_empty()
                    && !self.operations[..index]
                        .iter()
                        .any(|other| other.permission == op.permission),
                "empty or duplicate permission"
            );
            if let Resource::Id(kind) | Resource::Reference(kind) = &op.resource {
                ensure!(!kind.trim().is_empty(), "missing resource kind");
            }
            ensure!(
                self.resources.iter().any(|r| r.resource == op.resource),
                "undefined resource"
            );
            for schemas in [&op.requires, &op.optional, &op.produces] {
                ensure!(
                    schemas
                        .iter()
                        .enumerate()
                        .all(|(i, s)| versioned(s) && !schemas[..i].contains(s)),
                    "invalid or duplicate schema"
                );
            }
            ensure!(
                op.optional.iter().all(|s| !op.requires.contains(s)),
                "required input declared optional"
            );
            match op.permission {
                Permission::Subscribe(_) => ensure!(
                    op.event_schema.as_ref().is_some_and(
                        |schema| op.produces.as_slice() == std::slice::from_ref(schema)
                    ),
                    "subscription needs a public event schema"
                ),
                _ => ensure!(op.event_schema.is_none(), "unexpected event schema"),
            }
        }
        Ok(())
    }

    /// Check a proposed grant against an independently selected profile, authority
    /// and target. The issuer defines any embedded role in this schema version.
    /// Acceptance, time, revocation and all resource accounting belong to the service.
    pub fn verify_grant(
        &self,
        grant: &Signed<Grant>,
        authority: Credential,
        network: Credential,
        service: Id,
        scope: &Scope,
    ) -> Result<()> {
        self.validate()?;
        grant.verify(authority)?;
        let g = &grant.body;
        ensure!(
            g.network == network
                && self.subjects.contains(&g.subject.form())
                && g.service == service
                && g.profile == self.name
                && &g.scope == scope,
            "wrong grant target"
        );
        if let Rights::Role(role) = &g.rights {
            role.verify(authority)?;
            ensure!(
                role.body.profile == self.name
                    && !role.body.name.trim().is_empty()
                    && role.body.version > 0,
                "invalid role definition"
            );
        }
        let rights = g.rights.permissions();
        let resource = scope.resource();
        ensure!(!rights.is_empty(), "empty grant");
        for (index, permission) in rights.iter().enumerate() {
            ensure!(
                !rights[..index].contains(permission)
                    && self
                        .operations
                        .iter()
                        .any(|op| &op.permission == permission && op.resource == resource),
                "unknown, duplicate or out-of-scope permission"
            );
        }
        Ok(())
    }
}
