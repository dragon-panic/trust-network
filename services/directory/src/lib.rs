//! One stream per subject orders recognition of a key and placement of its collections.
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement, Wallet};
pub use protocol::resolution::{
    Assignment, ChangeProof, KeyChange, Locator, Lookup, LookupPermission, MAX_SERVICES,
    Participation, Registration, Resolution, ServiceRegistration, SubjectStatus,
};
use protocol::{
    contributions::transfer::Handoff as ContributionHandoff, resources::transfer::Handoff,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use store::{Aggregate, Stream};

mod federation;
mod history;
mod peers;
#[cfg(test)]
mod resource_trial;
#[cfg(test)]
mod retries;
mod status;
pub use protocol::federation::Recognition;
use protocol::federation::{Agreement, Decision, Sponsorship};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
enum Evidence {
    Registration(Signed<Registration>),
    /// A lab operator verified the participant's original signed service offer.
    ServiceOffer(Address),
}

#[derive(Clone, Serialize, Deserialize)]
struct Enrollment {
    key: Signed<Recognition>,
    placement: Option<Signed<Recognition>>,
    recovery: Credential,
    evidence: Evidence,
}

impl Enrollment {
    fn records(&self) -> Vec<Signed<Recognition>> {
        std::iter::once(&self.key)
            .chain(&self.placement)
            .cloned()
            .collect()
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Switch {
    record: Signed<Recognition>,
    evidence: Transfer,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
enum Transfer {
    Complete(Handoff),
    Contributions(ContributionHandoff),
}

impl Transfer {
    fn source(&self) -> &Assignment {
        match self {
            Self::Complete(h) => &h.checkpoint.body.source,
            Self::Contributions(h) => &h.checkpoint.body.source,
        }
    }

    fn verify(&self, network: Credential) -> Result<(protocol::resources::Collection, &Locator)> {
        Ok(match self {
            Self::Complete(h) => (
                h.checkpoint.body.collection,
                h.destination(network, self.source())?,
            ),
            Self::Contributions(h) => (
                h.checkpoint.body.collection,
                h.destination(network.id, self.source())?,
            ),
        })
    }
}

struct PeerImport {
    record: Signed<Recognition>,
    withdrawn: bool,
}

#[derive(Serialize, Deserialize)]
enum Event {
    Status(Signed<SubjectStatus>),
    Disclosed(Assignment),
    Sponsored(Box<Signed<Sponsorship>>),
    Offered(Box<Signed<Agreement>>),
    Considered(Box<Decision>),
    Enrolled(Box<Enrollment>),
    Service(Signed<ServiceRegistration>),
    Changed {
        key: Signed<Recognition>,
        proof: Box<ChangeProof>,
    },
    Assigned(Signed<Recognition>),
    Switched(Box<Switch>),
    VisibilityDecided(Signed<LookupPermission>),
    Recognized(Signed<Recognition>),
    Withdrawn {
        source: Credential,
        collection: Option<Id>,
    },
}

#[derive(Default)]
struct State {
    statuses: Vec<Signed<SubjectStatus>>,
    public: BTreeMap<Id, Assignment>,
    service_revision: u64,
    services: BTreeMap<String, u64>,
    service_decisions: BTreeMap<u64, Signed<ServiceRegistration>>,
    sponsorships: BTreeMap<(Address, Address), Signed<Sponsorship>>,
    offers: BTreeMap<(Address, Option<Id>), Signed<Agreement>>,
    decisions: BTreeMap<(Address, Option<Id>), Decision>,
    reliance_receipts: BTreeMap<(Address, bool), Signed<protocol::federation::Receipt>>,
    imports: BTreeMap<(Address, Option<Id>), BTreeMap<u64, PeerImport>>,
    enrollment: Option<Box<Enrollment>>,
    changes: Vec<ChangeProof>,
    initial: BTreeMap<Id, Signed<Recognition>>,
    switches: BTreeMap<(Id, u64), Box<Switch>>,
    visibility_decisions: BTreeMap<Id, Signed<LookupPermission>>,
    readers: BTreeMap<(Id, Id), (bool, u64)>,
    // None selects the signing credential. Each collection has a separate set of sources.
    records: BTreeMap<Option<Id>, BTreeMap<Address, Signed<Recognition>>>,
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
            .insert(record.issuer.storage_key(), record.clone());
    }

    fn get(&self, issuer: Credential, collection: Option<Id>) -> Option<&Signed<Recognition>> {
        self.records.get(&collection)?.get(&issuer.storage_key())
    }

    // An evidence file can never supply or veto a destination key or placement.
    fn select(&self, authority: Credential, collection: Option<Id>) -> Result<&Recognition> {
        let chosen = self.get(authority, collection).with_context(|| {
            if collection.is_none() {
                "identity outside this directory's recognition"
            } else {
                "unknown collection assignment"
            }
        })?;
        chosen.verify(authority)?;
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
    fn validate_event(&self, event: &Event) -> Result<()> {
        if let Event::Status(receipt) = event {
            let enrollment = self
                .enrollment
                .as_ref()
                .context("local enrollment required")?;
            receipt.verify(enrollment.key.issuer)?;
            ensure!(
                enrollment.key.body.subject() == receipt.body.subject,
                "wrong status subject"
            );
            self.check_transition(receipt.body)?;
        }
        Ok(())
    }

    fn apply(&mut self, event: &Event) {
        match event {
            Event::Status(receipt) => self.statuses.push(receipt.clone()),
            Event::Disclosed(route) => {
                self.public.insert(route.collection, route.clone());
            }
            Event::Sponsored(proof) => {
                self.sponsorships.insert(
                    (proof.body.destination.storage_key(), proof.body.purpose),
                    *proof.clone(),
                );
            }
            Event::Offered(agreement) => {
                let terms = &agreement.body;
                self.offers.insert(
                    (terms.recipient.storage_key(), terms.collection),
                    *agreement.clone(),
                );
            }
            Event::Considered(decision) => {
                let agreement = &decision.agreement;
                let key = (agreement.issuer.storage_key(), agreement.body.collection);
                if decision.receipt.body.relied {
                    if let Some(record) = &agreement.body.record {
                        self.insert(record);
                    }
                } else if let Some(records) = self.records.get_mut(&key.1) {
                    records.remove(&key.0);
                }
                let receipt = &decision.receipt;
                self.reliance_receipts.insert(
                    (receipt.body.agreement, receipt.body.relied),
                    receipt.clone(),
                );
                self.decisions.insert(key, *decision.clone());
            }
            Event::Enrolled(enrollment) => {
                self.enrollment = Some(enrollment.clone());
                self.insert(&enrollment.key);
                if let Some(placement) = &enrollment.placement {
                    self.insert(placement);
                }
            }
            Event::Service(record) => {
                self.service_revision = record.body.revision;
                self.service_decisions
                    .insert(record.body.revision, record.clone());
                if record.body.methods.is_empty() {
                    self.services.remove(&record.body.profile);
                } else {
                    self.services
                        .insert(record.body.profile.clone(), record.body.revision);
                }
            }
            Event::VisibilityDecided(receipt) => {
                let d = &receipt.body;
                self.readers
                    .insert((d.collection.collection, d.reader), (d.allowed, d.revision));
                self.visibility_decisions
                    .insert(d.operation, receipt.clone());
            }
            Event::Changed { key, proof } => {
                if self.changes.len() < protocol::resolution::MAX_KEY_CHANGES {
                    self.changes.push(*proof.clone());
                }
                self.services.clear();
                self.insert(key);
            }
            Event::Assigned(record) => {
                if let Recognition::Placement { assignment, .. } = &record.body {
                    self.initial.insert(assignment.collection, record.clone());
                }
                self.insert(record);
            }
            Event::Switched(change) => {
                let source = change.evidence.source();
                self.switches
                    .insert((source.collection, source.revision), change.clone());
                self.insert(&change.record);
            }
            Event::Recognized(record) => {
                self.imports
                    .entry((record.issuer.storage_key(), record.body.collection()))
                    .or_default()
                    .insert(
                        record.body.revision(),
                        PeerImport {
                            record: record.clone(),
                            withdrawn: false,
                        },
                    );
                self.insert(record);
            }
            Event::Withdrawn { source, collection } => {
                // The event removes exactly the revision active at this
                // position in the subject stream, including on replay.
                if let Some(record) = self
                    .records
                    .get_mut(collection)
                    .and_then(|r| r.remove(&source.storage_key()))
                    && let Some(import) = self
                        .imports
                        .get_mut(&(source.storage_key(), *collection))
                        .and_then(|history| history.get_mut(&record.body.revision()))
                {
                    import.withdrawn = true;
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
        state.require_active()?;
        let Some(enrollment) = &state.enrollment else {
            return Ok(false);
        };
        ensure!(
            enrollment.recovery == proof.body.recovery
                && state.key(self.authority)?.0 == proof.issuer,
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
            state.require_active()?;
            if let Some(old) = &state.enrollment {
                let original = match &old.placement {
                    Some(p) => match &p.body {
                        Recognition::Placement { assignment, .. } => Some(&assignment.locator),
                        _ => anyhow::bail!("invalid enrollment placement"),
                    },
                    None => None,
                };
                ensure!(
                    state.key(self.authority)? == (credential, 1)
                        && old.evidence == evidence
                        && old.recovery == recovery
                        && original == locator.as_ref(),
                    "conflicting enrollment"
                );
                return Ok((None, old.records()));
            }
            ensure!(
                locator.is_none() || state.get(admin.credential(), Some(subject)).is_none(),
                "existing public assignment"
            );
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
            let enrollment = Enrollment {
                key,
                placement,
                recovery,
                evidence,
            };
            let records = enrollment.records();
            Ok((Some(Event::Enrolled(Box::new(enrollment))), records))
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
            state.require_active()?;
            let (key, revision) = state.key(self.authority)?;
            ServiceRegistration::verify(&record, admin.id(), key, revision)?;
            let digest = record.reference()?;
            if let Some(old) = state.service_decisions.get(&record.body.revision) {
                ensure!(old == &record, "service revision conflict");
                return Ok((None, digest));
            }
            ensure!(
                state.service_revision.checked_add(1) == Some(record.body.revision),
                "service revision conflict"
            );
            let active = state.services.contains_key(&record.body.profile);
            if record.body.methods.is_empty() {
                ensure!(active, "unknown service profile");
            } else {
                ensure!(
                    active || state.services.len() < MAX_SERVICES,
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
            state.require_active()?;
            let recovery = state
                .enrollment
                .as_ref()
                .context("only the enrolling directory can change this key")?
                .recovery;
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
            state.require_active()?;
            state.key(self.authority)?;
            ensure!(expected == 0, "directory reassignment conflict");
            if let Some(old) = state.initial.get(&collection) {
                ensure!(
                    matches!(&old.body, Recognition::Placement { assignment, .. } if assignment.locator == locator),
                    "directory reassignment conflict"
                );
                return Ok((None, old.clone()));
            }
            ensure!(
                state.get(admin.credential(), Some(collection)).is_none(),
                "existing assignment requires a verified handoff"
            );
            let record = admin.sign(Recognition::Placement {
                subject,
                assignment: Assignment {
                    collection,
                    locator,
                    revision: 1,
                },
            })?;
            Ok((Some(Event::Assigned(record.clone())), record))
        })
    }

    /// The current assignment must match the source's exact signed cutoff.
    pub fn switch(&self, admin: &Wallet, evidence: Handoff) -> Result<Signed<Recognition>> {
        self.reassign(admin, Transfer::Complete(evidence))
    }

    /// Both providers attest to the same final index of a contribution log.
    pub fn switch_contributions(
        &self,
        admin: &Wallet,
        evidence: ContributionHandoff,
    ) -> Result<Signed<Recognition>> {
        self.reassign(admin, Transfer::Contributions(evidence))
    }

    fn reassign(&self, admin: &Wallet, evidence: Transfer) -> Result<Signed<Recognition>> {
        self.authorize(admin)?;
        let (list, destination) = evidence.verify(self.authority)?;
        let locator = destination.clone();
        let source = evidence.source().clone();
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
            if let Some(old) = state.switches.get(&(list.collection, source.revision)) {
                ensure!(old.evidence == evidence, "directory reassignment conflict");
                return Ok((None, old.record.clone()));
            }
            ensure!(
                current == source
                    && state
                        .get(admin.credential(), Some(list.collection))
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
                Some(Event::Switched(Box::new(Switch {
                    record: record.clone(),
                    evidence,
                }))),
                record,
            ))
        })
    }

    /// Retain a peer assertion privately for operator review. It never enters resolution.
    pub fn recognize(
        &self,
        admin: &Wallet,
        peer: Credential,
        record: Signed<Recognition>,
    ) -> Result<()> {
        self.authorize(admin)?;
        ensure!(peer.id != admin.id(), "expected a different network");
        record.verify(peer)?;
        let revision = record.body.revision();
        ensure!(revision > 0, "invalid peer revision");
        let key = (peer.storage_key(), record.body.collection());
        self.decide_peer(admin, peer, record.body.subject(), |state| {
            ensure!(!state.decisions.contains_key(&key), "use scoped federation");
            if let Some(history) = state.imports.get(&key) {
                if let Some(old) = history.get(&revision) {
                    ensure!(old.record == record, "contradictory peer record");
                    return Ok((None, ()));
                }
                if let Some((last, _)) = history.last_key_value() {
                    ensure!(*last < revision, "stale peer record");
                }
            }
            Ok((Some(Event::Recognized(record)), ()))
        })
    }

    pub fn withdraw(
        &self,
        admin: &Wallet,
        peer: Credential,
        subject: Id,
        collection: Option<Id>,
        revision: u64,
    ) -> Result<()> {
        self.authorize(admin)?;
        let source = peer.storage_key();
        ensure!(peer.id != admin.id(), "expected a peer");
        self.stream(subject).decide(|state, _| {
            ensure!(
                !state.decisions.contains_key(&(source, collection)),
                "use scoped federation"
            );
            let import = state
                .imports
                .get(&(source, collection))
                .and_then(|history| history.get(&revision))
                .context("unknown peer record")?;
            ensure!(import.record.issuer == peer, "peer pin changed");
            if import.withdrawn {
                return Ok((None, ()));
            }
            ensure!(
                state.get(peer, collection) == Some(&import.record),
                "peer revision changed"
            );
            Ok((
                Some(Event::Withdrawn {
                    source: peer,
                    collection,
                }),
                (),
            ))
        })
    }

    pub fn local_record(&self, subject: Id, collection: Option<Id>) -> Result<Signed<Recognition>> {
        let state = self.stream(subject).state()?;
        let record = state
            .get(self.authority, collection)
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
        operation: Id,
        collection: protocol::resources::Collection,
        reader: Id,
        allowed: bool,
    ) -> Result<Signed<LookupPermission>> {
        self.authorize(admin)?;
        self.stream(collection.subject).decide(|state, _| {
            if let Some(receipt) = state.visibility_decisions.get(&operation) {
                let d = &receipt.body;
                ensure!(
                    (d.collection, d.reader, d.allowed) == (collection, reader, allowed),
                    "lookup permission conflict"
                );
                return Ok((None, receipt.clone()));
            }
            ensure!(
                state
                    .get(admin.credential(), Some(collection.collection))
                    .is_some(),
                "unknown collection assignment"
            );
            let (prior, revision) = state.visibility(collection.collection, reader);
            let receipt = admin.sign(LookupPermission {
                operation,
                collection,
                reader,
                allowed,
                revision: revision + u64::from(prior != allowed),
            })?;
            Ok((Some(Event::VisibilityDecided(receipt.clone())), receipt))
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
                    .map(|revision| &state.service_decisions[&revision])
                    .filter(|r| {
                        r.issuer == credential && r.body.credential_revision == credential_revision
                    })
                    .cloned()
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
        let mut ids = state
            .records
            .iter()
            .filter(|(_, sources)| sources.contains_key(&self.authority.storage_key()))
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
                    && state.get(admin.credential(), None).is_some()
                    && state.get(admin.credential(), Some(c.collection)).is_some(),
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
            state.get(admin.credential(), None).is_some(),
            "only locally issued recognition is public"
        );
        let (credential, revision) = state.key(self.authority)?;
        let assignment = lookup
            .collection
            .map(|id| -> Result<_> {
                let current = state.assignment(self.authority, id)?;
                ensure!(
                    state.get(admin.credential(), Some(id)).is_some()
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
