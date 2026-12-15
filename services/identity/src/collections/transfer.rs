//! A freeze and an edit compete under the same collection lock.
use super::{Collections, Event, State};
use anyhow::{Context, Result, ensure};
use crypto::{Credential, Signed, Wallet};
use protocol::{
    resolution::{Assignment, Locator, Lookup, Resolution},
    resources::{
        MAX_PAGE, Reply,
        transfer::{Checkpoint, Handoff, Import, Package, Status},
    },
};

impl State {
    pub(super) fn active(&self) -> Result<()> {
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
        let checkpoint = &package.checkpoint;
        let collection = checkpoint.body.collection;
        let lookup = Lookup::new(collection.subject, Some(collection.collection))?;
        let answer = resolve(&lookup)?;
        lookup.verify(&answer, self.network)?;
        let source = answer
            .body
            .assignment
            .as_ref()
            .context("missing assignment")?;
        ensure!(
            source.locator.ids.id != self.provider.id(),
            "already assigned here"
        );
        ensure!(
            package.records.len() <= self.revision_limit,
            "collection full"
        );
        package.verify(self.network, collection, source)?;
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
                checkpoint: checkpoint.reference()?,
                verified_revision: checkpoint.body.revision,
                status,
            })?,
        };
        self.stream(collection).decide(|state, _| {
            if state.import.as_ref() == Some(&evidence) {
                return Ok((None, evidence));
            }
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
            for stored in &package.records {
                let r = &stored.record.body;
                if let protocol::resources::Content::Data(p) = r.content {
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
                evidence: Box::new(evidence.clone()),
                definition: package.definition,
                records: package.records,
            };
            Ok((Some(event), evidence))
        })
    }
}
