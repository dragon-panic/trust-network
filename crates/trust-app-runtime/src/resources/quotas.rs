//! Trial accounting at trusted storage and delivery boundaries. Physical
//! availability and authorizations come from their respective owners.
use super::{Budget, Lease, Owner, Pool, Refusal};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Scratch,
    Cache,
    Pin,
    Draft,
    Confirmed,
    Pending,
}

type Block = [u8; 32];

#[derive(Default)]
pub struct Storage {
    blocks: BTreeMap<Block, (u64, BTreeSet<(Owner, Kind)>)>,
}

impl Storage {
    /// Build from verified metadata under the installation's writer lock.
    /// The key identifies one physical copy, even if several scopes pin it.
    pub fn count(
        &mut self,
        block: Block,
        bytes: u64,
        owner: Owner,
        kind: Kind,
    ) -> Result<(), Refusal> {
        let (size, refs) = self
            .blocks
            .entry(block)
            .or_insert_with(|| (bytes, BTreeSet::new()));
        if *size != bytes {
            return Err(Refusal::Invalid);
        }
        refs.insert((owner, kind));
        Ok(())
    }

    /// This counts logical ownership. It supplies no read handle.
    pub fn logical(&self, owner: &Owner, kind: Kind) -> u64 {
        let key = (owner.clone(), kind);
        self.blocks
            .values()
            .filter(|(_, refs)| refs.contains(&key))
            .fold(0, |sum, (bytes, _)| sum.saturating_add(*bytes))
    }

    pub fn disposable(&self) -> impl Iterator<Item = Block> + '_ {
        self.blocks.iter().filter_map(|(block, (_, refs))| {
            refs.iter()
                .all(|(_, kind)| matches!(kind, Kind::Cache | Kind::Scratch))
                .then_some(*block)
        })
    }

    /// Count candidates as occupied until the host observes a new inventory.
    pub fn require(&self, limit: u64, additional: u64) -> Result<(), Refusal> {
        let mut available = Budget {
            storage: limit,
            ..Budget::default()
        };
        for (bytes, _) in self.blocks.values() {
            Budget {
                storage: *bytes,
                ..Budget::default()
            }
            .fits(available)?;
            available.storage -= *bytes;
        }
        Budget {
            storage: additional,
            ..Budget::default()
        }
        .fits(available)
    }
}

#[derive(Clone, Copy)]
pub struct TransferLimits {
    pub bytes_per_interval: u64,
    pub burst: u64,
    pub total: u64,
}

/// Store with the participant's scoped agreement under the same writer
/// lock. Restore before reopening service, including after a lost reply.
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct TransferUsage {
    interval: u64,
    tokens: u64,
    pub consumed: u64,
}

/// Independent host checks for a delivery job. Free foreground transfers
/// need only delivery permission. No setting here bypasses provider checks.
#[derive(Default, Copy, Clone)]
pub struct Approvals {
    pub delivery: bool,
    pub background: bool,
    pub spending: bool,
}

pub struct Delivery {
    pub bytes: u64,
    pub background: bool,
    pub paid: bool,
}

impl TransferUsage {
    /// Before dispatch, reserve the pool charge and persist this debit under
    /// one lock. A failed commit stops dispatch. Reconcile an uncertain
    /// provider result under the original operation identity.
    pub fn reserve(
        &mut self,
        pool: &mut Pool,
        lease: Lease,
        limits: TransferLimits,
        task: Delivery,
        approvals: Approvals,
        commit: impl FnOnce(&Self) -> Result<(), Refusal>,
    ) -> Result<(), Refusal> {
        if !approvals.delivery
            || (task.background && !approvals.background)
            || (task.paid && !approvals.spending)
        {
            return Err(Refusal::Permission);
        }
        let interval = pool.interval;
        if interval < self.interval || task.bytes == 0 {
            return Err(Refusal::Invalid);
        }
        let peak = limits.bytes_per_interval.saturating_add(limits.burst);
        let available = if self.consumed == 0 {
            peak
        } else {
            self.tokens
                .saturating_add(
                    (interval - self.interval).saturating_mul(limits.bytes_per_interval),
                )
                .min(peak)
        };
        let remaining = limits.total.saturating_sub(self.consumed);
        if task.bytes > remaining {
            return Err(Refusal::Capacity(Budget {
                network: task.bytes - remaining,
                ..Budget::default()
            }));
        }
        if task.bytes > available {
            return Err(Refusal::Rate);
        }
        let next = Self {
            interval,
            tokens: available - task.bytes,
            consumed: self.consumed + task.bytes,
        };
        let r = &mut pool.live(lease)?.report;
        let amount = Budget {
            network: task.bytes,
            jobs: u64::from(task.background),
            ..Budget::default()
        };
        amount.fits(r.grant.less(r.used))?;
        commit(&next)?;
        r.used = r.used.zip(amount, u64::saturating_add);
        *self = next;
        Ok(())
    }
}
