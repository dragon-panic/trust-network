//! Ordered contributions are selected at creation. Ordinary conditional
//! records cannot be submitted through this profile or vice versa.
mod feed;
pub mod retention;
pub mod transfer;
use crate::{
    Pattern,
    authorization::{CircuitLimit, Grant, Permission},
    profiles,
    resolution::Locator,
    resources::{Collection, Content, Item, Record, private, versioned},
};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
pub use feed::{Cursor, Delivery, Notices, Records};
use serde::{Deserialize, Serialize};

impl Route {
    /// Pair the wire route with the authority selected at attachment.
    pub fn pin(self, network: Credential) -> Result<PinnedRoute> {
        ensure!(self.network == network.id, "wrong contribution network");
        Ok(PinnedRoute {
            route: self,
            network,
        })
    }

    /// A new custodian attests to bytes accepted under an earlier assignment.
    pub fn retained_at(self, current: Self) -> bool {
        self == current
            || (self.collection == current.collection
                && self.network == current.network
                && self.assignment > 0
                && self.assignment < current.assignment)
    }
}

pub const MAX_MEMBERS: usize = 16;
pub const MAX_BATCH_BYTES: usize = 32768;
/// Compact JSON before the outer signature. Four batches of this many
/// bytes leave 256 KiB for signatures, metadata and framing.
pub const MAX_ENCODED_BATCH: usize = 192 * 1024;
pub const MAX_PAGE: u16 = 4;
pub const MAX_BATCHES: u64 = 1024;
pub const MAX_STREAMS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub network: Id,
    pub collection: Collection,
    pub provider: Credential,
    pub assignment: u64,
}

/// A local verification context for signing and opening a stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinnedRoute {
    pub route: Route,
    pub network: Credential,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub schema: String,
    pub capacity: u64,
    pub retry_seconds: u64,
}

