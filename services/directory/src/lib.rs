//! One stream per subject orders recognition of a key and placement of its collections.
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement, Wallet};
pub use protocol::resolution::{
    Assignment, ChangeProof, KeyChange, Locator, Lookup, LookupPermission, MAX_SERVICES,
    Registration, Resolution, ServiceRegistration,
};
use protocol::resources::transfer::Handoff;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use store::{Aggregate, Stream};

mod federation;
#[cfg(test)]
mod resource_trial;
pub use protocol::federation::Recognition;
use protocol::federation::{Agreement, Decision};

#[derive(Serialize, Deserialize)]
enum Evidence {
    Registration(Signed<Registration>),
    /// A lab operator verified the participant's original signed service offer.
    ServiceOffer(Address),
}

#[derive(Serialize, Deserialize)]
enum Event {
    Disclosed(Assignment),
    Offered(Box<Signed<Agreement>>),
    Considered(Box<Decision>),
    Enrolled {
        key: Signed<Recognition>,
        placement: Option<Box<Signed<Recognition>>>,
        recovery: Credential,
        evidence: Box<Evidence>,
    },
    Service(Signed<ServiceRegistration>),
    Changed {
        key: Signed<Recognition>,
        proof: Box<ChangeProof>,
    },
    Assigned(Signed<Recognition>),
    Switched {
        record: Signed<Recognition>,
        evidence: Box<Handoff>,
    },
    Visibility {
        collection: Id,
        reader: Id,
        allowed: bool,
    },
    Recognized(Signed<Recognition>),
    Withdrawn {
        source: Id,
        collection: Option<Id>,
    },
}

#[derive(Default)]
struct State {
    public: BTreeMap<Id, Assignment>,
    service_revision: u64,
    services: BTreeMap<String, Signed<ServiceRegistration>>,
    withdrawals: BTreeMap<String, Signed<ServiceRegistration>>,
    offers: BTreeMap<(Id, Option<Id>), Signed<Agreement>>,
    decisions: BTreeMap<(Id, Option<Id>), Decision>,
    recovery: Option<Credential>,
    readers: BTreeMap<(Id, Id), (bool, u64)>,
    // None selects the signing credential. Each collection has a separate set of sources.
    records: BTreeMap<Option<Id>, BTreeMap<Id, Signed<Recognition>>>,
}

impl State {
    fn visibility(&self, collection: Id, reader: Id) -> (bool, u64) {
        self.readers
            .get(&(collection, reader))
            .copied()
            .unwrap_or_default()
    }

    fn insert(&mut self, record: &Signed<Recognition>) {
        self.records
            .entry(record.body.collection())
            .or_default()
            .insert(record.issuer.id, record.clone());
    }

    fn get(&self, issuer: Id, collection: Option<Id>) -> Option<&Signed<Recognition>> {
        self.records.get(&collection)?.get(&issuer)
    }

    /// Prefer the local revision when peers agree on the value. Otherwise use
    /// the first recognized source in GUID order. Revisions belong to their issuer.
    fn select(&self, authority: Credential, collection: Option<Id>) -> Result<&Recognition> {
        let now = federation::now()?;
        let sources = self
            .records
            .get(&collection)
            .into_iter()
            .flat_map(|s| s.values())
            .filter(|r| self.active(r.issuer.id, collection, now));
        let chosen = self
            .get(authority.id, collection)
            .or_else(|| sources.clone().next())
            .with_context(|| {
                if collection.is_none() {
                    "identity outside this directory's recognition"
                } else {
                    "unknown collection assignment"
                }
            })?;
        for record in sources {
            let pin = if record.issuer.id == authority.id {
                authority
            } else {
                record.issuer
            };
            record.verify(pin)?;
            match (&chosen.body, &record.body) {
                (
                    Recognition::Key { credential: a, .. },
                    Recognition::Key { credential: b, .. },
                ) => ensure!(a == b, "conflicting recognized keys"),
                (
                    Recognition::Placement { assignment: a, .. },
                    Recognition::Placement { assignment: b, .. },
                ) => ensure!(a.locator == b.locator, "conflicting collection assignments"),
                _ => anyhow::bail!("inconsistent directory record"),
            }
        }
        Ok(&chosen.body)
    }

    fn key(&self, authority: Credential) -> Result<(Credential, u64)> {
        let Recognition::Key {
            credential,
            revision,
        } = self.select(authority, None)?
        else {
            anyhow::bail!("missing key")
        };
        Ok((*credential, *revision))
    }

