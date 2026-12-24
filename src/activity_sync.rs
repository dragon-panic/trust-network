//! Optional activity exchange. A writer reports its own actions. A separate
//! owner signer accepts them for storage. Only a provider receipt establishes
//! delivery. The offline cache can neither sign nor contact a provider.
use crate::{
    Address, Credential, Id, Result, Signed,
    activity::{Detail, Event, Guest, Operation, Recipient, Review, Scope, Snapshot, Source},
    contribution_signer::Approval,
    contributions::{Batch, Change, PinnedRoute, Policy, Receipt, Route},
};
use anyhow::ensure;
use std::collections::BTreeMap;

mod outbox;
pub mod retained;
pub use outbox::{Block, Outbox, Status, sign};

#[cfg(test)]
mod tests;

/// One compact SDK snapshot per signed producer observation.
pub const SCHEMA: &str = "tn/activity/1";

/// A device uses a dedicated producer identity. Its public credential is
/// pinned separately from its append grant and the owner's public credential.
#[derive(Clone)]
pub struct Stream(Approval);

impl Stream {
    pub fn new(
        route: PinnedRoute,
        owner: Credential,
        producer: Credential,
        policy: &Policy,
        approval: &Signed<Change>,
    ) -> Result<Self> {
        Ok(Self(Approval::new(
            owner, route, policy, approval, producer, SCHEMA,
        )?))
    }

    /// Reject the whole value on unknown fields or malformed observations.
    /// Do not let the tolerant local review codec smuggle arbitrary bytes
    /// through the signing boundary.
    fn decode(&self, value: &[u8]) -> Result<Snapshot> {
        let snapshot = Snapshot::decode(value)?;
        ensure!(
            !snapshot.events.is_empty() && snapshot.encode()? == value,
            "invalid activity encoding"
        );
        let route = self.0.route;
        let mut events = BTreeMap::new();
        for e in &snapshot.events {
            let prior = events.insert((e.source, e.session, e.sequence), e);
            ensure!(
                prior.is_none_or(|event| event == e),
                "conflicting observation"
            );
            ensure!(
                e.network == Some(route.network) && e.subject == Some(route.collection.subject),
                "activity outside selected network or persona"
            );
            ensure!(
                e.source != Source::Agent && e.peer.is_none(),
                "agent history belongs to the agent"
            );
            ensure!(
                !matches!(
                    e.recipient,
                    Recipient::Contributions(_) | Recipient::Guest(Guest::Observe)
                ) && e.guest != Some(Guest::Observe)
                    && e.scope != Scope::Collection(route.collection.collection)
                    && !matches!(
                        e.operation,
                        Operation::DefineLog
                            | Operation::GrantStream
                            | Operation::WithdrawStream
                            | Operation::ChangePolicy
                            | Operation::SetRetention
                            | Operation::PrepareSummary
                            | Operation::RetireBatches
                            | Operation::CancelReplacement
                            | Operation::FreezeLog
                            | Operation::Append
                            | Operation::History
                            | Operation::ShareLog
                            | Operation::UnshareLog
                            | Operation::ReadBatches
                            | Operation::Appended
                            | Operation::Observe
                    ),
                "cannot contribute synchronization activity"
            );
            let linked = match e.detail {
                Detail::Action => {
                    e.sequence == e.action && e.parent.is_none() && e.attempt.is_none()
                }
                Detail::Attempted => e.attempt == Some(e.sequence) && e.parent == Some(e.action),
                _ => e.parent == Some(e.attempt.unwrap_or(e.action)),
            };
            ensure!(linked, "invalid activity link");
        }
        // A fragment can arrive before the rest of its session. Check
        // links whose targets are present without creating missing events.
        for e in &snapshot.events {
            let lookup = |id| events.get(&(e.source, e.session, id));
            if let Some(action) = lookup(e.action) {
                ensure!(
                    action.detail == Detail::Action
                        && action.guest == e.guest
                        && action.release == e.release,
                    "different reporting application"
                );
            }
            if let Some(attempt) = e.attempt.and_then(lookup) {
                ensure!(
                    attempt.detail == Detail::Attempted
                        && attempt.action == e.action
                        && attempt.operation == e.operation
                        && attempt.recipient == e.recipient
                        && attempt.scope == e.scope,
                    "different activity attempt"
                );
            }
        }
        Ok(snapshot)
    }

