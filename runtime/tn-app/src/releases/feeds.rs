//! Local follows have no installation or execution authority. The caller
//! supplies a host-owned space scoped to the participant, network and persona.
use super::*;
use crate::garden;
use local_storage::Space;
use std::{collections::BTreeSet, time::SystemTime};
use trust_network::{
    Authority, Signer,
    public::{self, History, Proof},
    resolution::Lookup,
};

const FILE: &str = "application-follows/1";

#[derive(Serialize)]
pub struct Report {
    pub startup: bool,
    pub sources: Vec<Source>,
    pub announcements: Vec<Announcement>,
}

#[derive(Serialize, Deserialize)]
pub struct Source {
    pub uri: String,
    /// Subjects whose public release records this source may ask us to open.
    pub publishers: Vec<Id>,
    /// IRS and previously observed IDS providers. Placement can change.
    pub contacts: Vec<Id>,
    /// No request went to these publishers' collections.
    pub pending: Vec<Id>,
    pub checked: Option<u64>,
    pub suspended: bool,
    pub error: Option<String>,
}

#[derive(Serialize)]
pub struct Announcement {
    pub application: Application,
    pub title: String,
    pub release: String,
    pub sequence: u64,
    pub digest: Address,
    pub exact: String,
    pub recommendations: Vec<Recommendation>,
    pub stale: bool,
    pub suspended: bool,
    pub conflict: bool,
    pub older: bool,
    /// Historical evidence stays inside the host. Admission resolves afresh.
    #[serde(skip)]
    pub evidence: Evidence,
}

#[derive(Serialize, Deserialize)]
pub struct Recommendation {
    pub source: String,
    pub edition: Exact,
    pub entry: String,
    pub reference: String,
    pub summary: Option<String>,
    pub exact: String,
    pub reviewed: bool,
    pub review: Option<Review>,
}

#[derive(Serialize, Deserialize)]
pub struct Review {
    pub reviewer: Id,
    pub digest: Address,
    pub edition: Exact,
    pub text: String,
}

#[derive(Serialize, Deserialize)]
struct Hit {
    recommendation: Recommendation,
    evidence: Evidence,
}

#[derive(Serialize, Deserialize)]
struct Subscription {
    source: Source,
    expires: u64,
    hits: Vec<Hit>,
}

#[derive(Serialize, Deserialize)]
struct Seen {
    application: Application,
    sequence: u64,
    digest: Address,
}

#[derive(Serialize, Deserialize)]
struct State {
    network: Credential,
    startup: bool,
    subscriptions: Vec<Subscription>,
    // Keep both histories across unsubscribe and resubscribe. Publishing
    // yesterday's code in today's feed cannot lower the release high water mark.
    history: History,
    seen: Vec<Seen>,
}

fn now() -> Result<u64> {
    Ok(SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)?
        .as_secs())
}

fn load(space: &Space, network: Credential) -> Result<(State, Option<Address>)> {
    if let Some((state, version)) = space.load_versioned::<State>(FILE)? {
        ensure!(
            state.network == network,
            "different network pin for application follows"
        );
        return Ok((state, Some(version)));
    }
    Ok((
        State {
            network,
            startup: false,
            subscriptions: vec![],
            history: History::default(),
            seen: vec![],
        },
        None,
    ))
}

fn edit(space: &Space, network: Credential, change: impl FnOnce(&mut State)) -> Result<()> {
    let _lock = space.lock()?;
    let (mut state, _) = load(space, network)?;
    change(&mut state);
    space.save(FILE, &state)
}

/// Discover the application's own stable publication without following it.
pub fn descriptor(network: &Authority, reader: &impl Signer, app: Application) -> Result<String> {
    ensure!(
        app.network == network.issuer.id,
        "different application network"
    );
    let proof = network.public_copy(reader, &app.descriptor())?;
    let stored = proof.accepted.context("application descriptor suspended")?;
    let feed = app.feed(stored.resolution.body.credential, &stored.record)?;
    Ok(address(app.network, feed))
}