    fn assignment(&self, authority: Credential, collection: Id) -> Result<Assignment> {
        let Recognition::Placement { assignment, .. } = self.select(authority, Some(collection))?
        else {
            anyhow::bail!("missing assignment")
        };
        Ok(assignment.clone())
    }
}

impl Aggregate for State {
    type Event = Event;
    fn apply(&mut self, event: &Event) {
        match event {
            Event::Disclosed(route) => {
                self.public.insert(route.collection, route.clone());
            }
            Event::Offered(agreement) => {
                let terms = &agreement.body;
                self.offers
                    .insert((terms.recipient.id, terms.collection), *agreement.clone());
            }
            Event::Considered(decision) => {
                let agreement = &decision.agreement;
                let key = (agreement.issuer.id, agreement.body.collection);
                if decision.receipt.body.relied {
                    if let Some(record) = &agreement.body.record {
                        self.insert(record);
                    }
                } else if let Some(records) = self.records.get_mut(&key.1) {
                    records.remove(&key.0);
                }
                self.decisions.insert(key, *decision.clone());
            }
            Event::Enrolled {
                key,
                placement,
                recovery,
                ..
            } => {
                self.recovery = Some(*recovery);
                self.insert(key);
                if let Some(placement) = placement {
                    self.insert(placement);
                }
            }
            Event::Service(record) => {
                self.service_revision = record.body.revision;
                if record.body.methods.is_empty() {
                    self.services.remove(&record.body.profile);
                    self.withdrawals
                        .insert(record.body.profile.clone(), record.clone());
                } else {
                    self.withdrawals.remove(&record.body.profile);
                    self.services
                        .insert(record.body.profile.clone(), record.clone());
                }
            }
            Event::Visibility {
                collection,
                reader,
                allowed,
            } => {
                let decision = self.readers.entry((*collection, *reader)).or_default();
                *decision = (*allowed, decision.1 + 1);
            }
            Event::Changed { key, .. } => {
                self.services.clear();
                self.withdrawals.clear();
                self.insert(key);
            }
            Event::Assigned(record)
            | Event::Switched { record, .. }
            | Event::Recognized(record) => self.insert(record),
            Event::Withdrawn { source, collection } => {
                if let Some(records) = self.records.get_mut(collection) {
                    records.remove(source);
                }
            }
        }
    }
}

#[derive(Clone)]
pub struct Directory {
    pub authority: Credential,
    root: PathBuf,
    #[cfg(test)]
    resources: Option<std::sync::Arc<Wallet>>,
}

impl Directory {
    pub fn attach(root: &Path, anchor: Credential) -> Self {
        Self {
            authority: anchor,
            #[cfg(test)]
            resources: None,
            root: root.join(anchor.id.to_string()).join("irs"),
        }
    }