    /// Verify the IDS receipt, owner envelopes, producer and value. Scope
    /// each session before comparing events with those of another device.
    pub fn open(
        &self,
        key: &[u8; 32],
        batch: &Signed<Batch>,
        receipt: &Signed<Receipt>,
    ) -> Result<Snapshot> {
        receipt.verify(self.0.route.provider)?;
        ensure!(
            receipt.body.batch == batch.reference()?,
            "unrelated activity receipt"
        );
        let (_, _, values) = self.0.recover(key, batch)?;
        ensure!(values.len() == 1, "expected one activity value");
        let mut snapshot = self.decode(&values[0])?;
        for e in &mut snapshot.events {
            let session = serde_json::to_vec(&(
                SCHEMA,
                self.0.route.network,
                self.0.route.collection,
                self.0.producer.id,
                e.session,
            ))?;
            e.session = Id::for_obligation(Address::of(&session));
        }
        Ok(snapshot)
    }
}

/// Build one authorized review copy at a time from verified deliveries.
/// Use a fresh builder when the selected sources or visibility policy change.
pub struct Cache {
    pin: PinnedRoute,
    owner: Credential,
    batches: BTreeMap<(Id, u64), Address>,
    devices: BTreeMap<Id, Id>,
    review: Review,
    started: Option<u64>,
    gaps: u64,
    truncated: u64,
}

impl Cache {
    pub fn new(pin: PinnedRoute, owner: Credential) -> Result<Self> {
        let route = pin.route;
        ensure!(
            route.collection.subject == owner.id && route.assignment > 0,
            "invalid activity route"
        );
        Ok(Self {
            pin,
            owner,
            batches: BTreeMap::new(),
            devices: BTreeMap::new(),
            review: Review::default(),
            started: None,
            gaps: 0,
            truncated: 0,
        })
    }

    /// Apply the trusted host's visibility rule before retaining observations.
    /// Never expand a permitted observation to include hidden siblings.
    pub fn import(
        &mut self,
        stream: &Stream,
        key: &[u8; 32],
        batch: &Signed<Batch>,
        receipt: &Signed<Receipt>,
        visible: impl Fn(&Event) -> bool,
    ) -> Result<()> {
        ensure!(
            stream.0.network == self.pin.network
                && stream.0.route == self.pin.route
                && stream.0.credential == self.owner,
            "different activity collection or owner"
        );
        let mut snapshot = stream.open(key, batch, receipt)?;
        let position = (stream.0.stream, batch.body.sequence);
        if let Some(prior) = self.batches.get(&position) {
            ensure!(*prior == receipt.body.batch, "conflicting activity batch");
            return Ok(());
        }
        let count = snapshot.events.len();
        snapshot.events.retain(visible);
        if snapshot.events.len() < count {
            // Do not expose start times or counts from a hidden interval.
            snapshot.started = snapshot.events.iter().map(|e| e.time).min();
            snapshot.gaps = 1;
            snapshot.truncated = 0;
        }
        self.review.import(&snapshot)?;
        self.batches.insert(position, receipt.body.batch);
        if !snapshot.events.is_empty() {
            for e in &snapshot.events {
                self.devices.insert(e.session, stream.0.producer.id);
            }
            self.started = self.started.into_iter().chain(snapshot.started).min();
            self.gaps = self.gaps.saturating_add(snapshot.gaps);
            self.truncated = self.truncated.saturating_add(snapshot.truncated);
        }
        Ok(())
    }

    /// Supply the cutoff from the last completely verified page set, plus
    /// any selected devices whose observations couldn't be obtained.
    pub fn review(
        &self,
        through: Address,
        unavailable: Vec<Id>,
    ) -> crate::activity::offline::ReviewCopy {
        crate::activity::offline::ReviewCopy {
            snapshot: self.snapshot(),
            network: self.pin.network.id,
            subject: self.pin.route.collection.subject,
            through,
            unavailable,
            devices: self
                .devices
                .iter()
                .map(|(&session, &device)| (session, device))
                .collect(),
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            started: self.started,
            gaps: self.gaps,
            truncated: self.truncated,
            events: self.review.events().cloned().collect(),
        }
    }
}
