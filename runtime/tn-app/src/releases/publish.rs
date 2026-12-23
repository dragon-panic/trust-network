//! Owner publication. The release item and its delivery are immutable.
//! Latest, the feed and the descriptor each have their own IDS decisions.
//!
//! Enroll the application with a signed registration. Assign the collection
//! returned by [definition] and review its public placement before setup.
//! Save the bundle digest and options before dispatch. A failed submission
//! can already be visible on the IDS. [Publisher::resume] recovers the exact
//! pending records and reader material from the same private space.
//!
//! ```no_run
//! use local_storage::Space;
//! use tn_app::releases::{Encoding, publish::{Options, Published, Publisher}};
//! use trust_network::{Authority, Credential, Result, Signer, resolution::Assignment};
//!
//! fn first_release(
//!     network: &Authority, signer: &impl Signer, journal: &Space,
//!     placement: &Assignment, archive: Credential, through: u64, bundle: &[u8],
//! ) -> Result<Published> {
//!     let publisher = Publisher { network, signer, journal };
//!     publisher.setup(placement)?;
//!     let options = Options {
//!         archive, through, encoding: Encoding::Identity,
//!         latest: Some(0), feed: Some(0),
//!     };
//!     publisher.publish(bundle, &options)
//! }
//! ```
use super::*;
use local_storage::Space;
use std::{collections::BTreeMap, time::SystemTime};
use trust_network::{
    Authority, Signer, archive, cas,
    public::{Proof, Release},
    resolution::{Assignment, Lookup},
    resources::Definition,
};

/// An ordinary enrolled owner with its own private journal. Use a distinct
/// space for each network and application. The signer needs IRS, assigned IDS
/// and selected Archive access. Code signing happens before publication.
pub struct Publisher<'a, S> {
    pub network: &'a Authority,
    pub signer: &'a S,
    pub journal: &'a Space,
}

/// An explicit zero-price retention order and optional public advances.
/// Some(n) requires that the named item is at public sequence and revision n.
/// Use zero for the first announcement. None leaves that item untouched.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub archive: Credential,
    /// Absolute Unix seconds. Use the original deadline on retries.
    pub through: u64,
    pub encoding: Encoding,
    pub latest: Option<u64>,
    pub feed: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Published {
    pub network: Id,
    pub delivery: Exact,
    pub release: Exact,
    pub latest: Option<Exact>,
    pub feed: Option<Exact>,
    pub descriptor: Option<Exact>,
}

impl Published {
    /// Qualified exact address of the release document for this bundle.
    pub fn exact_link(&self) -> String {
        address(self.network, Link::Revision(self.release.clone()))
    }

    /// The stable address advances independently of existing exact links.
    pub fn latest_link(&self) -> Option<String> {
        self.latest
            .as_ref()
            .map(|pin| address(self.network, latest(pin.item, SCHEMA)))
    }
}

/// Assignment and schema set used by [Publisher::setup].
pub fn definition(owner: Id) -> Definition {
    Definition {
        collection: Collection::named(owner, COLLECTION),
        schemas: [BUNDLE, SCHEMA, DESCRIPTOR, publications::SCHEMA]
            .map(str::to_string)
            .into(),
        metadata: Default::default(),
    }
}

/// A service has replied. The journal still contains the original instruction
/// in case the process exits before recording local confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub role: &'static str,
    pub step: &'static str,
}

#[derive(Serialize, Deserialize)]
struct Prepared {
    assignment: Assignment,
    archive: Credential,
    through: u64,
    deposit: Id,
    listing: Listing,
    wire: Payload,
    share: cas::Share,
    blocks: Vec<archive::Block>,
}

#[derive(Serialize, Deserialize)]
struct Decision {
    record: Signed<Record>,
    expected: u64,
    submitted: bool,
    published: Option<Proof>,
}

fn pin(proof: &Proof) -> Result<&Exact> {
    Ok(&proof
        .observation
        .body
        .release
        .as_ref()
        .context("release suspended")?
        .pin)
}