    #[cfg(test)]
    fn stream(&self, subject: Id) -> resource_trial::Subject<'_> {
        resource_trial::Subject(self, subject)
    }

    #[cfg(not(test))]
    fn stream(&self, subject: Id) -> Stream<State> {
        Stream::new(self.root.join(subject.to_string()))
    }

    fn authorize(&self, admin: &Wallet) -> Result<()> {
        ensure!(
            admin.credential() == self.authority,
            "directory authority required"
        );
        Ok(())
    }

    pub fn register(
        &self,
        admin: &Wallet,
        proof: Signed<Registration>,
        locator: impl Into<Option<Locator>>,
    ) -> Result<Vec<Signed<Recognition>>> {
        proof.verify(proof.issuer)?;
        ensure!(
            proof.body.network == self.authority.id,
            "wrong registration network"
        );
        self.enroll(
            admin,
            proof.issuer,
            proof.body.recovery,
            Evidence::Registration(proof),
            locator.into(),
        )
    }

    /// Check a retry before resuming operator-approved circuit provisioning.
    /// An imported recognition alone cannot establish local enrollment.
    pub fn registered(&self, proof: &Signed<Registration>) -> Result<bool> {
        proof.verify(proof.issuer)?;
        ensure!(
            proof.body.network == self.authority.id,
            "wrong registration network"
        );
        let state = self.stream(proof.issuer.id).state()?;
        let Some(recovery) = state.recovery else {
            return Ok(false);
        };
        ensure!(
            recovery == proof.body.recovery && state.key(self.authority)?.0 == proof.issuer,
            "conflicting enrollment"
        );
        Ok(true)
    }

    pub fn enroll_household<T: Statement>(
        &self,
        admin: &Wallet,
        offer: &Signed<T>,
    ) -> Result<Vec<Signed<Recognition>>> {
        ensure!(
            T::SCHEMA == "swarm/provider-offer/1",
            "expected a storage provider offer"
        );
        offer.verify(offer.issuer)?;
        self.enroll(
            admin,
            offer.issuer,
            self.authority,
            Evidence::ServiceOffer(offer.reference()?),
            None,
        )
    }

    fn enroll(
        &self,
        admin: &Wallet,
        credential: Credential,
        recovery: Credential,
        evidence: Evidence,
        locator: Option<Locator>,
    ) -> Result<Vec<Signed<Recognition>>> {
        self.authorize(admin)?;
        ensure!(
            locator
                .as_ref()
                .is_none_or(|l| (1..=1024).contains(&l.access_point.len())),
            "invalid access point length"
        );
        let subject = credential.id;
        self.stream(subject).decide(|state, _| {
            ensure!(state.recovery.is_none(), "already enrolled");
            let key = admin.sign(Recognition::Key {
                credential,
                revision: 1,
            })?;
            // The public descriptor collection uses its subject's GUID.
            let placement = locator
                .map(|locator| {
                    admin.sign(Recognition::Placement {
                        subject,
                        assignment: Assignment {
                            collection: subject,
                            locator,
                            revision: 1,
                        },
                    })
                })
                .transpose()?;
            let mut records = vec![key.clone()];
            records.extend(placement.iter().cloned());
            Ok((
                Some(Event::Enrolled {
                    key,
                    placement: placement.map(Box::new),
                    recovery,
                    evidence: Box::new(evidence),
                }),
                records,
            ))
        })
    }

    /// The signature authorizes exactly one profile change at the next
    /// service revision. No operator or storage key can sign for the subject.
    pub fn register_service(
        &self,
        admin: &Wallet,
        record: Signed<ServiceRegistration>,
    ) -> Result<Address> {
        self.authorize(admin)?;
        let subject = record.body.subject;
        self.stream(subject).decide(|state, _| {
            let (key, revision) = state.key(self.authority)?;
            ServiceRegistration::verify(&record, admin.id(), key, revision)?;
            let digest = record.reference()?;
            let old = state.services.get(&record.body.profile);
            if state.withdrawals.get(&record.body.profile) == Some(&record) || old == Some(&record)
            {
                return Ok((None, digest));
            }
            ensure!(
                state.service_revision.checked_add(1) == Some(record.body.revision),
                "service revision conflict"
            );
            if record.body.methods.is_empty() {
                ensure!(old.is_some(), "unknown service profile");
            } else {
                ensure!(
                    old.is_some() || state.services.len() < MAX_SERVICES,
                    "too many services"
                );
            }
            Ok((Some(Event::Service(record)), digest))
        })
    }

    pub fn change(&self, admin: &Wallet, proof: ChangeProof) -> Result<Signed<Recognition>> {
        self.authorize(admin)?;
        let subject = proof.possession.body.previous.id;
        self.stream(subject).decide(|state, _| {
            let recovery = state
                .recovery
                .context("only the enrolling directory can change this key")?;
            let (current, revision) = state.key(self.authority)?;
            let credential = proof.verify(admin.id(), current, revision, recovery)?;
            let revision = revision
                .checked_add(1)
                .context("credential revision exhausted")?;
            let key = admin.sign(Recognition::Key {
                credential,
                revision,
            })?;
            Ok((
                Some(Event::Changed {
                    key: key.clone(),
                    proof: Box::new(proof),
                }),
                key,
            ))
        })
    }

    pub fn assign(
        &self,
        admin: &Wallet,
        subject: Id,
        collection: Id,
        expected: u64,
        locator: Locator,
    ) -> Result<Signed<Recognition>> {
        self.authorize(admin)?;
        ensure!(
            (1..=1024).contains(&locator.access_point.len()),
            "invalid access point length"
        );
        self.stream(subject).decide(|state, _| {
            state.key(self.authority)?;
            let current = state
                .get(admin.id(), Some(collection))
                .map_or(0, |r| r.body.revision());
            ensure!(expected == current, "directory reassignment conflict");
            ensure!(
                current == 0
                    && state
                        .records
                        .get(&Some(collection))
                        .is_none_or(|r| r.is_empty()),
                "existing assignment requires a verified handoff"
            );
            let revision = current
                .checked_add(1)
                .context("assignment revision exhausted")?;
            let record = admin.sign(Recognition::Placement {
                subject,
                assignment: Assignment {
                    collection,
                    locator,
                    revision,
                },
            })?;
            Ok((Some(Event::Assigned(record.clone())), record))
        })
    }

    /// The current assignment must match the source's exact signed cutoff.
    pub fn switch(&self, admin: &Wallet, evidence: Handoff) -> Result<Signed<Recognition>> {
        self.authorize(admin)?;
        let list = evidence.checkpoint.body.collection;
        let source = &evidence.checkpoint.body.source;
        let locator = evidence.destination(self.authority, source)?.clone();
        ensure!(
            self.credential(locator.ids.id)? == locator.ids,
            "unrecognized replacement"
        );
        let revision = source
            .revision
            .checked_add(1)
            .context("assignment revision exhausted")?;
        self.stream(list.subject).decide(|state, _| {
            state.key(self.authority)?;
            let current = state.assignment(self.authority, list.collection)?;
            ensure!(
                current == evidence.checkpoint.body.source
                    && state
                        .get(admin.id(), Some(list.collection))
                        .is_some_and(|r| r.body.revision() == current.revision),
                "directory reassignment conflict"
            );
            let record = admin.sign(Recognition::Placement {
                subject: list.subject,
                assignment: Assignment {
                    collection: list.collection,
                    locator,
                    revision,
                },
            })?;
            Ok((
                Some(Event::Switched {
                    record: record.clone(),
                    evidence: Box::new(evidence),
                }),
                record,
            ))
        })
    }

    pub fn recognize(
        &self,
        admin: &Wallet,
        peer: Credential,
        record: Signed<Recognition>,
    ) -> Result<()> {
        self.authorize(admin)?;
        ensure!(peer.id != admin.id(), "expected a different network");
        record.verify(peer)?;
        ensure!(record.body.revision() > 0, "invalid peer revision");
        self.stream(record.body.subject()).decide(|state, _| {
            ensure!(
                !state
                    .decisions
                    .contains_key(&(peer.id, record.body.collection())),
                "use scoped federation"
            );
            if let Some(old) = state.get(peer.id, record.body.collection()) {
                if old == &record {
                    return Ok((None, ()));
                }
                ensure!(
                    old.body.revision() < record.body.revision(),
                    "stale or contradictory peer record"
                );
            }
            Ok((Some(Event::Recognized(record)), ()))
        })
    }

    pub fn withdraw(
        &self,
        admin: &Wallet,
        source: Id,
        subject: Id,
        collection: Option<Id>,
    ) -> Result<()> {
        self.authorize(admin)?;
        ensure!(source != admin.id(), "expected a peer");
        self.stream(subject).decide(|state, _| {
            ensure!(
                !state.decisions.contains_key(&(source, collection)),
                "use scoped federation"
            );
            ensure!(
                state.get(source, collection).is_some(),
                "unknown peer record"
            );
            Ok((Some(Event::Withdrawn { source, collection }), ()))
        })
    }

    pub fn local_record(&self, subject: Id, collection: Option<Id>) -> Result<Signed<Recognition>> {
        let state = self.stream(subject).state()?;
        let record = state
            .get(self.authority.id, collection)
            .context("no local directory record")?;
        record.verify(self.authority)?;
        Ok(record.clone())
    }

    pub fn credential(&self, subject: Id) -> Result<Credential> {
        Ok(self.stream(subject).state()?.key(self.authority)?.0)
    }

    pub fn placement(&self, subject: Id, collection: Id) -> Result<Assignment> {
        let state = self.stream(subject).state()?;
        state.key(self.authority)?;
        state.assignment(self.authority, collection)
    }

    /// Operator approval concerns only the locator. The IDS decides every data operation.
    pub fn permit_lookup(
        &self,
        admin: &Wallet,
        collection: protocol::resources::Collection,
        reader: Id,
        allowed: bool,
    ) -> Result<Signed<LookupPermission>> {
        self.authorize(admin)?;
        let revision = self.stream(collection.subject).decide(|state, _| {
            let collection = collection.collection;
            ensure!(
                state.records.contains_key(&Some(collection)),
                "unknown collection assignment"
            );
            let (prior, revision) = state.visibility(collection, reader);
            let changed = prior != allowed;
            Ok((
                changed.then_some(Event::Visibility {
                    collection,
                    reader,
                    allowed,
                }),
                revision + u64::from(changed),
            ))
        })?;
        admin.sign(LookupPermission {
            collection,
            reader,
            allowed,
            revision,
        })
    }

    /// Operator access to the local records.
    pub fn answer(&self, admin: &Wallet, lookup: &Lookup) -> Result<Signed<Resolution>> {
        self.answer_for(admin, self.authority, lookup)
    }

    /// The circuit supplies the caller. Decide visibility and both revisions
    /// against one subject snapshot, before disclosing a private assignment.
    pub fn answer_for(
        &self,
        admin: &Wallet,
        caller: Credential,
        lookup: &Lookup,
    ) -> Result<Signed<Resolution>> {
        self.authorize(admin)?;
        let state = self.stream(lookup.subject).state()?;
        let (credential, credential_revision) = state.key(self.authority)?;
        if let Some(id) = lookup.collection
            && id != lookup.subject
            && caller != self.authority
            && caller != credential
            && !state.visibility(id, caller.id).0
        {
            ensure!(
                state
                    .assignment(self.authority, id)
                    .is_ok_and(|a| a.locator.ids == caller),
                "private assignment"
            );
        }
        let assignment = lookup
            .collection
            .map(|id| state.assignment(self.authority, id))
            .transpose()?;
        admin.sign(Resolution {
            request: lookup.reference()?,
            credential,
            credential_revision,
            assignment,
            service_revision: if lookup.collection.is_none() {
                state.service_revision
            } else {
                0
            },
            services: if lookup.collection.is_none() {
                state
                    .services
                    .into_values()
                    .filter(|r| {
                        r.issuer == credential && r.body.credential_revision == credential_revision
                    })
                    .collect()
            } else {
                vec![]
            },
        })
    }
}

