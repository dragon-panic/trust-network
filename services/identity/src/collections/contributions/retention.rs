//! Prefix retirement and private operator maintenance.
use super::*;
use protocol::contributions::retention::{MAX_SUMMARIES, Preview, Range};
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Pending {
    pub grant: Address,
    pub batch: Address,
    pub summary: Summary,
    pub accepted: Option<Accepted>,
}
impl Log {
    pub(super) fn validate_retention(&self) -> Result<()> {
        if let Some(terms) = self.terms {
            terms.validate(self.policy()?)?;
            ensure!(self.bytes() <= terms.bytes, "retained bytes exceed policy");
        }
        ensure!(
            self.summaries.len() <= MAX_SUMMARIES && (!self.omitted || self.epoch.is_some()),
            "invalid retained coverage"
        );
        for (digest, summary) in &self.summaries {
            let entry = self
                .entries
                .iter()
                .find(|a| a.receipt.body.batch == *digest)
                .context("missing summary")?;
            ensure!(
                self.epoch.is_some()
                    && summary.range.through < entry.index
                    && summary.range.revision <= self.revision
                    && protocol::resources::versioned(&summary.method),
                "inconsistent summary"
            );
        }
        Ok(())
    }
    pub(super) fn bytes(&self) -> u64 {
        self.entries.iter().map(|a| a.bytes).sum()
    }
    pub(super) fn evidence(&self) -> impl Iterator<Item = &Accepted> {
        self.entries
            .iter()
            .chain(&self.retired)
            .chain(self.pending.as_ref().and_then(|p| p.accepted.as_ref()))
    }
    fn range(&self, n: usize) -> Result<Range> {
        let positions: Vec<_> = self.entries[..n]
            .iter()
            .map(|a| (a.index, a.accepted, a.receipt.body.batch))
            .collect();
        Range::positions(self.revision, self.epoch, &positions)
    }
    fn eligible(&self, now: u64, age: u64) -> Result<usize> {
        let terms = self.terms.context("retention not agreed")?;
        let max = self
            .entries
            .len()
            .saturating_sub(terms.minimum_batches as usize);
        Ok(self.entries[..max]
            .iter()
            .take_while(|a| a.accepted.checked_add(age).is_some_and(|t| t <= now))
            .count())
    }
    pub(super) fn preview(&self, now: u64) -> Result<Option<Preview>> {
        let Some(terms) = self.terms else {
            return Ok(None);
        };
        let n = self.eligible(now, terms.minimum_seconds)?;
        let bytes = self.bytes();
        Ok(Some(Preview {
            terms,
            range: if n > 0 { Some(self.range(n)?) } else { None },
            earliest: self
                .entries
                .first()
                .and_then(|a| a.accepted.checked_add(terms.minimum_seconds)),
            bytes,
            available_batches: self.policy()?.capacity - self.entries.len() as u64,
            available_bytes: terms.bytes - bytes,
        }))
    }
    pub(super) fn expiring(&self, now: u64) -> Result<Option<Range>> {
        let Some(t) = self.terms else { return Ok(None) };
        let Some(age) = t.expire_seconds else {
            return Ok(None);
        };
        if self.frozen.is_some() || t.require_summary || self.pending.is_some() {
            return Ok(None);
        }
        let n = self.eligible(now, age)?;
        if n == 0 {
            Ok(None)
        } else {
            Ok(Some(self.range(n)?))
        }
    }
    fn check_range(&self, r: Range, now: u64) -> Result<usize> {
        let t = self.terms.context("retention not agreed")?;
        let n = self.entries.partition_point(|a| a.index <= r.through);
        ensure!(
            n <= self.eligible(now, t.minimum_seconds)? && self.range(n)? == r,
            "stale or protected retirement prefix"
        );
        Ok(n)
    }
    pub(super) fn check_prepare(&self, grant: Address, summary: &Summary, now: u64) -> Result<()> {
        let n = self.check_range(summary.range, now)?;
        let writer = self.writers.get(&grant).context("unknown compactor")?;
        ensure!(
            self.pending.is_none()
                && !writer.closed
                && writer.grant.body.through >= now
                && (writer.cutoff == 0 || writer.summary)
                && protocol::resources::versioned(&summary.method)
                && summary.method.len() <= 128,
            "unavailable summary stream"
        );
        let remaining = self.entries[n..]
            .iter()
            .filter(|a| self.summaries.contains_key(&a.receipt.body.batch))
            .count();
        ensure!(remaining < MAX_SUMMARIES, "summary limit");
        Ok(())
    }
    pub(super) fn check_retire(
        &self,
        r: Range,
        replacement: Option<Address>,
        now: u64,
    ) -> Result<()> {
        let n = self.check_range(r, now)?;
        let t = self.terms.context("retention not agreed")?;
        match (&self.pending, replacement) {
            (None, None) => ensure!(!t.require_summary, "replacement required"),
            (Some(p), Some(d)) => {
                let a = p.accepted.as_ref().context("replacement not accepted")?;
                ensure!(
                    p.summary.range == r && p.batch == d && a.receipt.body.batch == d,
                    "wrong replacement"
                );
                ensure!(
                    self.entries[n..].iter().map(|a| a.bytes).sum::<u64>() + a.bytes <= t.bytes,
                    "replacement too large"
                );
            }
            _ => anyhow::bail!("pending replacement mismatch"),
        }
        Ok(())
    }
    pub(super) fn retire(&mut self, r: Range) {
        let n = self.entries.partition_point(|a| a.index <= r.through);
        for a in self.entries.drain(..n) {
            self.summaries.remove(&a.receipt.body.batch);
            self.writers.get_mut(&a.grant).unwrap().retired = a.sequence;
            self.retired.push(a);
        }
        self.epoch = Some(r.inputs);
        if let Some(p) = self.pending.take() {
            let a = p.accepted.expect("checked replacement");
            self.summaries.insert(p.batch, p.summary);
            let i = self.entries.partition_point(|e| e.index < a.index);
            self.entries.insert(i, a);
        } else {
            self.omitted = true;
        }
    }
}
impl Log {
    pub(super) fn admit(
        &self,
        grant: Address,
        digest: Address,
        bytes: u64,
        limit: usize,
    ) -> Result<()> {
        let writer = self.writers.get(&grant).context("unknown writer")?;
        if writer.summary {
            let p = self.pending.as_ref().context("no approved replacement")?;
            ensure!(
                p.grant == grant && p.batch == digest && p.accepted.is_none(),
                "unapproved replacement"
            );
        } else {
            ensure!(
                self.entries.len() < limit && (self.entries.len() as u64) < self.policy()?.capacity,
                "collection full"
            );
        }
        if let Some(t) = self.terms {
            let total = self.bytes().checked_add(bytes).context("byte overflow")?;
            if !writer.summary {
                ensure!(total <= t.bytes, "collection byte limit");
            }
            if let Some(p) = &self.pending {
                let released: u64 = self
                    .entries
                    .iter()
                    .take_while(|a| a.index <= p.summary.range.through)
                    .map(|a| a.bytes)
                    .sum();
                let extra = p.accepted.as_ref().map_or(0, |a| a.bytes);
                ensure!(
                    total - released + extra <= t.bytes,
                    "insufficient replacement space"
                );
            }
        }
        Ok(())
    }
}