impl<S: Signer> Publisher<'_, S> {
    /// Explicitly define and disclose the application's assigned collection.
    pub fn setup(&self, assignment: &Assignment) -> Result<()> {
        let definition = definition(self.signer.id());
        let mut route = self.network.open_collection_at(
            self.signer,
            definition.collection,
            Some(assignment.locator.ids),
        )?;
        ensure!(
            route.resolution().body.assignment.as_ref() == Some(assignment),
            "changed application assignment"
        );
        route.client().define(definition)?;
        drop(route);
        self.network
            .disclose_placement(self.signer, assignment.clone())?;
        Ok(())
    }

    /// Submit and release a signed bundle, read it back from the selected
    /// supplier, then advance the explicitly requested stable items. Retry
    /// with the same bundle, journal, supplier, deadline and encoding. A
    /// changed assignment, signature or public predecessor stops the retry.
    pub fn publish(&self, bundle: &[u8], options: &Options) -> Result<Published> {
        self.publish_with(bundle, options, |_| Ok(()))
    }

    fn staged(&self, digest: Address) -> Result<Prepared> {
        let prepared: Prepared = self
            .journal
            .load(&format!("staged/{digest}"))?
            .context("missing prepared application release")?;
        let app = Application::of(&prepared.listing.envelope.inspect()?);
        ensure!(
            prepared.listing.history.issuer == self.network.issuer
                && prepared.listing.envelope.bundle.sha256 == digest
                && app.subject == self.signer.id()
                && app.network == self.network.issuer.id,
            "wrong publisher or release"
        );
        Ok(prepared)
    }

    fn block(&self, hash: Address) -> Result<Vec<u8>> {
        self.journal
            .load(&format!("block/{hash}"))?
            .context("missing staged delivery block")
    }

    /// Continue from sealed local objects without the original input file.
    /// Revalidate the entire staged bundle before contacting any supplier.
    pub fn resume(&self, digest: Address, options: &Options) -> Result<Published> {
        let staged = self.staged(digest)?;
        let length = staged.wire.length;
        ensure!(
            (1..=encoding::MAX_WIRE as u64).contains(&length),
            "invalid staged length"
        );
        let mut wire = Vec::new();
        cas::merkle::read(
            &staged.share,
            length,
            0..length,
            |hash| self.block(hash),
            &mut wire,
        )?;
        ensure!(Payload::of(&wire) == staged.wire, "staged payload changed");
        self.publish(&staged.listing.envelope.decode(&wire)?, options)
    }

    /// Place the same ciphertext at another Archive under the application's
    /// own agreement. No change to any publication or existing agreement.
    /// Retry the identical supplier and deadline to recover its signed
    /// receipts. A different supplier or deadline creates a separate order.
    pub fn retain_at(
        &self,
        digest: Address,
        archive: Credential,
        through: u64,
    ) -> Result<Vec<Signed<archive::Receipt>>> {
        let _lock = self.journal.lock()?;
        let prepared = self.staged(digest)?;
        let agreement = Id::for_obligation(Address::of(&serde_json::to_vec(&(
            "tn/application-retention/1",
            prepared.deposit,
            archive,
            through,
        ))?));
        self.retain(&prepared, archive, through, agreement)
    }

    fn retain(
        &self,
        prepared: &Prepared,
        archive: Credential,
        through: u64,
        agreement: Id,
    ) -> Result<Vec<Signed<archive::Receipt>>> {
        ensure!(
            through > SystemTime::UNIX_EPOCH.elapsed()?.as_secs(),
            "retention expired"
        );
        let mut supplier = archive::open(self.network, self.signer, archive)?;
        let receipts = supplier.retain(agreement, &prepared.blocks, through, |hash| {
            self.block(hash)
        })?;
        self.journal
            .save(&format!("retention/{agreement}"), &receipts)?;
        Ok(receipts)
    }

    /// Report each fresh IDS action before committing its reply locally.
    /// Returning an error interrupts the operation with the request saved.
    pub fn publish_with(
        &self,
        bundle: &[u8],
        options: &Options,
        mut observe: impl FnMut(Event) -> Result<()>,
    ) -> Result<Published> {
        let envelope = Envelope::new(bundle, options.encoding)?;
        let declaration = envelope.inspect()?;
        let app = Application::of(&declaration);
        ensure!(
            app.network == self.network.issuer.id
                && Envelope::signer(&declaration) == self.signer.credential(),
            "expected the application's own signing identity"
        );
        ensure!(
            options.through > SystemTime::UNIX_EPOCH.elapsed()?.as_secs(),
            "retention expired"
        );
        let _lock = self.journal.lock()?;
        let collection = Collection::named(app.subject, COLLECTION);
        let assignment = self
            .network
            .public_recognition(Lookup::new(app.subject, Some(collection.collection))?)?
            .body
            .assignment
            .context("missing public placement")?;
        let digest = envelope.bundle.sha256;
        let wire = options.encoding.encode(bundle)?;
        let prepared = self.prepare(envelope, &wire, options, assignment)?;
        self.retain(
            &prepared,
            options.archive,
            options.through,
            prepared.deposit,
        )?;

        let mut run = Run {
            publisher: self,
            prepared: &prepared,
            observe: &mut observe,
        };
        let delivery_item = collection.item(Address::of(format!("bundle/{digest}").as_bytes()));
        let delivery_proof = run.post(
            "delivery",
            latest(delivery_item, BUNDLE),
            0,
            Some(&wire),
            |_| {
                Ok(Record {
                    item: delivery_item,
                    schema: BUNDLE.into(),
                    revision: 1,
                    content: Content::MerkleV1 {
                        payload: prepared.wire,
                        root: prepared.share.root,
                        previous: None,
                    },
                })
            },
        )?;
        let delivery = pin(&delivery_proof)?.clone();
        let item = collection.item(Address::of(format!("release/{digest}").as_bytes()));
        let immutable = run.post("release", latest(item, SCHEMA), 0, None, |_| {
            prepared.listing.record(item, 1, delivery.clone())
        })?;
        let release = pin(&immutable)?.clone();

        // Read through the participant path, including the supplier, with an
        // empty cache. A local copy cannot establish remote availability.
        let target = Target {
            link: Link::Revision(release.clone()),
            digest: Some(digest),
        };
        let candidate = Candidate::resolve(self.network, self.signer, &target)?;
        let (bytes, _) = candidate.fetch(self.network, self.signer, options.archive, &())?;
        ensure!(
            bytes == bundle && candidate.delivery == delivery,
            "public delivery differs from release"
        );

        let mut result = Published {
            network: app.network,
            delivery,
            release,
            latest: None,
            feed: None,
            descriptor: None,
        };
        if let Some(n) = options.latest {
            let item = collection.item(Address::of(b"latest"));
            let proof = run.post("latest", latest(item, SCHEMA), n, None, |_| {
                prepared
                    .listing
                    .record(item, n + 1, result.delivery.clone())
            })?;
            result.latest = Some(pin(&proof)?.clone());
        }
        if let Some(n) = options.feed {
            let item = collection.item(Address::of(b"feed"));
            if n > 0 {
                let descriptor = self.network.public_copy(self.signer, &app.descriptor())?;
                let owner = &descriptor
                    .accepted
                    .as_ref()
                    .context("descriptor suspended")?
                    .record;
                ensure!(
                    app.feed(owner.issuer, owner)? == latest(item, publications::SCHEMA),
                    "application descriptor names another feed"
                );
                result.descriptor = Some(pin(&descriptor)?.clone());
            }
            let proof = run.post("feed", latest(item, publications::SCHEMA), n, None, |old| {
                announcement(
                    app.network,
                    item,
                    old,
                    &declaration,
                    digest,
                    result.exact_link(),
                )
            })?;
            result.feed = Some(pin(&proof)?.clone());
            if n == 0 {
                let descriptor = run.post("descriptor", app.descriptor(), 0, None, |_| {
                    app.describe(item, 1)
                })?;
                result.descriptor = Some(pin(&descriptor)?.clone());
            }
        }
        Ok(result)
    }

    fn prepare(
        &self,
        envelope: Envelope,
        wire: &[u8],
        options: &Options,
        assignment: Assignment,
    ) -> Result<Prepared> {
        let key = format!("staged/{}", envelope.bundle.sha256);
        if let Some(saved) = self.journal.load::<Prepared>(&key)? {
            ensure!(
                saved.listing.history.issuer == self.network.issuer
                    && saved.assignment == assignment
                    && saved.through == options.through
                    && saved.archive == options.archive
                    && saved.wire == Payload::of(wire)
                    && saved.listing.envelope.encoding == options.encoding
                    && saved.listing.envelope.bundle == envelope.bundle,
                "different placement, delivery or storage terms for staged bundle"
            );
            return Ok(saved);
        }
        let history = self.network.key_history(self.signer)?;
        let listing = Listing { envelope, history };
        ensure!(
            serde_json::to_vec(&listing)?.len() <= trust_network::resources::MAX_VALUE_BYTES,
            "release declaration and history exceed inline IDS limit"
        );
        let mut blocks = BTreeMap::new();
        let mode = if wire.len() <= 65536 {
            cas::Mode::Small
        } else {
            cas::Mode::Large
        };
        let (share, _) = cas::merkle::pack(wire, wire.len() as u64, mode, |hash, bytes| {
            let block = archive::Block::of(bytes)?;
            ensure!(block.hash == hash, "wrong staged block");
            self.journal.save(&format!("block/{hash}"), &bytes)?;
            blocks.insert(hash, block);
            Ok(())
        })?;
        let prepared = Prepared {
            assignment,
            archive: options.archive,
            through: options.through,
            deposit: Id::new()?,
            listing,
            wire: Payload::of(wire),
            share,
            blocks: blocks.into_values().collect(),
        };
        self.journal.save(&key, &prepared)?;
        Ok(prepared)
    }
}

