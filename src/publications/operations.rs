//! Participant-side publication operations shared by the CLI and the desktop.
//! The caller selects a network and signer, retains proof history and journals
//! accepted decisions. None of these calls traverse a document's references.
use super::*;
use crate::{
    Authority, profiles,
    public::{Evidence, History, Proof, Release, Scope, WINDOW},
    resolution::Assignment,
};

pub struct Client<'a, S> {
    pub network: &'a Authority,
    pub signer: &'a S,
}

impl Draft {
    /// Commit to the exact record, including the payload digest for a stream.
    pub fn approval(&self, issuer: Credential) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(&(issuer, &self.record))?))
    }

    fn check(&self, issuer: Credential, owner: Credential, approved: Address) -> Result<()> {
        self.record
            .validate(owner, self.record.item, &self.record.schema)?;
        ensure!(
            self.approval(issuer)? == approved,
            "publication changed, preview again"
        );
        if work::SCHEMAS.contains(&self.record.schema.as_str()) {
            work::size(&self.record)?;
            return match (&self.record.content, &self.stream) {
                (Content::Value(_), None) => Ok(()),
                (Content::MerkleV1 { payload, .. }, Some(bytes)) => {
                    ensure!(Payload::of(bytes) == *payload, "wrong work bytes");
                    work::check_bytes(&self.record.schema, bytes)
                }
                _ => anyhow::bail!("invalid work draft"),
            };
        }
        let bytes = match (&self.record.content, &self.stream) {
            (Content::Document { value, .. }, None) => value,
            (Content::Data(_) | Content::MerkleV1 { .. }, Some(bytes)) => bytes,
            _ => anyhow::bail!("expected a publication draft"),
        };
        ensure!(bytes.len() <= MAX_DOCUMENT, "publication too large");
        let doc: Document = serde_json::from_slice(bytes)?;
        let expected = self
            .record
            .revision
            .checked_sub(1)
            .context("invalid revision")?;
        let mut checked = doc.prepare(issuer.id, self.record.item, expected)?;
        // A publisher can commit to its own ciphertext layout. The approval
        // includes the exact root and predecessor. Recompute the payload
        // independently, just as for a direct stream.
        if let Content::MerkleV1 { root, previous, .. } = self.record.content {
            let Content::Data(payload) = checked.record.content else {
                anyhow::bail!("expected a streamed selection")
            };
            checked.record.content = Content::MerkleV1 {
                payload,
                root,
                previous,
            };
        }
        ensure!(
            checked.record == self.record && checked.stream == self.stream,
            "invalid publication draft"
        );
        Ok(())
    }
}