/// Approve a stable source and its traversal scope, even without an installation.
/// Adding a source never initiates a lookup or changes the timing choice.
pub fn subscribe(space: &Space, network: Credential, uri: &str, publishers: &[Id]) -> Result<()> {
    let source: ResourceAddress = uri.parse()?;
    ensure!(
        source.network == Some(network.id)
            && matches!(&source.link, Link::Address { schema, .. } if schema == publications::SCHEMA),
        "follow a qualified stable publication on the selected network"
    );
    let mut allowed = BTreeSet::from([source.link.item().collection.subject]);
    allowed.extend(publishers.iter().copied());
    let publishers: Vec<_> = allowed.into_iter().collect();
    edit(space, network, |state| {
        if let Some(old) = state.subscriptions.iter_mut().find(|s| s.source.uri == uri) {
            if old.source.publishers != publishers {
                old.source.publishers = publishers;
                old.source.pending.clear();
                old.hits.retain(|hit| {
                    old.source
                        .publishers
                        .contains(&hit.evidence.pin.item.collection.subject)
                });
                old.expires = 0;
            }
            return;
        }
        state.subscriptions.push(Subscription {
            source: Source {
                uri: uri.into(),
                publishers,
                contacts: vec![network.id],
                pending: vec![],
                checked: None,
                suspended: false,
                error: None,
            },
            expires: 0,
            hits: vec![],
        });
    })
}

pub fn unsubscribe(space: &Space, network: Credential, uri: &str) -> Result<()> {
    edit(space, network, |state| {
        state.subscriptions.retain(|s| s.source.uri != uri)
    })
}

pub fn startup(space: &Space, network: Credential, enabled: bool) -> Result<()> {
    edit(space, network, |state| state.startup = enabled)
}

pub fn report(space: &Space, network: Credential) -> Result<Report> {
    load(space, network)?.0.report(now()?)
}

impl State {
    fn report(self, at: u64) -> Result<Report> {
        let mut report = Report {
            startup: self.startup,
            sources: vec![],
            announcements: vec![],
        };
        for sub in self.subscriptions {
            let stale = sub.source.error.is_some()
                || at >= sub.expires
                || sub.source.checked.is_none_or(|last| last > at);
            for hit in sub.hits {
                let candidate = hit.evidence.inspect(self.network)?;
                let application = candidate.application();
                let digest = candidate.envelope.bundle.sha256;
                let sequence = candidate.declaration.sequence;
                if let Some(known) = report
                    .announcements
                    .iter_mut()
                    .find(|a| a.application == application && a.digest == digest)
                {
                    known.recommendations.push(hit.recommendation);
                    known.stale |= stale;
                    known.suspended |= sub.source.suspended;
                    continue;
                }
                report.announcements.push(Announcement {
                    application,
                    digest,
                    sequence,
                    exact: candidate.exact(),
                    title: candidate.declaration.app,
                    release: candidate.declaration.release,
                    evidence: hit.evidence,
                    recommendations: vec![hit.recommendation],
                    stale,
                    suspended: sub.source.suspended,
                    conflict: self.seen.iter().any(|s| {
                        s.application == application && s.sequence == sequence && s.digest != digest
                    }),
                    older: self
                        .seen
                        .iter()
                        .any(|s| s.application == application && s.sequence > sequence),
                });
            }
            report.sources.push(sub.source);
        }
        Ok(report)
    }
}

fn remember(history: &mut History, network: Credential, proof: &Proof) -> Result<()> {
    let observation = &proof.observation.body;
    history.accept(
        network,
        &public::Scope::Edition(observation.item, observation.schema.clone()),
        &public::Evidence::Edition(Box::new(proof.clone())),
        now()?,
        public::WINDOW,
    )
}

/// Inspect a publication alone. In particular, a missing release or a
/// denied publisher lookup cannot take the curator's own words away.
pub fn browse(network: &Authority, reader: &impl Signer, uri: &str) -> Result<Vec<garden::Path>> {
    let source: ResourceAddress = uri.parse()?;
    ensure!(
        source.network == Some(network.issuer.id) && source.link.schema() == publications::SCHEMA,
        "expected a publication on this network"
    );
    let proof = network.public_copy(reader, &source.link)?;
    recommendations(network, &source.link, &proof)
}