struct Run<'a, S, F> {
    publisher: &'a Publisher<'a, S>,
    prepared: &'a Prepared,
    observe: &'a mut F,
}

impl<S: Signer, F: FnMut(Event) -> Result<()>> Run<'_, S, F> {
    /// Reissue only an identical signed submission or public decision. The
    /// IDS deduplicates those independently, even if its reply was lost.
    fn post(
        &mut self,
        role: &'static str,
        target: Link,
        expected: u64,
        wire: Option<&[u8]>,
        build: impl FnOnce(Option<&Proof>) -> Result<Record>,
    ) -> Result<Proof> {
        let Publisher {
            network,
            signer,
            journal,
        } = *self.publisher;
        let assignment = &self.prepared.assignment;
        let revision = expected.checked_add(1).context("item revision exhausted")?;
        let key = format!("publication/{}/{role}/{expected}", self.prepared.deposit);
        let mut decision = match journal.load::<Decision>(&key)? {
            Some(d) => d,
            None => {
                let previous = if expected == 0 {
                    None
                } else {
                    let proof = network.public_copy(signer, &target)?;
                    ensure!(
                        proof.observation.body.sequence == expected
                            && pin(&proof)?.revision == expected
                            && proof.route.body.assignment.as_ref() == Some(assignment),
                        "public predecessor changed"
                    );
                    Some(proof)
                };
                let record = build(previous.as_ref())?;
                record.validate(signer.credential(), target.item(), target.schema())?;
                ensure!(record.revision == revision, "wrong next revision");
                let d = Decision {
                    record: signer.sign(record)?,
                    expected,
                    submitted: false,
                    published: None,
                };
                journal.save(&key, &d)?;
                d
            }
        };
        let exact = Record::verify(
            &decision.record,
            signer.credential(),
            target.item(),
            target.schema(),
        )?;
        ensure!(
            decision.expected == expected && exact.revision == revision,
            "different pending request"
        );
        if !decision.submitted {
            let mut route = network.open_collection_at(
                signer,
                target.item().collection,
                Some(assignment.locator.ids),
            )?;
            ensure!(
                route.resolution().body.assignment.as_ref() == Some(assignment),
                "application placement changed"
            );
            let mut client = route.client();
            let accepted = if let Some(bytes) = wire {
                client.submit_data(assignment.revision, decision.record.clone(), bytes)?
            } else {
                client.submit(assignment.revision, decision.record.clone())?
            };
            ensure!(accepted == exact, "wrong submission reply");
            (self.observe)(Event {
                role,
                step: "submit",
            })?;
            decision.submitted = true;
            journal.save(&key, &decision)?;
        }
        let release = Release {
            pin: exact.clone(),
            material: wire.map(|_| self.prepared.share.clone()),
        };
        if decision.published.is_none() {
            let proof = network.change_release_at(
                signer,
                &target,
                expected,
                Some(release.clone()),
                Some(assignment),
            )?;
            (self.observe)(Event {
                role,
                step: "public",
            })?;
            decision.published = Some(proof);
            journal.save(&key, &decision)?;
        }
        let fresh = network.public_copy(signer, &Link::Revision(exact))?;
        ensure!(
            fresh.observation.body.sequence == revision
                && fresh.observation.body.release.as_ref() == Some(&release)
                && fresh.route.body.assignment.as_ref() == Some(assignment),
            "release changed after publication"
        );
        Ok(fresh)
    }
}

