//! Signed authorization intent. The relying service selects the authority,
//! derives the requested operation and resource, and orders uses against withdrawals.
use crate::Pattern;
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
pub struct Operation {
    pub permission: Permission,
    pub resource: Resource,
    pub event_schema: Option<String>,
}

/// A versioned vocabulary. A service can publish its own signed profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceProfile {
    pub name: String,
    pub operations: Vec<Operation>,
}

impl Statement for ServiceProfile {
    const SCHEMA: &'static str = "authorization/profile/1";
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
pub struct Grant {
    pub issuance: Id,
    pub subject: Id,
    pub service: Id,
    pub profile: String,
    pub scope: Scope,
    pub rights: Rights,
    /// Inclusive Unix seconds, evaluated on the recipient's clock.
    pub through: u64,
}

impl Statement for Grant {
    const SCHEMA: &'static str = "authorization/grant/1";
}

impl Grant {
    /// Match a live grant already verified for this service, profile and scope.
    pub fn covers(&self, subject: Id, permission: &Permission, at: u64) -> bool {
        self.subject == subject
            && at <= self.through
            && self.rights.permissions().contains(permission)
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

impl ServiceProfile {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.name
                .rsplit_once('/')
                .is_some_and(|(name, version)| !name.trim().is_empty()
                    && version.parse::<u64>().is_ok_and(|v| v > 0))
                && !self.operations.is_empty(),
            "expected a versioned profile with operations"
        );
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
            match op.permission {
                Permission::Subscribe(_) => ensure!(
                    op.event_schema
                        .as_ref()
                        .is_some_and(|s| !s.trim().is_empty()),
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
        service: Id,
        scope: &Scope,
    ) -> Result<()> {
        self.validate()?;
        grant.verify(authority)?;
        let g = &grant.body;
        ensure!(
            g.service == service && g.profile == self.name && &g.scope == scope,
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