impl<S: Signer> Client<'_, S> {
    /// Check the approved draft before requesting a signature. Run the local
    /// journal callback before the first byte of the write can reach the IDS.
    pub fn submit(
        &self,
        draft: Draft,
        approved: Address,
        journal: impl FnOnce(&Signed<Record>, &Assignment) -> Result<()>,
    ) -> Result<Exact> {
        let collection = draft.record.item.collection;
        ensure!(
            collection.subject == self.signer.id(),
            "owner signature required"
        );
        draft.check(self.network.issuer, self.signer.credential(), approved)?;
        let mut route = self.network.open_collection(self.signer, collection)?;
        let assignment = route
            .resolution()
            .body
            .assignment
            .clone()
            .context("missing placement")?;
        let mut client = route.client();
        client
            .describe(collection)?
            .context("undefined publication collection")?
            .check_record(&draft.record)?;
        let signed = self.signer.sign(draft.record)?;
        journal(&signed, &assignment)?;
        match draft.stream {
            Some(bytes) => client.submit_data(assignment.revision, signed, bytes.as_slice()),
            None => client.submit(assignment.revision, signed),
        }
    }

    pub fn placement(&self, collection: Collection) -> Result<(Assignment, Address)> {
        ensure!(
            collection.subject == self.signer.id(),
            "wrong publication owner"
        );
        let route = self.network.open_collection(self.signer, collection)?;
        let assignment = route
            .resolution()
            .body
            .assignment
            .clone()
            .context("missing placement")?;
        let digest = Address::of(&serde_json::to_vec(&(
            self.network.issuer,
            collection,
            &assignment,
        ))?);
        Ok((assignment, digest))
    }

    pub fn disclose(&self, collection: Collection, approved: Address) -> Result<()> {
        let (assignment, digest) = self.placement(collection)?;
        ensure!(digest == approved, "placement changed, preview again");
        self.network.disclose_placement(self.signer, assignment)?;
        Ok(())
    }

    /// Read the exact accepted inline document for a disclosure preview.
    pub fn inspect_release(&self, edition: &Exact) -> Result<Document> {
        ensure!(
            edition.schema == SCHEMA && edition.item.collection.subject == self.signer.id(),
            "expected own publication"
        );
        let item = edition.item;
        let stored = self
            .network
            .open_collection(self.signer, item.collection)?
            .client()
            .inspect(item, Some(SCHEMA))?;
        let (_, document) = Document::open(
            self.network.issuer.id,
            &Link::Revision(edition.clone()),
            stored.resolution.body.credential,
            &stored.record,
            |_| anyhow::bail!("release streams with root-bound material through the SDK"),
        )?;
        Ok(document)
    }

    /// Release only the exact accepted inline document. Stream publication
    /// needs a separately prepared Merkle root and public reader material.
    pub fn release(&self, edition: Exact, expected: u64) -> Result<Proof> {
        self.inspect_release(&edition)?;
        let item = edition.item;
        self.network.change_release(
            self.signer,
            &Link::Address {
                item,
                schema: SCHEMA.into(),
            },
            expected,
            Some(Release {
                pin: edition,
                material: None,
            }),
        )
    }

    pub fn open(&self, target: &Link) -> Result<(Exact, Document)> {
        ensure!(target.schema() == SCHEMA, "expected publication");
        let item = target.item();
        let mut route = self.network.open_collection(self.signer, item.collection)?;
        let mut client = route.client();
        let mut reader = client.open_item(item, SCHEMA)?;
        let stored = reader.metadata().clone();
        Document::open(
            self.network.issuer.id,
            target,
            stored.resolution.body.credential,
            &stored.record,
            |_| {
                let mut bytes = vec![];
                reader.copy(&(), &mut bytes)?;
                Ok(bytes)
            },
        )
    }

    pub fn refresh(&self, follow: &mut Follow) -> Result<Option<Selection>> {
        ensure!(
            follow.network == self.network.issuer.id,
            "select the followed network"
        );
        let mut route = self
            .network
            .open_collection(self.signer, follow.source.collection)?;
        let mut client = route.client();
        let mut reader = client.open_item(follow.source, SCHEMA)?;
        let stored = reader.metadata().clone();
        follow.refresh(
            self.network.issuer.id,
            stored.resolution.body.credential,
            &stored.record,
            |_| {
                let mut bytes = vec![];
                reader.copy(&(), &mut bytes)?;
                Ok(bytes)
            },
        )
    }

    /// Directory observations have a caller-selected age limit. Omitting the
    /// Directory always requests a fresh answer from both authorities.
    pub fn observe(&self, target: &Link, directory: Option<(Id, u64)>) -> Result<Observation> {
        let scope = Scope::Edition(target.item(), target.schema().to_owned());
        let (evidence, max_age) = if let Some((id, max_age)) = directory {
            let peer = self.network.locate(id, profiles::DIRECTORY)?.credential;
            let evidence = self.network.directory(self.signer, peer)?.discover(
                scope,
                max_age,
                &mut History::default(),
            )?;
            (evidence, max_age)
        } else {
            (
                Evidence::Edition(Box::new(self.network.public_copy(self.signer, target)?)),
                WINDOW,
            )
        };
        Ok(Observation {
            issuer: self.network.issuer,
            target: target.clone(),
            evidence,
            max_age,
        })
    }

    pub fn seed(&self, directory: Id, proof: Proof) -> Result<Address> {
        let peer = self
            .network
            .locate(directory, profiles::DIRECTORY)?
            .credential;
        self.network
            .directory(self.signer, peer)?
            .seed(Evidence::Edition(Box::new(proof)))
    }
}