fn announcement(
    network: Id,
    item: Item,
    prior: Option<&Proof>,
    declaration: &Declaration,
    digest: Address,
    exact: String,
) -> Result<Record> {
    let mut doc = publications::Document {
        title: declaration.app.clone(),
        description: String::new(),
        form: publications::Form::Feed,
        presentation: None,
        entries: vec![],
    };
    let mut revision = 0;
    if let Some(proof) = prior {
        let last = pin(proof)?;
        revision = last.revision;
        let signed = &proof.accepted.as_ref().context("feed suspended")?.record;
        let (_, old) = publications::Document::open(
            network,
            &Link::Revision(last.clone()),
            signed.issuer,
            signed,
            |_| anyhow::bail!("expected inline application feed"),
        )?;
        ensure!(
            old.form == publications::Form::Feed,
            "expected application feed"
        );
        doc = old;
    }
    let id = digest.to_string();
    doc.entries.retain(|e| e.id != id);
    doc.entries.truncate(7);
    doc.entries.insert(
        0,
        publications::Entry {
            id,
            references: vec![publications::Reference {
                name: "release".into(),
                address: exact,
                review: None,
            }],
            title: Some(format!("{} {}", declaration.app, declaration.release)),
            summary: None,
            tags: vec![],
            date: None,
            attribution: None,
        },
    );
    let draft = doc.prepare(network, item, revision)?;
    ensure!(
        draft.stream.is_none(),
        "application feed exceeds inline limits"
    );
    Ok(draft.record)
}
