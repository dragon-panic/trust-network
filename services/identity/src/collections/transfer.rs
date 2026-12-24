//! A freeze and an edit compete under the same collection lock.
use super::{Collections, Event, State};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Signed, Wallet};
use protocol::{
    resolution::{Assignment, Locator, Lookup, Resolution},
    resources::{
        MAX_PAGE, Reply,
        transfer::{Checkpoint, Handoff, Import, Package, Status},
    },
};

impl State {
    pub(super) fn active(&self) -> Result<()> {
        ensure!(self.log.is_none(), "contribution collection");
        ensure!(self.frozen.is_none(), "collection frozen");
        ensure!(
            self.import
                .as_ref()
                .is_none_or(|h| h.import.body.status == Status::ReadyForSwitch),
            "pending reconciliation"
        );
        Ok(())
    }

    pub(super) fn checkpoint(
        &self,
        provider: &Wallet,
        network: Credential,
        source: &Assignment,
        destination: Option<Locator>,
    ) -> Result<(Option<Event>, Reply)> {
        if let Some(seal) = &self.frozen {
            ensure!(
                seal.body.destination == destination && &seal.body.source == source,
                "collection frozen"
            );
            return Ok((
                None,
                Reply::Checkpoint(
                    Box::new(seal.clone()),
                    self.definition.clone().context("unknown collection")?,
                ),
            ));
        }
        self.active()?;
        let definition = self.definition.clone().context("unknown collection")?;
        let collection = definition.collection;
        let signed = provider.sign(Checkpoint {
            network: network.id,
            collection,
            definition: definition.digest()?,
            source: source.clone(),
            destination,
            revision: self.history.len() as u64,
            history: Checkpoint::digest(&self.history)?,
        })?;
        Checkpoint::verify(&signed, network, collection, source)?;
        let event = signed
            .body
            .destination
            .is_some()
            .then(|| Event::Frozen(Box::new(signed.clone())));
        Ok((event, Reply::Checkpoint(Box::new(signed), definition)))
    }

    pub(super) fn history_page(&self, offset: u64, through: u64) -> Result<Reply> {
        ensure!(
            offset < through && through <= self.history.len() as u64,
            "unknown history range"
        );
        let end = (offset as usize + MAX_PAGE).min(through as usize);
        Ok(Reply::History(self.history[offset as usize..end].to_vec()))
    }
}

impl Collections<'_> {
    /// Operator intake from a private file. Verify the entire package before
    /// installing one event. No grant, wallet or feed state crosses hosts.
    pub fn import(
        &self,
        package: Package,
        resolve: impl FnOnce(&Lookup) -> Result<Signed<Resolution>>,
    ) -> Result<Handoff> {
        self.intake(package, resolve, true)
    }

    /// Look up existing evidence only. Even a valid, never-before-seen
    /// package cannot install history through this path.
    pub fn recover_import(
        &self,
        package: Package,
        resolve: impl FnOnce(&Lookup) -> Result<Signed<Resolution>>,
    ) -> Result<Handoff> {
        self.intake(package, resolve, false)
    }

    fn intake(
        &self,
        package: Package,
        resolve: impl FnOnce(&Lookup) -> Result<Signed<Resolution>>,
        install: bool,
    ) -> Result<Handoff> {
        let checkpoint = &package.checkpoint;
        let collection = checkpoint.body.collection;
        let lookup = Lookup::new(collection.subject, Some(collection.collection))?;
        let answer = resolve(&lookup)?;
        lookup.verify(&answer, self.network)?;
        let current = answer
            .body
            .assignment
            .as_ref()
            .context("missing assignment")?;
        let source = &checkpoint.body.source;
        let switched = current != source;
        if switched {
            ensure!(
                current.locator.ids == self.provider.credential()
                    && source.revision.checked_add(1) == Some(current.revision),
                "unrelated import assignment"
            );
        }
        package.verify(self.network, collection, source)?;
        let reference = checkpoint.reference()?;
        // The checkpoint covers definition, records and byte digests, but
        // an Archive placement hint is supplied separately in the package.
        let sources: Vec<_> = package.backings.iter().map(|b| b.source()).collect();
        let backing_sources = Address::of(&serde_json::to_vec(&sources)?);
        self.stream(collection).decide(|state, _| {
            ensure!(state.log.is_none(), "contribution collection");
            if let Some((prior, receipt)) = state.import_receipts.get(&reference) {
                ensure!(
                    *prior == backing_sources && receipt.checkpoint == *checkpoint,
                    "conflicting import package"
                );
                receipt.import.verify(self.provider.credential())?;
                if switched {
                    let final_import = state.import.as_ref().context("missing final import")?;
                    ensure!(
                        final_import.destination(self.network, source)? == &current.locator,
                        "wrong switched destination"
                    );
                }
                return Ok((None, receipt.clone()));
            }
            ensure!(install && !switched, "no matching import");
            ensure!(
                source.locator.ids.id != self.provider.id(),
                "already assigned here"
            );
            ensure!(
                package.records.len() <= self.revision_limit,
                "collection full"
            );
            let status = match &checkpoint.body.destination {
                Some(locator) => {
                    ensure!(
                        locator.ids == self.provider.credential(),
                        "wrong import destination"
                    );
                    Status::ReadyForSwitch
                }
                None => Status::PendingReconciliation,
            };
            let evidence = Handoff {
                checkpoint: checkpoint.clone(),
                import: self.provider.sign(Import {
                    checkpoint: reference,
                    verified_revision: checkpoint.body.revision,
                    status,
                })?,
            };
            if let Some(previous) = &state.import {
                ensure!(
                    previous.import.body.status == Status::PendingReconciliation
                        && previous.checkpoint.body.definition == checkpoint.body.definition
                        && package.records.starts_with(&state.history),
                    "incompatible recovery history"
                );
            } else {
                ensure!(
                    state.definition.is_none() && state.history.is_empty(),
                    "destination already contains this collection"
                );
            }
            let mut backings = package.backings.iter();
            for (stored, payload) in package
                .records
                .iter()
                .zip(protocol::resources::transfer::payloads(&package.records)?)
            {
                let r = &stored.record.body;
                if let Some(p) = payload {
                    let pin = protocol::resources::Record::verify(
                        &stored.record,
                        stored.resolution.body.credential,
                        r.item,
                        &r.schema,
                    )?;
                    self.restore_data(
                        &pin,
                        p,
                        backings.next().context("missing payload backing")?,
                    )?;
                }
            }
            let event = Event::Imported {
                backing_sources,
                evidence: Box::new(evidence.clone()),
                definition: package.definition,
                records: package.records,
            };
            Ok((Some(event), evidence))
        })
    }
}