/// Fetch outside the storage lock. Recheck the selected edition, freshness
/// and history under the lock and persist the new history before displaying.
pub struct Observation {
    issuer: Credential,
    target: Link,
    evidence: Evidence,
    max_age: u64,
}

impl Observation {
    pub fn accept(self, history: &mut History, now: u64) -> Result<Proof> {
        if let (Link::Revision(pin), Evidence::Edition(proof)) = (&self.target, &self.evidence) {
            ensure!(
                proof
                    .observation
                    .body
                    .release
                    .as_ref()
                    .is_some_and(|r| &r.pin == pin),
                "different public edition"
            );
        }
        history.accept(
            self.issuer,
            &Scope::Edition(self.target.item(), self.target.schema().to_owned()),
            &self.evidence,
            now,
            self.max_age,
        )?;
        let Evidence::Edition(proof) = self.evidence else {
            anyhow::bail!("expected public edition")
        };
        Ok(*proof)
    }
}

/// Reuse the original signed bundle after a lost acknowledgment. A newer
/// decision, rotation, move or expired observation needs a fresh bundle.
pub fn pending_seed(
    old: Proof,
    current: Proof,
    issuer: crate::Credential,
    target: &Link,
    now: u64,
) -> Result<Proof> {
    use crate::public::Reliance;
    let prior = &old.observation.body;
    let latest = &current.observation.body;
    if old.route.body.revision == current.route.body.revision
        && old.route.body.credential == current.route.body.credential
        && old.route.body.assignment == current.route.body.assignment
        && prior.sequence == latest.sequence
        && prior.release == latest.release
        && old
            .verify(
                issuer,
                target,
                Reliance::Cached {
                    now,
                    max_age: WINDOW,
                },
            )
            .is_ok()
    {
        return Ok(old);
    }
    Ok(current)
}

