//! Subject-local evidence is private to the operator. It never enters resolution.
//! A stop preserves the revision high-water mark.
use super::*;
use protocol::federation::{Receipt, Terms};
pub(super) fn now() -> Result<u64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs())
}
impl State {
    pub(super) fn active(&self, source: Credential, collection: Option<Id>, at: u64) -> bool {
        self.decisions
            .get(&(source.storage_key(), collection))
            .is_none_or(|d| d.receipt.body.relied && d.agreement.body.through >= at)
    }
}

impl Directory {
    /// Inspect current peer evidence under its own authority. There is no
    /// public lookup, circuit authentication or placement path to this API.
    pub fn peer_evidence(
        &self,
        admin: &Wallet,
        peer: Credential,
        subject: Id,
        collection: Option<Id>,
    ) -> Result<Signed<Recognition>> {
        self.authorize(admin)?;
        ensure!(
            self.peer_authority(admin, peer.id)? == Some(peer),
            "unrecognized peer authority"
        );
        let state = self.stream(subject).state()?;
        ensure!(state.active(peer, collection, now()?), "inactive agreement");
        let record = state.get(peer, collection).context("no evidence")?;
        record.verify(peer)?;
        Ok(record.clone())
    }
    /// The console must display the exact record even when a previous
    /// response was lost and the subject has since rotated.
    pub fn preview_offer(
        &self,
        admin: &Wallet,
        terms: &Terms,
    ) -> Result<Option<Signed<Recognition>>> {
        self.authorize(admin)?;
        let state = self.stream(terms.subject).state()?;
        if let Some(old) = state
            .offers
            .get(&(terms.recipient.storage_key(), terms.collection))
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
        self.decide_peer(admin, terms.recipient, terms.subject, |state| {
            let prior = state
                .offers
                .get(&(terms.recipient.storage_key(), terms.collection));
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
                    .get(admin.credential(), terms.collection)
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
        let decide = |state: &State| {
            if let Some(prior) = state
                .reliance_receipts
                .get(&(receipt.body.agreement, relied))
            {
                return Ok((None, prior.clone()));
            }
            let key = (peer.storage_key(), terms.collection);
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
                    !stop && state.get(peer, terms.collection).is_none(),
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
        };
        if stop {
            // A local stop can close archived decisions during recovery.
            self.stream(terms.subject).decide(|state, _| decide(state))
        } else {
            self.decide_peer(admin, peer, terms.subject, decide)
        }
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
        for proof in state.sponsorships.values() {
            ensure!(proof.body.subject == subject, "wrong sponsor stream");
            proof.verify(self.authority)?;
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
            for (&source, record) in sources
                .iter()
                .filter(|(_, record)| record.issuer != self.authority)
            {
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

impl Directory {
    /// A visit refers to the original enrollment even after a local key
    /// rotation. Only the current credential may be used for admission.
    pub fn visitor_enrolled(&self, application: &Signed<Registration>) -> Result<bool> {
        application.verify(application.issuer)?;
        ensure!(
            application.body.network == self.authority.id
                && application.body.recovery == self.authority,
            "wrong visitor application"
        );
        let state = self.stream(application.issuer.id).state()?;
        state.require_active()?;
        let Some(enrollment) = &state.enrollment else {
            return Ok(false);
        };
        enrollment.key.verify(self.authority)?;
        ensure!(
            matches!(&enrollment.evidence, Evidence::Registration(proof) if proof == application),
            "conflicting visitor enrollment"
        );
        Ok(true)
    }

    /// The source operator approves the exact application commitment,
    /// destination, subject, purpose, revision and deadline.
    pub fn sponsor(&self, admin: &Wallet, terms: Sponsorship) -> Result<Signed<Sponsorship>> {
        self.authorize(admin)?;
        ensure!(
            terms.destination.id != self.authority.id,
            "expected a destination"
        );
        self.decide_peer(admin, terms.destination, terms.subject, |state| {
            let key = (terms.destination.storage_key(), terms.purpose);
            if let Some(previous) = state.sponsorships.get(&key) {
                previous.verify(self.authority)?;
                if previous.body == terms {
                    return Ok((None, previous.clone()));
                }
                ensure!(
                    !previous.body.withdraw
                        && previous.body.revision.checked_add(1) == Some(terms.revision)
                        && previous.body.application == terms.application,
                    "stale or different sponsorship"
                );
            } else {
                ensure!(
                    terms.revision == 1 && !terms.withdraw,
                    "missing initial offer"
                );
            }
            if !terms.withdraw {
                state.require_active()?;
                state.key(self.authority)?;
                ensure!(now()? <= terms.through, "expired sponsorship");
            }
            let signed = admin.sign(terms)?;
            Ok((Some(Event::Sponsored(Box::new(signed.clone()))), signed))
        })
    }
}
