//! Private operator handoff. Only the final snapshot travels. Payloads
//! are staged separately and become visible with one verified import.
use super::*;
use protocol::{
    contributions::transfer::{Checkpoint, Handoff, Import, Package},
    resolution::Assignment,
};
use std::collections::BTreeSet;

#[derive(Serialize, Deserialize)]
pub(in crate::collections) struct Installed {
    evidence: Handoff,
    snapshot: Log,
}

fn route(network: Id, collection: Collection, assignment: &Assignment) -> Route {
    Route {
        network,
        collection,
        provider: assignment.locator.ids,
        assignment: assignment.revision,
    }
}

impl Installed {
    pub(super) fn validate(&self, current: Option<&Log>) -> Result<()> {
        ensure!(current.is_none(), "destination already contains this log");
        let proof = &self.evidence.checkpoint.body;
        self.evidence.destination(proof.network, &proof.source)?;
        ensure!(
            proof.state == Address::of(&serde_json::to_vec(&self.snapshot)?),
            "corrupt installed snapshot"
        );
        self.snapshot.verify_freeze(proof)
    }

    pub(super) fn log(&self) -> Log {
        let mut log = self.snapshot.clone();
        let proof = &self.evidence.checkpoint.body;
        log.route = Some(Route {
            network: proof.network,
            collection: proof.collection,
            provider: proof.destination.ids,
            assignment: proof.source.revision + 1,
        });
        log.import = Some(self.evidence.clone());
        log.frozen = None;
        log.decisions.clear();
        log
    }
}

impl Log {
    fn verify_freeze(&self, proof: &Checkpoint) -> Result<()> {
        let freeze = self.frozen.as_ref().context("missing source freeze")?;
        let Action::Freeze {
            expected,
            destination: Some(next),
        } = &freeze.body.action
        else {
            anyhow::bail!("missing handoff destination")
        };
        let decision = self
            .decisions
            .get(&freeze.body.id)
            .context("missing freeze decision")?;
        freeze.verify(freeze.issuer)?;
        decision.verify(proof.source.locator.ids)?;
        ensure!(
            freeze.issuer.id == proof.collection.subject
                && freeze.body.route == route(proof.network, proof.collection, &proof.source)
                && self.route == Some(freeze.body.route)
                && next == &proof.destination
                && successor(*expected)? == proof.index
                && self.head == proof.index
                && self.revision > 0
                && decision.body.index == proof.index
                && decision.body.policy_revision == self.revision
                && decision.body.request == freeze.reference()?
                && self.decisions.len() == 1
                && self.import.is_none()
                && self.pending.is_none()
                && self.readers.is_empty()
                && self.writers.values().all(|w| w.closed),
            "inconsistent frozen log"
        );
        Ok(())
    }