/// Verify a saved public acceptance and copy the exact inline or Merkle payload.
pub fn copy_public(
    network: crate::Credential,
    pin: &crate::resources::Exact,
    proof: &Proof,
    fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    mut sink: impl std::io::Write,
) -> Result<()> {
    use crate::public::{Reliance, edition};
    proof.verify(network, &Link::Revision(pin.clone()), Reliance::Historical)?;
    match &proof
        .accepted
        .as_ref()
        .context("missing public release")?
        .record
        .body
        .content
    {
        Content::MerkleV1 { .. } => {
            edition(network, pin, proof)?.copy(fetch, sink)?;
        }
        Content::Document { value, .. } | Content::Value(value) => sink.write_all(value)?,
        _ => anyhow::bail!("unsupported public copy"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Wallet, publications};
    use serde_json::{Value, json};

    #[test]
    fn streamed_approval_binds_root_predecessor_and_exact_document() -> Result<()> {
        let network = Wallet::new()?.credential();
        let owner = Wallet::new()?.credential();
        let item = home(network.id, owner.id).link.item();
        let doc = Document {
            title: "Program".into(),
            description: "x".repeat(MAX_VALUE_BYTES),
            presentation: None,
            form: Form::OrderedList,
            entries: vec![],
        };
        let mut draft = doc.prepare(network.id, item, 1)?;
        let Content::Data(payload) = draft.record.content else {
            panic!("large selection must stream")
        };
        let root = Address::of(b"first");
        let previous = Some(Address::of(b"previous"));
        draft.record.content = Content::MerkleV1 {
            payload,
            root,
            previous,
        };
        let approved = draft.approval(network)?;
        draft.check(network, owner, approved)?;
        draft.record.content = Content::MerkleV1 {
            payload,
            root: Address::of(b"changed"),
            previous,
        };
        assert!(draft.check(network, owner, approved).is_err());
        draft.record.content = Content::MerkleV1 {
            payload,
            root,
            previous: None,
        };
        assert!(
            draft
                .check(network, owner, draft.approval(network)?)
                .is_err()
        );
        draft.record.content = Content::MerkleV1 {
            payload,
            root,
            previous,
        };
        draft.stream.as_mut().unwrap().push(b' ');
        assert!(draft.check(network, owner, approved).is_err());
        Ok(())
    }

    #[test]
    fn a_mirror_cannot_replace_an_exact_selection_or_extend_its_age() -> Result<()> {
        let fixture: Value = serde_json::from_str(include_str!("../../interop/publications.json"))?;
        let proof: Proof = serde_json::from_value(fixture["proof"].clone())?;
        let pin = proof.observation.body.release.as_ref().unwrap().pin.clone();
        let read = |pin| Observation {
            issuer: proof.route.issuer,
            target: Link::Revision(pin),
            evidence: Evidence::Edition(Box::new(proof.clone())),
            max_age: 50,
        };
        let mut history = History::default();
        let mut wrong = pin.clone();
        wrong.revision += 1;
        assert!(read(wrong).accept(&mut history, 1050).is_err());
        assert!(read(pin.clone()).accept(&mut history, 1051).is_err());
        assert_eq!(history, History::default());
        assert_eq!(read(pin.clone()).accept(&mut history, 1050)?, proof);
        assert_ne!(history, History::default());
        let mut content = vec![];
        copy_public(
            proof.route.issuer,
            &pin,
            &proof,
            |_| panic!("inline document"),
            &mut content,
        )?;
        let document: Document = serde_json::from_slice(&content)?;
        let draft = document.prepare(proof.route.issuer.id, pin.item, pin.revision - 1)?;
        let digest = draft.approval(proof.route.issuer)?;
        assert_ne!(
            digest,
            draft.approval(Wallet::for_id(proof.route.issuer.id)?.credential())?
        );
        assert_ne!(
            digest,
            document
                .prepare(proof.route.issuer.id, pin.item, pin.revision)?
                .approval(proof.route.issuer)?
        );
        Ok(())
    }

    #[test]
    fn retry_the_identical_seed_until_expiry_or_a_new_decision() -> Result<()> {
        let fixture: Value = serde_json::from_str(include_str!("../../interop/publications.json"))?;
        let prior: Proof = serde_json::from_value(fixture["proof"].clone())?;
        let network = prior.route.issuer;
        let target = publications::select(network.id, fixture["home"].as_str().unwrap())?;
        let key = |id: Id, seed: u8| {
            Wallet::from_json(&serde_json::to_vec(&json!({"id":id,"seed":vec![seed;32]}))?)
        };
        let irs = key(network.id, 5)?;
        let ids = key(prior.observation.issuer.id, 6)?;
        let mut next = prior.clone();
        let mut route = next.route.body;
        route.observed += 10;
        route.expires += 10;
        route.challenge = Id::new()?;
        let mut decision = next.observation.body;
        decision.observed += 10;
        decision.expires += 10;
        decision.challenge = route.challenge;
        next.route = irs.sign(route)?;
        next.observation = ids.sign(decision.clone())?;
        let retry =
            |current: &Proof, t| pending_seed(prior.clone(), current.clone(), network, &target, t);
        assert_eq!(retry(&next, 1020)?, prior);
        assert_eq!(retry(&next, 1300)?, next);
        decision.release = None;
        decision.sequence += 1;
        next.observation = ids.sign(decision)?;
        next.accepted = None;
        assert_eq!(retry(&next, 1020)?, next);
        Ok(())
    }
}