impl Directory {
    pub fn assignments(
        &self,
        admin: &Wallet,
        caller: Credential,
        request: &protocol::resolution::ListAssignments,
    ) -> Result<Signed<protocol::resolution::Assignments>> {
        use protocol::resolution::{ASSIGNMENT_PAGE, Assignments, Placement};
        self.authorize(admin)?;
        ensure!(caller.id == request.subject, "owner required");
        let state = self.stream(caller.id).state()?;
        ensure!(state.key(self.authority)?.0 == caller, "owner required");
        let now = federation::now()?;
        let mut ids = state
            .records
            .iter()
            .filter(|(id, sources)| {
                sources
                    .keys()
                    .any(|source| state.active(*source, **id, now))
            })
            .filter_map(|(id, _)| *id)
            .filter(|id| request.after.is_none_or(|a| *id > a));
        let entries: Vec<_> = ids
            .by_ref()
            .take(ASSIGNMENT_PAGE)
            .map(|id| match state.assignment(self.authority, id) {
                Ok(a) => Placement::Assigned(a),
                Err(_) => Placement::Unresolved(id),
            })
            .collect();
        let next = ids.next().and_then(|_| entries.last().map(Placement::id));
        admin.sign(Assignments {
            request: request.reference()?,
            owner: caller,
            entries,
            next,
        })
    }
}