fn recommendations(network: &Authority, source: &Link, proof: &Proof) -> Result<Vec<garden::Path>> {
    let issuer = network.issuer;
    let stored = proof.accepted.as_ref().context("publication suspended")?;
    garden::browse(
        issuer.id,
        source,
        stored.resolution.body.credential,
        &stored.record,
        |_| anyhow::bail!("streamed selection requires separate Archive approval"),
        |id| {
            if id == proof.route.body.credential.id {
                return Some(proof.route.body.credential);
            }
            let recognized = network
                .public_recognition(Lookup::new(id, None).ok()?)
                .ok()?;
            Some(recognized.body.credential)
        },
    )
}

impl Subscription {
    fn contact(&mut self, proof: &Proof) {
        let id = proof.observation.issuer.id;
        if !self.source.contacts.contains(&id) {
            self.source.contacts.push(id);
        }
        self.expires = self
            .expires
            .min(proof.route.body.expires)
            .min(proof.observation.body.expires);
    }

    fn refresh(
        &mut self,
        history: &mut History,
        seen: &mut Vec<Seen>,
        network: &Authority,
        reader: &impl Signer,
    ) -> Result<()> {
        let issuer = network.issuer;
        let source = publications::select(issuer.id, &self.source.uri)?;
        let proof = network.public_copy(reader, &source)?;
        remember(history, issuer, &proof)?;
        self.expires = u64::MAX;
        self.source.contacts = vec![issuer.id];
        self.contact(&proof);
        self.source.suspended = proof.accepted.is_none();
        let paths = recommendations(network, &source, &proof)?;
        self.collect(issuer, paths, history, seen, |target| {
            Candidate::resolve(network, reader, target)
        })
    }

    fn collect(
        &mut self,
        issuer: Credential,
        paths: Vec<garden::Path>,
        history: &mut History,
        seen: &mut Vec<Seen>,
        mut resolve: impl FnMut(&Target) -> Result<Candidate>,
    ) -> Result<()> {
        let mut pending = BTreeSet::new();
        let mut hits = vec![];
        for path in paths {
            if path.target.schema() != SCHEMA {
                continue;
            }
            let publisher = path.target.item().collection.subject;
            if !self.source.publishers.contains(&publisher) {
                pending.insert(publisher);
                continue;
            }
            let target = Target {
                link: path.target.clone(),
                digest: None,
            };
            let candidate = resolve(&target)?;
            let reviewed = path.covers(issuer.id, &candidate.evidence.pin)?;
            let application = candidate.application();
            let current = &candidate.evidence.lineage.current;
            remember(history, issuer, &candidate.evidence.release)?;
            history.accept(
                issuer,
                &public::Scope::Credential(application.subject),
                &public::Evidence::Credential(Box::new(current.clone())),
                now()?,
                public::WINDOW,
            )?;
            self.contact(&candidate.evidence.release);
            self.expires = self.expires.min(current.body.expires);
            let sequence = candidate.declaration.sequence;
            let digest = candidate.envelope.bundle.sha256;
            if !seen.iter().any(|s| {
                s.application == application && s.sequence == sequence && s.digest == digest
            }) {
                seen.push(Seen {
                    application,
                    sequence,
                    digest,
                });
            }
            hits.push(Hit {
                recommendation: Recommendation {
                    source: self.source.uri.clone(),
                    edition: path.directory,
                    entry: path.entry,
                    reference: path.reference,
                    summary: path.summary.as_deref().map(str::to_owned),
                    exact: candidate.exact(),
                    reviewed,
                    review: path.review.map(|r| Review {
                        reviewer: r.reviewer,
                        digest: r.digest,
                        edition: r.edition,
                        text: r.text,
                    }),
                },
                evidence: candidate.evidence,
            });
        }
        self.source.pending = pending.into_iter().collect();
        self.hits = hits;
        Ok(())
    }
}

