//! Direct membership at the group's assigned IDS. Every change carries the
//! group's signature. The submitting administrator uses their own circuit.
use crate::{
    authorization::{CircuitLimit, Permission, Scope},
    profiles,
    resources::Collection,
};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use serde::{Deserialize, Serialize};

pub const MAX_GROUPS: usize = 16;
pub const MAX_MEMBERS: usize = 1024;
pub const MAX_PAGE: usize = 32;

pub fn collection(group: Id) -> Collection {
    Collection::named(group, Change::SCHEMA)
}

pub fn scope(group: Id) -> Scope {
    Scope::Id("Group".into(), group)
}

pub fn delegable(permission: &Permission) -> bool {
    *permission != Permission::Command("SetAccess".into())
        && profiles::find(profiles::GROUP).is_some_and(|profile| {
            profile
                .operations
                .iter()
                .any(|op| op.permission == *permission)
        })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Action {
    Admit(Id),
    Remove(Id),
    /// Local channel readers only, when the channel explicitly opts in.
    Nest {
        group: Id,
        enabled: bool,
    },
    /// A local seat with a distinct lifetime. None closes this slot permanently.
    Visit {
        member: Id,
        slot: Id,
        serial: u64,
        through: Option<u64>,
    },
    SetAccess {
        actor: Id,
        rights: Vec<Permission>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub network: Credential,
    pub provider: Credential,
    pub group: Id,
    pub actor: Id,
    pub revision: u64,
    pub action: Action,
}

impl Change {
    pub fn permission(&self) -> Permission {
        Permission::Command(
            match self.action {
                Action::Admit(_)
                | Action::Visit {
                    through: Some(_), ..
                } => "Admit",
                Action::Remove(_) | Action::Visit { through: None, .. } => "Remove",
                Action::SetAccess { .. } | Action::Nest { .. } => "SetAccess",
            }
            .into(),
        )
    }
}

impl Statement for Change {
    const SCHEMA: &'static str = "tn/group/1";
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Request {
    Apply(Box<Signed<Change>>),
    Check { group: Id, member: Id },
    CheckGroups { groups: Vec<Id>, member: Id },
    Roster { group: Id },
    Changes { group: Id, after: u64 },
}

impl Request {
    pub fn groups(&self) -> Result<Vec<Id>> {
        Ok(match self {
            Self::Apply(change) => vec![change.body.group],
            Self::Check { group, .. } | Self::Roster { group } | Self::Changes { group, .. } => {
                vec![*group]
            }
            Self::CheckGroups { groups, .. } => {
                ensure!(
                    (1..=MAX_GROUPS).contains(&groups.len())
                        && groups
                            .iter()
                            .enumerate()
                            .all(|(i, g)| !groups[..i].contains(g)),
                    "expected distinct candidate groups within limit"
                );
                groups.clone()
            }
        })
    }

    pub fn permission(&self) -> Permission {
        match self {
            Self::Apply(change) => change.body.permission(),
            Self::Check { .. } => Permission::Query("CheckMember".into()),
            Self::CheckGroups { .. } => Permission::Query("CheckGroups".into()),
            Self::Roster { .. } => Permission::Query("ListRoster".into()),
            Self::Changes { .. } => Permission::Subscribe("GroupChanged".into()),
        }
    }

    pub fn limit(&self) -> Result<CircuitLimit> {
        let permission = self.permission();
        Ok(CircuitLimit {
            capabilities: self
                .groups()?
                .into_iter()
                .map(|g| (permission.clone(), scope(g)))
                .collect(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Reply {
    Applied(Address),
    Eligible(Vec<bool>),
    Roster { revision: u64, members: Vec<Id> },
    Changes(Vec<Signed<Change>>),
}