use protocol::public::{Disclosure, Recognition as Observation, WINDOW};

impl Directory {
    /// An authenticated owner clears one exact, locally issued assignment for
    /// public use. A later move requires a new disclosure.
    pub fn disclose(
        &self,
        admin: &Wallet,
        caller: Credential,
        request: Disclosure,
    ) -> Result<Signed<Observation>> {
        self.authorize(admin)?;
        let c = request.collection;
        ensure!(
            c.subject == caller.id && c.collection != c.subject,
            "only the owner can disclose a named placement"
        );
        self.stream(c.subject).decide(|state, _| {
            ensure!(
                state.key(self.authority)?.0 == caller
                    && state.get(admin.id(), None).is_some()
                    && state.get(admin.id(), Some(c.collection)).is_some(),
                "local owner and placement required"
            );
            let assignment = state.assignment(self.authority, c.collection)?;
            ensure!(
                assignment == request.assignment,
                "placement changed before disclosure"
            );
            Ok((
                (state.public.get(&c.collection) != Some(&assignment))
                    .then_some(Event::Disclosed(assignment)),
                (),
            ))
        })?;
        self.observe(
            admin,
            &Lookup {
                subject: c.subject,
                collection: Some(c.collection),
                nonce: request.challenge,
            },
        )
    }

    pub fn observe(&self, admin: &Wallet, lookup: &Lookup) -> Result<Signed<Observation>> {
        self.authorize(admin)?;
        let state = self.stream(lookup.subject).state()?;
        ensure!(
            state.get(admin.id(), None).is_some(),
            "only locally issued recognition is public"
        );
        let (credential, revision) = state.key(self.authority)?;
        let assignment = lookup
            .collection
            .map(|id| -> Result<_> {
                let current = state.assignment(self.authority, id)?;
                ensure!(
                    state.get(admin.id(), Some(id)).is_some()
                        && state.public.get(&id) == Some(&current),
                    "private placement"
                );
                Ok(current)
            })
            .transpose()?;
        let observed = federation::now()?;
        admin.sign(Observation {
            network: admin.id(),
            credential,
            revision,
            assignment,
            observed,
            expires: observed + WINDOW,
            challenge: lookup.nonce,
        })
    }
}