    fn verify_contents(
        &self,
        network: Credential,
        proof: &Checkpoint,
        batches: &[Signed<Batch>],
    ) -> Result<()> {
        self.verify_freeze(proof)?;
        let policy = self.policy()?;
        policy.validate()?;
        ensure!(
            self.entries.len() == batches.len()
                && batches.len() as u64 <= policy.capacity
                && self.writers.len() <= MAX_STREAMS,
            "incomplete or oversized contribution log"
        );
        let mut streams = BTreeSet::new();
        let mut cutoffs = BTreeMap::new();
        for (reference, writer) in &self.writers {
            writer.grant.verify(writer.grant.issuer)?;
            writer.terms.validate()?;
            ensure!(
                writer.grant.reference()? == *reference
                    && writer.grant.issuer.id == proof.collection.subject
                    && writer.grant.body.network == network
                    && streams.insert(writer.terms.stream)
                    && writer.bytes <= writer.terms.bytes
                    && writer.retired <= writer.cutoff
                    && writer.cutoff < proof.index,
                "inconsistent writer cutoff"
            );
            cutoffs.insert(*reference, writer.retired);
        }
        let mut indexes = BTreeSet::new();
        let mut sequences = BTreeSet::new();
        let source = route(proof.network, proof.collection, &proof.source);
        for entry in self.retired.iter().chain(&self.entries) {
            let writer = self.writers.get(&entry.grant).context("missing writer")?;
            entry.receipt.verify(entry.route.provider)?;
            ensure!(
                entry.route.retained_at(source)
                    && writer.grant.body.service == entry.route.provider.id
                    && entry.bytes <= protocol::contributions::MAX_BATCH_BYTES as u64
                    && (1..proof.index).contains(&entry.index)
                    && indexes.insert(entry.index)
                    && entry.sequence > 0
                    && sequences.insert((entry.grant, entry.sequence))
                    && entry.retry_through > entry.accepted,
                "inconsistent acceptance evidence"
            );
        }
        for entry in &self.retired {
            ensure!(
                entry.sequence <= self.writers[&entry.grant].retired,
                "retry beyond retired range"
            );
        }
        let mut previous = 0;
        for (entry, batch) in self.entries.iter().zip(batches) {
            let cutoff = cutoffs.get_mut(&entry.grant).context("missing cutoff")?;
            let body = &batch.body;
            batch.verify(batch.issuer)?;
            ensure!(
                entry.index > previous
                    && entry.sequence == successor(*cutoff)?
                    && batch.issuer.id == proof.collection.subject
                    && batch.reference()? == entry.receipt.body.batch
                    && body.grant == entry.grant
                    && body.route == entry.route
                    && body.sequence == entry.sequence
                    && body.stream == self.writers[&entry.grant].terms.stream
                    && self.writers[&entry.grant].summary
                        == self.summaries.contains_key(&entry.receipt.body.batch)
                    && body.validate(batch.issuer, policy)? == entry.bytes,
                "missing or inconsistent retained batch"
            );
            *cutoff = entry.sequence;
            previous = entry.index;
        }
        ensure!(
            cutoffs.iter().all(|(id, n)| self.writers[id].cutoff == *n),
            "skipped writer cutoff"
        );
        self.validate_retention()
    }
}

