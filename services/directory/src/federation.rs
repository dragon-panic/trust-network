//! Subject-local federation decisions participate in the same lookup snapshot
//! as direct recognition. Stopping reliance preserves the revision high-water mark.
use super::*;
use protocol::federation::{Receipt, Terms};
pub(super) fn now() -> Result<u64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs())
}
impl State {
    pub(super) fn active(&self, source: Id, collection: Option<Id>, at: u64) -> bool {
        self.decisions
            .get(&(source, collection))
            .is_none_or(|d| d.receipt.body.relied && d.agreement.body.through >= at)
    }
}

impl Directory {
    /// The console must display the exact record even when a previous
    /// response was lost and the subject has since rotated.
    pub fn preview_offer(
        &self,
        admin: &Wallet,
        terms: &Terms,
    ) -> Result<Option<Signed<Recognition>>> {
        self.authorize(admin)?;
        let state = self.stream(terms.subject).state()?;
        if let Some(old) = state.offers.get(&(terms.recipient.id, terms.collection))
            && old.body.terms == *terms
        {
            return Ok(old.body.record.clone());
        }
        if terms.withdraw {
            return Ok(None);
        }
        Ok(Some(self.local_record(terms.subject, terms.collection)?))
    }

    /// The issuing network can only speak for its own local decisions.
    pub fn offer(
        &self,
        admin: &Wallet,
        terms: Terms,
        expected: Option<Address>,
    ) -> Result<Signed<Agreement>> {
        self.authorize(admin)?;
        ensure!(terms.recipient.id != admin.id(), "expected a peer");
        self.stream(terms.subject).decide(|state, _| {
            let prior = state.offers.get(&(terms.recipient.id, terms.collection));
            if let Some(old) = prior {
                ensure!(old.body.recipient == terms.recipient, "peer pin changed");
                if old.body.terms == terms {
                    ensure!(
                        expected
                            == old
                                .body
                                .record
                                .as_ref()
                                .map(Signed::reference)
                                .transpose()?,
                        "disclosure changed"
                    );
                    return Ok((None, old.clone()));
                }
                ensure!(
                    !old.body.withdraw && old.body.revision.checked_add(1) == Some(terms.revision),
                    "stale or withdrawn offer"
                );
            } else {
                ensure!(terms.revision == 1 && !terms.withdraw, "unknown agreement");
            }
            let record = if terms.withdraw {
                None
            } else {
                ensure!(terms.through >= now()?, "expired offer");
                let r = state
                    .get(admin.id(), terms.collection)
                    .context("no local recognition for export")?;
                ensure!(expected == Some(r.reference()?), "disclosure changed");
                Some(r.clone())
            };
            let signed = admin.sign(Agreement { terms, record })?;
            Agreement::verify(&signed, admin.credential(), signed.body.recipient)?;
            Ok((Some(Event::Offered(Box::new(signed.clone()))), signed))
        })
    }
    /// Local stop closes this revision. A later renewal needs new approval.
    pub fn consider(
        &self,
        admin: &Wallet,
        peer: Credential,
        agreement: Signed<Agreement>,
        stop: bool,
    ) -> Result<Signed<Receipt>> {
        self.authorize(admin)?;
        Agreement::verify(&agreement, peer, self.authority)?;
        let terms = &agreement.body;
        let relied = !stop && !terms.withdraw;
        let receipt = admin.sign(Receipt {
            agreement: agreement.reference()?,
            relied,
        })?;
        self.stream(terms.subject).decide(|state, _| {
            if let Some(prior) = state
                .reliance_receipts
                .get(&(receipt.body.agreement, relied))
            {
                return Ok((None, prior.clone()));
            }
            let key = (peer.id, terms.collection);
            let prior = if let Some(old) = state.decisions.get(&key) {
                ensure!(old.agreement.issuer == peer, "peer pin changed");
                if old.agreement == agreement {
                    if old.receipt.body.relied == relied {
                        return Ok((None, old.receipt.clone()));
                    }
                    ensure!(stop, "reliance already stopped");
                } else {
                    ensure!(
                        !stop
                            && !old.agreement.body.withdraw
                            && old.agreement.body.revision < terms.revision,
                        "stale or withdrawn agreement"
                    );
                }
                old.agreement.body.record.as_ref()
            } else {
                ensure!(
                    !stop && state.get(peer.id, terms.collection).is_none(),
                    "unmanaged peer recognition"
                );
                // A fresh scoped agreement can cover the same recognition,
                // but switching to it cannot reset the peer's record revision.
                state
                    .imports
                    .get(&key)
                    .and_then(|history| history.last_key_value())
                    .map(|(_, import)| &import.record)
            };
            if let (Some(prior), Some(new)) = (prior, &terms.record) {
                ensure!(
                    prior == new || prior.body.revision() < new.body.revision(),
                    "stale or contradictory recognition"
                );
            }
            if relied {
                ensure!(terms.through >= now()?, "expired offer");
            }
            let decision = Decision {
                agreement: agreement.clone(),
                receipt: receipt.clone(),
            };
            Ok((Some(Event::Considered(Box::new(decision))), receipt))
        })
    }
}

impl Directory {
    /// Replay an offline subject stream and authenticate evidence without
    /// requiring disputed or expired sources to agree.
    pub fn audit_subject(&self, subject: Id) -> Result<()> {
        let state = self.stream(subject).state()?;
        for record in state.records.values().flat_map(|s| s.values()) {
            ensure!(record.body.subject() == subject, "wrong directory stream");
            record.verify(if record.issuer.id == self.authority.id {
                self.authority
            } else {
                record.issuer
            })?;
        }
        for offer in state.offers.values() {
            Agreement::verify(offer, self.authority, offer.body.recipient)?;
        }
        for decision in state.decisions.values() {
            decision.verify(decision.agreement.issuer, self.authority)?;
        }
        Ok(())
    }
    /// Stop old reliance and reader lookups before a recovered directory serves.
    pub fn suspend_imports(&self, admin: &Wallet, subject: Id) -> Result<()> {
        self.authorize(admin)?;
        let state = self.stream(subject).state()?;
        for (&(collection, reader), &(allowed, _)) in &state.readers {
            if allowed {
                self.permit_lookup(
                    admin,
                    Id::new()?,
                    protocol::resources::Collection {
                        subject,
                        collection,
                    },
                    reader,
                    false,
                )?;
            }
        }
        for (collection, sources) in &state.records {
            for (&source, record) in sources.iter().filter(|(id, _)| **id != admin.id()) {
                if let Some(d) = state.decisions.get(&(source, *collection)) {
                    self.consider(admin, d.agreement.issuer, d.agreement.clone(), true)?;
                } else {
                    self.withdraw(
                        admin,
                        record.issuer,
                        subject,
                        *collection,
                        record.body.revision(),
                    )?;
                }
            }
        }
        Ok(())
    }
}
