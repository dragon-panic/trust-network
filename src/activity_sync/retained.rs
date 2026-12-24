//! Owner-only activity retention. A history read verifies a fresh set of IDS
//! pages. Sealing a summary and replacing an offline copy are separate steps.
use super::*;
use crate::{
    Signer,
    contribution_signer::{ContributionSigner, Observation},
    contributions::{
        Entry, MAX_PAGE, Page, Reply, Request,
        retention::{Range, Retention, Summary},
    },
};
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

mod copies;
pub use copies::{Holding, Inventory, Location};
mod daily;
use daily::{Builder, Value};
pub use daily::{Coverage, Day, Row, Totals};

#[cfg(test)]
mod tests;

/// The schema of the private value and the method declared to the IDS.
pub const SCHEMA: &str = "tn/activity/daily/1";

/// Original verification context for a retained stream, including a stream
/// accepted by an earlier IDS. This gives no right to append on its behalf.
pub struct Key<'a> {
    approval: Approval,
    key: &'a [u8; 32],
}

impl<'a> Key<'a> {
    pub fn activity(stream: &Stream, key: &'a [u8; 32]) -> Self {
        Self {
            approval: stream.0.clone(),
            key,
        }
    }

    pub fn summary(
        route: PinnedRoute,
        owner: Credential,
        producer: Credential,
        policy: &Policy,
        approval: &Signed<Change>,
        key: &'a [u8; 32],
    ) -> Result<Self> {
        Ok(Self {
            approval: Approval::new(owner, route, policy, approval, producer, SCHEMA)?,
            key,
        })
    }
}

/// One frozen input to review or compaction. Never merge pages across a
/// provider switch, retirement or concurrent change of the confirmed head.
pub struct History {
    route: Route,
    network: Credential,
    owner: Credential,
    page: Page,
}

impl History {
    pub fn read(
        pin: PinnedRoute,
        owner: Credential,
        mut call: impl FnMut(Request) -> Result<Reply>,
    ) -> Result<Self> {
        let route = pin.route;
        ensure!(
            route.collection.subject == owner.id && route.assignment > 0,
            "wrong activity owner"
        );
        let mut fetch = |after| -> Result<Page> {
            let request = Request::History {
                route,
                after,
                limit: MAX_PAGE,
            };
            let reply = call(request.clone())?;
            reply.verify(&request)?;
            let Reply::History(page) = reply else {
                anyhow::bail!("expected owner history")
            };
            Ok(page.body)
        };
        let mut page = fetch(0)?;
        let mut count = page.entries.len();
        while count == usize::from(MAX_PAGE) {
            ensure!(
                page.entries.len() as u64 <= page.policy.capacity,
                "activity page overflow"
            );
            let after = page.entries.last().context("empty activity page")?.index;
            if after == page.head {
                break;
            }
            let next = fetch(after)?;
            ensure!(
                (next.head, next.epoch, next.policy_revision, next.omitted)
                    == (page.head, page.epoch, page.policy_revision, page.omitted)
                    && next.policy == page.policy
                    && next.summaries == page.summaries,
                "activity changed during refresh"
            );
            count = next.entries.len();
            page.entries.extend(next.entries);
        }
        ensure!(
            page.entries.len() as u64 <= page.policy.capacity
                && page.epoch.is_some() == (page.omitted || !page.summaries.is_empty()),
            "invalid retained coverage"
        );
        if let Some(preview) = &page.preview {
            preview.terms.validate(&page.policy)?;
            let mut bytes = 0;
            for record in page.entries.iter().flat_map(|e| &e.batch.body.records) {
                let crate::resources::Content::Value(value) = &record.body.content else {
                    anyhow::bail!("missing activity value")
                };
                bytes += value.len() as u64;
            }
            ensure!(preview.bytes == bytes, "incorrect retained size");
            ensure!(
                preview.available_batches == page.policy.capacity - page.entries.len() as u64
                    && preview.bytes.checked_add(preview.available_bytes)
                        == Some(preview.terms.bytes),
                "inconsistent retention preview"
            );
            if let Some(range) = preview.range {
                let end = page.entries.partition_point(|e| e.index <= range.through);
                ensure!(
                    range == Range::new(page.policy_revision, page.epoch, &page.entries[..end])?,
                    "different retirement inputs"
                );
            }
        }
        let mut batches = BTreeSet::new();
        let mut positions = BTreeSet::new();
        for e in &page.entries {
            ensure!(
                e.batch.issuer == owner
                    && batches.insert(e.receipt.body.batch)
                    && positions.insert((e.batch.body.stream, e.batch.body.sequence)),
                "unrecognized owner or repeated activity position"
            );
        }
        let mut active = BTreeSet::new();
        for (batch, summary) in &page.summaries {
            ensure!(
                batches.contains(batch)
                    && active.insert(*batch)
                    && summary.method == SCHEMA
                    && (1..=page.policy_revision).contains(&summary.range.revision),
                "missing or incompatible activity summary"
            );
        }
        Ok(Self {
            route,
            network: pin.network,
            owner,
            page,
        })
    }