// Repacking replaces a private journal prefix, never the logical head.
impl crypto::Statement for Log {
    const SCHEMA: &'static str = "ids-contributions/journal/1";
}
impl Log {
    pub(super) fn active(&self) -> impl Iterator<Item = &Accepted> {
        self.entries
            .iter()
            .chain(self.pending.as_ref().and_then(|p| p.accepted.as_ref()))
    }
    fn check_local(&self, ids: &Collections<'_>, collection: Collection) -> Result<()> {
        let route = self.route.context("missing placement")?;
        ensure!(
            route.network == ids.network.id
                && route.collection == collection
                && route.provider == ids.provider.credential(),
            "wrong log for maintenance"
        );
        Ok(())
    }
}
impl Collections<'_> {
    /// Provider maintenance is local. Repeating it can finish an interrupted
    /// cleanup without issuing a new participant instruction.
    pub fn maintain_contributions(&self, collection: Collection) -> Result<()> {
        self.maintain_at(collection, types::now()?)
    }
    pub(super) fn maintain_at(&self, collection: Collection, now: u64) -> Result<()> {
        let stream = self.stream(collection);
        stream.decide(|state, _| {
            let log = state.log.as_ref().context("missing log")?;
            log.check_local(self, collection)?;
            // Import itself is not authority to take the successor position.
            // A new control or append at the replacement requires a fresh
            // assignment check on the ordinary restricted circuit.
            ensure!(
                !log.import
                    .as_ref()
                    .is_some_and(|h| h.import.body.verified_index == log.head),
                "awaiting first authorized change after handoff"
            );
            let Some(range) = log.expiring(now)? else {
                return Ok((None, ()));
            };
            let event = Commit::Expired {
                at: now,
                range,
                index: successor(log.head)?,
            };
            Ok((Some(Event::Contribution(Box::new(event))), ()))
        })?;
        stream.compact(|state| {
            let mut log = state.log.clone().context("missing log")?;
            log.audit(self, collection)?;
            // Frozen checkpoints must reproduce the identical transfer package.
            if log.frozen.is_none() {
                log.retired
                    .retain(|e| now <= e.retry_through || now.saturating_sub(e.accepted) < 60);
            }
            Ok(Event::Contribution(Box::new(Commit::Repacked(Box::new(
                self.provider.sign(log)?,
            )))))
        })?;
        self.sweep(collection)
    }

    fn sweep(&self, collection: Collection) -> Result<()> {
        let directory = self
            .batch_path(collection, Address::of(&[]))
            .parent()
            .unwrap()
            .to_owned();
        self.stream(collection)
            .stage(&store::Snapshot::default(), |state| {
                let log = state.log.as_ref().context("missing log")?;
                log.check_local(self, collection)?;
                let retained = log
                    .active()
                    .map(|a| self.batch_path(collection, a.receipt.body.batch))
                    .collect::<std::collections::BTreeSet<_>>();
                if directory.try_exists()? {
                    for entry in directory.read_dir()? {
                        let entry = entry?;
                        if entry.file_type()?.is_file() && !retained.contains(&entry.path()) {
                            fs::remove_file(entry.path())?;
                        }
                    }
                    fs::File::open(&directory)?.sync_all()?;
                }
                Ok(())
            })
    }
}

#[cfg(test)]
mod tests;