/// A failed source retains its last verified results, explicitly marked stale.
/// Never overwrite a concurrent change to the participant's choices.
pub fn check(
    space: &Space,
    network: &Authority,
    reader: &impl Signer,
    at_startup: bool,
) -> Result<Report> {
    let (mut state, version) = load(space, network.issuer)?;
    if state.subscriptions.is_empty() || (at_startup && !state.startup) {
        return state.report(now()?);
    }
    for sub in &mut state.subscriptions {
        sub.source.error = sub
            .refresh(&mut state.history, &mut state.seen, network, reader)
            .err()
            .map(|e| e.to_string());
        sub.source.checked = Some(now()?);
    }
    let _lock = space.lock()?;
    ensure!(
        load(space, network.issuer)?.1 == version,
        "application follows changed during check"
    );
    space.save(FILE, &state)?;
    state.report(now()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lineage::Lineage;
    use local_storage::Installation;
    use trust_network::{
        Wallet,
        public::{Observation, Recognition, Release},
        resolution::{Assignment, KeyHistory, Locator, Resolution},
        resources::{Acceptance, Stored},
    };

    #[test]
    fn subscribing_does_not_install_or_enable_startup_checks() -> Result<()> {
        let path = std::env::temp_dir().join(format!("tn-follows-{}", Id::new()?));
        let host = Installation::open(&path)?;
        let issuer = Wallet::new()?.credential();
        let authority = Authority::local(issuer, &path.join("absent"))?;
        let reader = Wallet::new()?;
        let scope = host.scope(issuer, reader.id(), "follows")?;
        let other = host.scope(issuer, Id::new()?, "follows")?;
        let publisher = Id::new()?;
        let home = publications::home(issuer.id, publisher);
        let uri = home.to_string();
        let bad = address(issuer.id, latest(home.link.item(), SCHEMA));
        assert!(subscribe(&scope, issuer, &bad, &[]).is_err());
        subscribe(&scope, issuer, &uri, &[])?;
        let initial = check(&scope, &authority, &reader, true)?;
        assert!(!initial.startup && initial.announcements.is_empty());
        assert_eq!(initial.sources[0].publishers, [publisher]);
        assert!(initial.sources[0].checked.is_none());
        startup(&scope, issuer, true)?;
        let extra = Id::new()?;
        subscribe(&scope, issuer, &uri, &[extra, publisher])?;
        let saved = report(&scope, issuer)?;
        assert!(saved.startup);
        assert_eq!(saved.sources.len(), 1);
        assert_eq!(saved.sources[0].publishers.len(), 2);
        assert!(report(&other, issuer)?.sources.is_empty());
        assert!(report(&scope, Wallet::for_id(issuer.id)?.credential()).is_err());
        unsubscribe(&scope, issuer, &uri)?;
        let after = report(&scope, issuer)?;
        assert!(after.startup && after.sources.is_empty());
        std::fs::remove_dir_all(path)?;
        Ok(())
    }

    // A separate IDS publisher republishes the fixture's signed declaration.
    fn accepted(
        admin: &Wallet,
        owner: &Wallet,
        ids: &Wallet,
        envelope: Envelope,
    ) -> Result<Evidence> {
        let credential = Envelope::signer(&envelope.inspect()?);
        let history = admin.sign(KeyHistory {
            initial: credential,
            challenge: Id::new()?,
            registration: Address::of(b"enrollment"),
            recovery: None,
            changes: vec![],
        })?;
        let publication = Listing {
            envelope,
            history: history.clone(),
        };
        let collection = Collection::named(owner.id(), "issues");
        let item = collection.item(publication.envelope.bundle.sha256);
        let delivery = Exact {
            item,
            schema: BUNDLE.into(),
            revision: 1,
            digest: Address::of(b"stream"),
        };
        let record = owner.sign(publication.record(item, 1, delivery)?)?;
        let pin = Record::verify(&record, owner.credential(), item, SCHEMA)?;
        let assignment = Some(Assignment {
            collection: collection.collection,
            revision: 1,
            locator: Locator {
                ids: ids.credential(),
                access_point: "local".into(),
            },
        });
        let lookup = Lookup::new(owner.id(), Some(collection.collection))?;
        let resolution = admin.sign(Resolution {
            request: lookup.reference()?,
            credential: owner.credential(),
            credential_revision: 1,
            assignment: assignment.clone(),
            service_revision: 0,
            services: vec![],
        })?;
        let receipt = ids.sign(Acceptance {
            record: pin.digest,
            resolution: resolution.reference()?,
        })?;
        let observed = now()?;
        let expires = observed + public::WINDOW;
        let challenge = Id::new()?;
        let route = admin.sign(Recognition {
            network: admin.id(),
            credential: owner.credential(),
            revision: 1,
            assignment,
            observed,
            expires,
            challenge,
        })?;
        let current = admin.sign(Recognition {
            credential,
            assignment: None,
            ..route.body.clone()
        })?;
        let observation = ids.sign(Observation {
            network: admin.id(),
            item,
            schema: SCHEMA.into(),
            assignment_revision: 1,
            sequence: 1,
            release: Some(Release {
                pin: pin.clone(),
                material: None,
            }),
            observed,
            expires,
            challenge,
        })?;
        Ok(Evidence {
            network: admin.credential(),
            pin,
            release: Proof {
                route,
                observation,
                accepted: Some(Stored {
                    record,
                    lookup,
                    resolution,
                    receipt,
                }),
            },
            lineage: Lineage {
                history,
                current,
                accepted: None,
            },
        })
    }

    #[test]
    fn two_recommendations_one_candidate_and_a_conflicting_digest() -> Result<()> {
        let notes = Envelope::new(
            include_bytes!("../../../../applications/fixtures/notes.tnapp"),
            Encoding::Identity,
        )?;
        let other = Envelope::new(
            include_bytes!("../../../../applications/fixtures/notes-readonly.tnapp"),
            Encoding::Identity,
        )?;
        let admin = Wallet::for_id(Application::of(&notes.inspect()?).network)?;
        let network = admin.credential();
        let owner = Wallet::new()?;
        let ids = Wallet::new()?;
        let one = accepted(&admin, &owner, &ids, notes)?;
        let two = accepted(&admin, &owner, &ids, other)?;
        let mut state = State {
            network,
            startup: false,
            subscriptions: vec![],
            history: History::default(),
            seen: vec![],
        };
        let at = now()?;
        for (i, evidence) in [&one, &one, &two].into_iter().enumerate() {
            let home = publications::home(admin.id(), Id::new()?);
            let path = || garden::Path {
                network: admin.id(),
                directory: Exact {
                    item: home.link.item(),
                    schema: publications::SCHEMA.into(),
                    revision: 1,
                    digest: Address::of(b"selection"),
                },
                entry: "notes".into(),
                reference: "release".into(),
                summary: None,
                target: Link::Revision(evidence.pin.clone()),
                review: None,
            };
            let mut sub = Subscription {
                source: Source {
                    uri: home.to_string(),
                    publishers: vec![],
                    contacts: vec![],
                    pending: vec![],
                    checked: Some(at),
                    suspended: false,
                    error: None,
                },
                expires: u64::MAX,
                hits: vec![],
            };
            sub.collect(
                network,
                vec![path()],
                &mut state.history,
                &mut state.seen,
                |_| panic!("unapproved disclosure"),
            )?;
            assert_eq!(sub.source.pending, [owner.id()]);
            sub.source.publishers.push(owner.id());
            sub.collect(
                network,
                vec![path()],
                &mut state.history,
                &mut state.seen,
                |_| evidence.inspect(network),
            )?;
            if i == 1 {
                sub.source.suspended = true;
            }
            state.subscriptions.push(sub);
        }
        let mut history = state.history.clone();
        let mut proof = one.release.clone();
        proof.observation = ids.sign(Observation {
            sequence: 2,
            release: None,
            ..proof.observation.body
        })?;
        proof.accepted = None;
        remember(&mut history, network, &proof)?;
        assert!(remember(&mut history, network, &one.release).is_err());
        let restored: State = serde_json::from_slice(&serde_json::to_vec(&state)?)?;
        let report = restored.report(at)?;
        assert_eq!(report.announcements.len(), 2);
        assert_eq!(report.announcements[0].recommendations.len(), 2);
        assert!(report.announcements[0].suspended);
        assert!(report.announcements.iter().all(|a| a.conflict && !a.stale));
        assert!(
            state
                .report(at + public::WINDOW + 1)?
                .announcements
                .iter()
                .all(|a| a.stale)
        );
        Ok(())
    }
}