    pub fn preview(&self) -> Option<&crate::contributions::retention::Preview> {
        self.page.preview.as_ref()
    }

    fn collect(&self, keys: &[Key<'_>], entries: &[Entry]) -> Result<Builder> {
        let mut builder = Builder::default();
        let mut ordered = Vec::new();
        for e in entries {
            let summary = self
                .page
                .summaries
                .iter()
                .find(|(batch, _)| *batch == e.receipt.body.batch)
                .map(|(_, s)| s);
            ensure!(
                summary.is_none_or(|s| s.range.through < e.index),
                "invalid summary cutoff"
            );
            ordered.push((summary, e));
        }
        // A concurrent append may precede delivery of the replacement.
        // Account for its original inputs before considering the append.
        ordered.sort_by_key(|(summary, e)| summary.map_or(e.index, |s| s.range.through));
        for (summary, e) in ordered {
            let body = &e.batch.body;
            let key = keys
                .iter()
                .find(|k| {
                    k.approval.route == body.route
                        && k.approval.network == self.network
                        && k.approval.credential == self.owner
                        && k.approval.stream == body.stream
                        && k.approval.grant == body.grant
                })
                .context("missing activity stream key")?;
            builder.evidence.push(Provenance {
                batch: e.receipt.body.batch,
                author: key.approval.producer,
                provider: body.route.provider,
                index: e.index,
                accepted_at: e.accepted_at,
            });
            if let Some(claim) = summary {
                ensure!(key.approval.schema == SCHEMA, "unapproved summary producer");
                let (_, _, values) = key.approval.recover(key.key, &e.batch)?;
                ensure!(values.len() == 1, "expected one private summary");
                let value: Value = serde_json::from_slice(&values[0])?;
                ensure!(
                    value.summary == *claim && serde_json::to_vec(&value)? == values[0],
                    "changed summary range or encoding"
                );
                builder.summary(value, e)?;
            } else {
                ensure!(key.approval.schema == super::SCHEMA, "unrecognized summary");
                let snapshot = Stream(key.approval.clone()).open(key.key, &e.batch, &e.receipt)?;
                builder.detail(snapshot, key.approval.producer.id, e)?;
            }
        }
        Ok(builder)
    }

    /// Prepare a replacement for all entries present at read time. Persist
    /// the exact result before requesting preparation, delivery or retirement.
    pub fn seal(
        &self,
        keys: &[Key<'_>],
        producer: &impl Signer,
        signer: &mut ContributionSigner<'_, impl Signer>,
        sequence: u64,
        now: u64,
    ) -> Result<(Summary, Signed<Batch>)> {
        let through = self.page.entries.last().context("empty history")?.index;
        self.seal_through(keys, producer, signer, sequence, now, through)
    }

    /// Select an exact whole-batch prefix, for example from the IDS preview.
    pub fn seal_through(
        &self,
        keys: &[Key<'_>],
        producer: &impl Signer,
        signer: &mut ContributionSigner<'_, impl Signer>,
        sequence: u64,
        now: u64,
        through: u64,
    ) -> Result<(Summary, Signed<Batch>)> {
        let a = &signer.approval;
        ensure!(
            a.route == self.route
                && a.network == self.network
                && a.credential == self.owner
                && a.policy == self.page.policy
                && a.schema == SCHEMA
                && a.producer == producer.credential(),
            "wrong activity compactor"
        );
        let end = self
            .page
            .entries
            .binary_search_by_key(&through, |e| e.index)
            .map_err(|_| anyhow::anyhow!("not an activity batch boundary"))?;
        let entries = &self.page.entries[..=end];
        let summary = Summary {
            range: Range::new(self.page.policy_revision, self.page.epoch, entries)?,
            method: SCHEMA.into(),
        };
        let value = self.collect(keys, entries)?.value(summary.clone())?;
        let values = [serde_json::to_vec(&value)?];
        let request = Observation::prepare(
            producer, self.route, a.grant, a.stream, sequence, SCHEMA, &values,
        )?;
        Ok((summary, signer.seal(now, &request, &values)?))
    }

    /// Rebuild after compaction or a move. Never bring records forward
    /// from an older cache, including when the same writer reconnects.
    pub fn refresh(&self, previous: &Copy, keys: &[Key<'_>], now: u64) -> Result<Copy> {
        ensure!(
            previous.owner == self.owner
                && previous.route.retained_at(self.route)
                && previous.head <= self.page.head
                && (previous.epoch.is_none() || self.page.epoch.is_some())
                && (!previous.omitted || self.page.omitted),
            "unrelated or older activity history"
        );
        let next = self.review(keys, now)?;
        ensure!(
            previous.head != next.head
                || (previous.epoch == next.epoch && previous.evidence == next.evidence),
            "conflicting activity at confirmed head"
        );
        Ok(next)
    }

    /// Returns a new complete owner view. Keep any old copy separate on
    /// failure, including when a retained stream can no longer be decrypted.
    pub fn review(&self, keys: &[Key<'_>], now: u64) -> Result<Copy> {
        let builder = self.collect(keys, &self.page.entries)?;
        let rows = builder.rows()?;
        Ok(Copy {
            owner: self.owner,
            terms: self.preview().map(|p| p.terms),
            route: self.route,
            head: self.page.head,
            epoch: self.page.epoch,
            omitted: self.page.omitted,
            refreshed: now,
            summaries: self.page.summaries.clone(),
            gaps: builder.gaps(),
            truncated: builder.truncated,
            evidence: builder.evidence,
            events: builder.events,
            rows,
        })
    }
}

/// Evidence reference for one surviving batch. After a handoff the accepting
/// provider can differ from the provider of the current page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provenance {
    pub batch: Address,
    pub author: Credential,
    pub provider: Credential,
    pub index: u64,
    pub accepted_at: u64,
}

/// Sensitive plaintext for authenticated, owner-only local storage. It
/// contains neither a stream key nor credentials capable of signing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Copy {
    pub owner: Credential,
    pub terms: Option<Retention>,
    pub evidence: Vec<Provenance>,
    pub route: Route,
    pub head: u64,
    pub epoch: Option<Address>,
    /// History retired without a replacement. Its observation dates are unknown.
    pub omitted: bool,
    pub refreshed: u64,
    pub summaries: Vec<(Address, Summary)>,
    pub gaps: u64,
    pub truncated: u64,
    pub events: Vec<Event>,
    pub rows: Vec<Row>,
}

impl Copy {
    /// Decode only after checking the local store's authentication and scope.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        Ok(serde_json::from_slice(bytes)?)
    }

    /// Confirm the selected owner and collection before exposing cached
    /// records. The host separately authenticates access to local storage.
    pub fn decode_for(bytes: &[u8], owner: Credential, route: Route) -> Result<Self> {
        let copy = Self::decode(bytes)?;
        ensure!(
            copy.owner == owner
                && owner.id == route.collection.subject
                && copy.route.retained_at(route),
            "unrelated activity cache"
        );
        Ok(copy)
    }

    /// None indicates clock skew. This is time since local refresh.
    pub fn age(&self, now: u64) -> Option<u64> {
        now.checked_sub(self.refreshed)
    }

    pub fn stale(&self, route: Route, head: u64, epoch: Option<Address>) -> bool {
        self.route != route || self.head != head || self.epoch != epoch
    }

    pub fn day(&self, time: u64) -> Day {
        self.select(time, None, None)
    }

    fn matching(
        &self,
        resource: Option<Scope>,
        recipient: Option<Recipient>,
    ) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(move |row| {
            resource.is_none_or(|r| r == row.scope) && recipient.is_none_or(|r| r == row.recipient)
        })
    }

    pub fn select(&self, time: u64, resource: Option<Scope>, recipient: Option<Recipient>) -> Day {
        Day::from_rows(
            time,
            self.matching(resource, recipient),
            self.omitted || self.gaps > 0 || self.truncated > 0,
        )
    }
}