impl Policy {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            versioned(&self.schema)
                && (1..=MAX_BATCHES).contains(&self.capacity)
                && (1..=86400).contains(&self.retry_seconds),
            "invalid contribution policy"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terms {
    pub stream: Id,
    pub bytes: u64,
    pub per_minute: u32,
}

impl Terms {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=32 * 1024 * 1024).contains(&self.bytes) && (1..=1024).contains(&self.per_minute),
            "invalid stream limits"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Action {
    Define(Policy),
    Retention {
        expected: u64,
        terms: retention::Retention,
    },
    Prepare {
        grant: Address,
        batch: Address,
        summary: retention::Summary,
    },
    Retire {
        range: retention::Range,
        replacement: Option<Address>,
    },
    CancelReplacement(Address),
    Grant {
        grant: Box<Signed<Grant>>,
        terms: Terms,
    },
    Withdraw(Address),
    Share {
        grant: Box<Signed<Grant>>,
        stream: Option<Id>,
    },
    Unshare(Address),
    Policy {
        expected: u64,
        policy: Policy,
    },
    Freeze {
        expected: u64,
        destination: Option<Locator>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub route: Route,
    pub id: Id,
    pub action: Action,
}

impl Statement for Change {
    const SCHEMA: &'static str = "ids-contributions/change/1";
}

impl Change {
    pub fn validate_grant(
        &self,
        owner: Credential,
        network: Credential,
    ) -> Result<(&Signed<Grant>, &Terms)> {
        let Action::Grant { grant, terms } = &self.action else {
            anyhow::bail!("expected stream approval")
        };
        ensure!(owner.id == self.route.collection.subject, "wrong owner");
        self.route.pin(network)?;
        terms.validate()?;
        profiles::find(profiles::CONTRIBUTIONS)
            .context("missing profile")?
            .verify_grant(
                grant,
                owner,
                network,
                self.route.provider.id,
                &self.route.collection.scope()?,
            )?;
        ensure!(
            grant.body.rights.permissions() == [Permission::Command("Append".into())],
            "expected only append"
        );
        Ok((grant, terms))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub route: Route,
    pub grant: Address,
    pub stream: Id,
    pub sequence: u64,
    pub records: Vec<Signed<Record>>,
}

impl Statement for Batch {
    const SCHEMA: &'static str = "ids-contributions/batch/1";
}

impl Batch {
    /// Stream IDs are never reissued within a collection. The address
    /// survives transport retries without revealing an IDS commit index.
    pub fn item(route: Route, stream: Id, sequence: u64, position: u16) -> Result<Item> {
        ensure!(
            sequence > 0 && usize::from(position) < MAX_MEMBERS,
            "invalid contribution position"
        );
        let key = Address::of(&serde_json::to_vec(&(
            "ids-contributions/item/1",
            route.network,
            route.collection,
            stream,
            sequence,
            position,
        ))?);
        Ok(route.collection.item(key))
    }

    pub fn validate(&self, owner: Credential, policy: &Policy) -> Result<u64> {
        policy.validate()?;
        self.validate_members(owner, &policy.schema)
    }

    fn validate_members(&self, owner: Credential, schema: &str) -> Result<u64> {
        ensure!(
            (1..=MAX_MEMBERS).contains(&self.records.len()),
            "invalid batch length"
        );
        let mut bytes = 0;
        for (i, record) in self.records.iter().enumerate() {
            let item = Self::item(self.route, self.stream, self.sequence, i.try_into()?)?;
            ensure!(
                record.body.revision == 1,
                "contributions cannot replace a record"
            );
            let Content::Value(value) = &record.body.content else {
                anyhow::bail!("expected inline contribution")
            };
            bytes += value.len();
            ensure!(bytes <= MAX_BATCH_BYTES, "contribution batch too large");
            Record::verify(record, owner, item, schema)?;
            if schema == private::SCHEMA {
                private::version(&record.body)?;
            }
        }
        ensure!(
            serde_json::to_vec(self)?.len() <= MAX_ENCODED_BATCH,
            "oversized batch encoding"
        );
        Ok(bytes.try_into()?)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub request: Address,
    pub index: u64,
    pub policy_revision: u64,
}
impl Statement for Decision {
    const SCHEMA: &'static str = "ids-contributions/decision/1";
}

/// Only the caller's own signed instruction is identified in this receipt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub batch: Address,
}
impl Statement for Receipt {
    const SCHEMA: &'static str = "ids-contributions/receipt/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub accepted_at: u64,
    pub index: u64,
    pub batch: Signed<Batch>,
    pub receipt: Signed<Receipt>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub omitted: bool,
    pub epoch: Option<Address>,
    pub summaries: Vec<(Address, retention::Summary)>,
    pub preview: Option<retention::Preview>,
    pub request: Address,
    pub head: u64,
    pub policy: Policy,
    pub policy_revision: u64,
    pub entries: Vec<Entry>,
}
impl Statement for Page {
    const SCHEMA: &'static str = "ids-contributions/page/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Request {
    Change(Box<Signed<Change>>),
    Append(Box<Signed<Batch>>),
    Read {
        route: Route,
        stream: Option<Id>,
        after: Option<Cursor>,
        through: Option<Cursor>,
        limit: u16,
    },
    Notices {
        route: Route,
        stream: Option<Id>,
        after: Option<Cursor>,
        limit: u16,
    },
    History {
        route: Route,
        after: u64,
        limit: u16,
    },
}
impl Request {
    pub fn route(&self) -> Route {
        match self {
            Self::Change(c) => c.body.route,
            Self::Append(b) => b.body.route,
            Self::Read { route, .. }
            | Self::Notices { route, .. }
            | Self::History { route, .. } => *route,
        }
    }
    pub fn collection(&self) -> Collection {
        self.route().collection
    }
    pub fn operation(&self) -> &'static str {
        match self {
            Self::Change(c) => match c.body.action {
                Action::Retention { .. } => "SetRetention",
                Action::Prepare { .. } => "PrepareSummary",
                Action::Retire { .. } => "RetireBatches",
                Action::CancelReplacement { .. } => "CancelReplacement",
                Action::Share { .. } => "ShareLog",
                Action::Unshare(_) => "UnshareLog",
                Action::Define(_) => "DefineLog",
                Action::Grant { .. } => "GrantStream",
                Action::Withdraw(_) => "WithdrawStream",
                Action::Policy { .. } => "ChangePolicy",
                Action::Freeze { .. } => "FreezeLog",
            },
            Self::Append(_) => "Append",
            Self::History { .. } => "History",
            Self::Read { .. } => "ReadBatches",
            Self::Notices { .. } => "Appended",
        }
    }
    pub fn permission(&self) -> Permission {
        if matches!(self, Self::Notices { .. }) {
            Permission::Subscribe(self.operation().into())
        } else if matches!(self, Self::Read { .. } | Self::History { .. }) {
            Permission::Query(self.operation().into())
        } else {
            Permission::Command(self.operation().into())
        }
    }
    pub fn pattern(&self) -> Pattern {
        self.permission().pattern()
    }
    pub fn digest(&self) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(&(
            profiles::CONTRIBUTIONS,
            self,
        ))?))
    }
}