impl Collections<'_> {
    fn contribution_assignment(
        &self,
        collection: Collection,
        resolve: impl FnOnce(&Lookup) -> Result<Signed<Resolution>>,
    ) -> Result<Assignment> {
        let lookup = Lookup::new(collection.subject, Some(collection.collection))?;
        let answer = resolve(&lookup)?;
        lookup.verify(&answer, self.network)?;
        answer.body.assignment.context("missing assignment")
    }

    /// Export the exact frozen view to the owner-selected replacement.
    pub fn export_contributions(
        &self,
        collection: Collection,
        resolve: impl FnOnce(&Lookup) -> Result<Signed<Resolution>>,
    ) -> Result<Package> {
        let source = self.contribution_assignment(collection, resolve)?;
        ensure!(
            source.locator.ids == self.provider.credential(),
            "wrong source"
        );
        let mut log = self
            .stream(collection)
            .state()?
            .log
            .context("unknown log")?;
        let freeze = log.frozen.as_ref().context("log still active")?;
        let Action::Freeze {
            destination: Some(destination),
            ..
        } = &freeze.body.action
        else {
            anyhow::bail!("no transfer authorized")
        };
        log.import = None;
        log.readers.clear();
        log.decisions.retain(|id, _| *id == freeze.body.id);
        for writer in log.writers.values_mut() {
            writer.closed = true;
        }
        let snapshot = serde_json::to_vec(&log)?;
        let proof = Checkpoint {
            network: self.network.id,
            collection,
            source,
            destination: destination.clone(),
            index: log.head,
            state: Address::of(&snapshot),
        };
        let batches = log
            .entries
            .iter()
            .map(|entry| Ok(self.load_entry(collection, entry)?.batch))
            .collect::<Result<Vec<_>>>()?;
        log.verify_contents(self.network, &proof, &batches)?;
        let checkpoint = self.provider.sign(proof)?;
        Checkpoint::verify(
            &checkpoint,
            self.network.id,
            collection,
            &checkpoint.body.source,
        )?;
        Ok(Package {
            checkpoint,
            snapshot,
            batches,
        })
    }

    /// Install once before reassignment. An exact retry can recover the
    /// attestation after reassignment without restoring retired payloads.
    pub fn import_contributions(
        &self,
        package: Package,
        resolve: impl FnOnce(&Lookup) -> Result<Signed<Resolution>>,
    ) -> Result<Handoff> {
        let Package {
            checkpoint,
            snapshot,
            batches,
        } = package;
        let proof = &checkpoint.body;
        let collection = proof.collection;
        let current = self.contribution_assignment(collection, resolve)?;
        Checkpoint::verify(&checkpoint, self.network.id, collection, &proof.source)?;
        let switched = current != proof.source;
        ensure!(
            proof.destination.ids == self.provider.credential()
                && (!switched
                    || (current.locator == proof.destination
                        && current.revision == proof.source.revision + 1))
                && proof.state == Address::of(&snapshot),
            "wrong assignment or changed contribution snapshot"
        );
        let log: Log = serde_json::from_slice(&snapshot)?;
        ensure!(
            snapshot == serde_json::to_vec(&log)?,
            "noncanonical snapshot"
        );
        log.verify_contents(self.network, proof, &batches)?;
        self.stream(collection).decide(|state, _| {
            if let Some(installed) = state.log.as_ref().and_then(|l| l.import.as_ref()) {
                ensure!(
                    installed.checkpoint == checkpoint,
                    "conflicting contribution import"
                );
                if !switched {
                    // A replacement that lost a staged file cannot confirm
                    // readiness. Once switched the history may have advanced.
                    for entry in &log.entries {
                        self.load_entry(collection, entry)?;
                    }
                }
                return Ok((None, installed.clone()));
            }
            ensure!(
                !switched
                    && state.log.is_none()
                    && state.definition.is_none()
                    && state.import.is_none()
                    && state.history.is_empty(),
                "destination unavailable"
            );
            ensure!(batches.len() <= self.revision_limit, "collection full");
            for batch in &batches {
                let path = self.batch_path(collection, batch.reference()?);
                fs::create_dir_all(path.parent().unwrap())?;
                store::save(&path, batch)?;
            }
            let evidence = Handoff {
                import: self.provider.sign(Import {
                    checkpoint: checkpoint.reference()?,
                    verified_index: log.head,
                })?,
                checkpoint,
            };
            let installed = Installed {
                snapshot: log,
                evidence: evidence.clone(),
            };
            Ok((
                Some(Event::Contribution(Box::new(Commit::Imported(Box::new(
                    installed,
                ))))),
                evidence,
            ))
        })
    }

    /// Trusted operator recovery of one exact signed instruction. The old
    /// writer grant gives no authority to call this method or append again.
    pub fn recover_contribution(
        &self,
        batch: &Signed<Batch>,
        resolve: impl FnOnce(&Lookup) -> Result<Signed<Resolution>>,
    ) -> Result<Signed<Receipt>> {
        let body = &batch.body;
        let collection = body.route.collection;
        let current = self.contribution_assignment(collection, resolve)?;
        let log = self
            .stream(collection)
            .state()?
            .log
            .context("unknown log")?;
        ensure!(
            current.locator.ids == self.provider.credential()
                && log.route == Some(route(self.network.id, collection, &current))
                && batch.issuer.id == collection.subject,
            "wrong contribution placement or owner"
        );
        batch.verify(batch.issuer)?;
        let now = types::now()?;
        let entry = log
            .entries
            .iter()
            .chain(&log.retired)
            .find(|e| {
                e.grant == body.grant && e.sequence == body.sequence && now <= e.retry_through
            })
            .context("acceptance unresolved")?;
        entry.receipt.verify(body.route.provider)?;
        ensure!(
            entry.receipt.body.batch == batch.reference()?,
            "sequence conflict"
        );
        Ok(entry.receipt.clone())
    }
}

#[cfg(test)]
mod tests;