pub fn limit(collection: Collection, names: &[&str]) -> Result<CircuitLimit> {
    let profile = profiles::find(profiles::CONTRIBUTIONS).context("missing profile")?;
    let mut capabilities = Vec::new();
    for name in names {
        let op = profile
            .operations
            .iter()
            .find(|op| op.permission.name() == *name)
            .context("unknown contribution operation")?;
        capabilities.push((op.permission.clone(), collection.scope()?));
    }
    let limit = CircuitLimit { capabilities };
    ensure!(
        limit.supported(profiles::CONTRIBUTIONS),
        "unsupported contribution limit"
    );
    Ok(limit)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Reply {
    Changed(Signed<Decision>),
    Appended(Signed<Receipt>),
    History(Box<Signed<Page>>),
    Read(Box<Signed<Records>>),
    Notices(Box<Signed<Notices>>),
}

impl Reply {
    pub fn verify(&self, request: &Request) -> Result<()> {
        let route = request.route();
        match (request, self) {
            (Request::Read { .. }, Self::Read(page)) => {
                page.verify(route.provider)?;
                page.body.verify(request)?;
            }
            (Request::Notices { .. }, Self::Notices(page)) => {
                page.verify(route.provider)?;
                page.body.verify(request)?;
            }
            (Request::Change(change), Self::Changed(decision)) => {
                decision.verify(route.provider)?;
                ensure!(
                    decision.body.request == change.reference()?
                        && decision.body.index > 0
                        && decision.body.policy_revision > 0,
                    "unrelated policy decision"
                );
            }
            (Request::Append(batch), Self::Appended(receipt)) => {
                receipt.verify(route.provider)?;
                ensure!(
                    receipt.body.batch == batch.reference()?,
                    "unrelated contribution receipt"
                );
            }
            (Request::History { after, limit, .. }, Self::History(page)) => {
                page.verify(route.provider)?;
                let p = &page.body;
                ensure!(
                    p.request == request.digest()?
                        && (1..=MAX_PAGE).contains(limit)
                        && p.entries.len() <= usize::from(*limit)
                        && p.head >= *after
                        && p.policy_revision > 0,
                    "invalid contribution page"
                );
                p.policy.validate()?;
                let mut previous = *after;
                for entry in &p.entries {
                    ensure!(
                        entry.index > previous
                            && entry.index <= p.head
                            && entry.batch.body.route.retained_at(route),
                        "invalid contribution order or placement"
                    );
                    previous = entry.index;
                    entry.receipt.verify(entry.batch.body.route.provider)?;
                    ensure!(
                        entry.receipt.body.batch == entry.batch.reference()?,
                        "unrelated contribution"
                    );
                    let signer = entry.batch.issuer;
                    ensure!(signer.id == route.collection.subject, "wrong log owner");
                    entry.batch.verify(signer)?;
                    entry.batch.body.validate(signer, &p.policy)?;
                }
            }
            _ => anyhow::bail!("unexpected contribution reply"),
        }
        Ok(())
    }
}
