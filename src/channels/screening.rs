//! A workshop may retain and screen exactly one signed edition. Channel
//! readership, an item grant and the Archive agreement expire independently.
use crate::{
    Address, Authority, Credential, Id, Result, Signed, Signer, Statement,
    archive::{self, Block, Receipt, Retention, graph},
    channel::{Action, Channel, EVENT, Event, Kind, Pin, Reply, Request},
    data::Edition,
    publications::work,
    resources::{Collection, Exact, Item, Record, Stored, private},
};
use anyhow::{Context, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    time::{SystemTime, UNIX_EPOCH},
};

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Consent {
    pub channel: Channel,
    pub post: Pin,
    pub edition: Exact,
    pub archive: Credential,
    pub agreement: Id,
    /// Exclusive, as in the Archive receipt.
    pub through: u64,
    pub material: Address,
}

impl Statement for Consent {
    const SCHEMA: &'static str = "tn/channel-screening/1";
}

impl Consent {
    pub fn item(author: Id, work: Id) -> Result<Item> {
        Ok(Collection::named(author, Self::SCHEMA)
            .item(Address::of(&serde_json::to_vec(&(Self::SCHEMA, work))?)))
    }

    // This describes a local traversal. No paid graph order is dispatched.
    fn graph(&self, root: Address) -> graph::Request {
        graph::Request {
            operation: self.agreement,
            buyer: self.channel.network,
            root,
            selection: graph::Selection::Whole,
            ceiling: 0,
            deadline: self.through,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub consent: Signed<Consent>,
    pub post: Stored,
    pub edition: Signed<Record>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Screening {
    pub release: Release,
    pub receipt: Signed<Receipt>,
}

impl Release {
    pub fn key_item(&self) -> Result<Item> {
        Ok(
            Collection::named(self.consent.body.channel.network.id, Consent::SCHEMA)
                .item(self.consent.reference()?),
        )
    }

    pub fn verify(&self, channel: Channel, at: u64) -> Result<Address> {
        let c = &self.consent.body;
        let h = Event::decode(&self.post.record)?.header;
        let Kind::Post { work, revision, .. } = h.kind else {
            anyhow::bail!("expected a post")
        };
        ensure!(
            c.channel == channel
                && h.channel == channel
                && h.attachment.is_none()
                && c.post == Event::pin(&self.post.record)?
                && at < c.through,
            "unrelated or expired screening"
        );
        let original = self
            .post
            .resolution
            .body
            .assignment
            .as_ref()
            .context("missing source assignment")?;
        self.post
            .verify(channel.network, original.locator.ids, h.item()?, EVENT)?;
        let author = self.post.record.issuer;
        self.consent.verify(author)?;
        c.edition.verify(&self.edition, author)?;
        ensure!(
            c.edition.schema == work::WEBM
                && c.edition.revision == revision
                && c.edition.item == Consent::item(author.id, work)?
                && (1..=graph::MAX_BYTES).contains(&work::size(&self.edition.body)?),
            "wrong screening edition"
        );
        self.edition
            .body
            .content
            .manifest()
            .context("missing screening root")
    }

    fn check_objects(
        &self,
        channel: Channel,
        at: u64,
        material: &[u8],
        objects: &BTreeMap<Address, Vec<u8>>,
    ) -> Result<(Retention, Vec<u8>)> {
        let root = self.verify(channel, at)?;
        let c = &self.consent.body;
        ensure!(Address::of(material) == c.material, "wrong screening key");
        let mut edition =
            Edition::open(&c.edition, &self.edition, self.post.record.issuer, material)?;
        let get = |hash| {
            objects
                .get(&hash)
                .cloned()
                .context("missing screening object")
        };
        let verified = c.graph(root).verify(get)?;
        ensure!(
            objects.len() == verified.blocks.len(),
            "extra screening objects"
        );
        let wanted = Retention {
            agreement: c.agreement,
            customer: channel.network.id,
            through: c.through,
            blocks: verified
                .blocks
                .into_iter()
                .map(|(hash, bytes)| Block { hash, bytes })
                .collect(),
        };
        wanted.bytes()?;
        let mut video = Vec::new();
        edition.copy(get, &mut video)?;
        ensure!(edition.verified(), "unverified screening");
        Ok((wanted, video))
    }

    /// The host persists the consent and exact deposit identity before
    /// dispatch. A retry asks the Archive for the original receipt.
    pub fn retain(
        &self,
        authority: &Authority,
        workshop: &impl Signer,
        channel: Channel,
        material: &[u8],
        objects: &BTreeMap<Address, Vec<u8>>,
    ) -> Result<Screening> {
        ensure!(
            authority.issuer == channel.network && workshop.credential() == channel.network,
            "workshop signer required"
        );
        let (wanted, _) = self.check_objects(channel, now()?, material, objects)?;
        let archive = self.consent.body.archive;
        let receipts = archive::open(authority, workshop, archive)?.deposit(
            wanted.agreement,
            objects,
            wanted.through,
        )?;
        let [receipt] = receipts.as_slice() else {
            anyhow::bail!("expected one complete inventory")
        };
        Receipt::check(receipt, archive, &wanted)?;
        Ok(Screening {
            release: self.clone(),
            receipt: receipt.clone(),
        })
    }
}

impl Screening {
    /// Verify saved evidence and objects. A saved key does not establish a
    /// fresh reader permission. Use play for an online opening.
    pub fn verify_copy(
        &self,
        channel: Channel,
        at: u64,
        material: &[u8],
        objects: &BTreeMap<Address, Vec<u8>>,
    ) -> Result<Vec<u8>> {
        let (wanted, bytes) = self.release.check_objects(channel, at, material, objects)?;
        Receipt::check(&self.receipt, self.release.consent.body.archive, &wanted)?;
        Ok(bytes)
    }

    /// Only the workshop control and key item, plus the selected Archive,
    /// are needed after an author's provider disappears.
    pub fn play(
        &self,
        authority: &Authority,
        reader: &impl Signer,
        channel: Channel,
    ) -> Result<Vec<u8>> {
        ensure!(authority.issuer == channel.network, "wrong workshop");
        let root = self.release.verify(channel, now()?)?;
        let c = &self.release.consent.body;
        let inventory = &self.receipt.body.inventory;
        Receipt::check(&self.receipt, c.archive, inventory)?;
        ensure!(
            inventory.agreement == c.agreement
                && inventory.customer == channel.network.id
                && inventory.through == c.through
                && inventory.bytes()? <= graph::MAX_BYTES
                && inventory.block(root).is_ok(),
            "wrong screening agreement"
        );
        let commitment = Event::decode(&self.release.post.record)?.header.key;
        let Reply::Opened { key, .. } = authority.channel_request(
            reader,
            None,
            &Request {
                channel,
                action: Action::Open {
                    key: Some(commitment),
                },
            },
        )?
        else {
            anyhow::bail!("screening key unavailable")
        };
        let item = self.release.key_item()?;
        let stored = authority
            .open_item_read(reader, item)?
            .client()
            .read(item, private::SCHEMA)?;
        ensure!(
            stored.record.issuer == channel.network && stored.record.body.revision == 1,
            "wrong workshop key record"
        );
        let material = private::decrypt(&key, &stored.record.body, Consent::SCHEMA)?;
        ensure!(
            Address::of(&material) == c.material,
            "wrong screening material"
        );
        let mut supplier = archive::open(authority, reader, c.archive)?;
        let mut objects = BTreeMap::new();
        // A supplier's receipt cannot direct the reader to fetch unrelated
        // objects. Traverse the author's manifest from its signed root.
        c.graph(root).verify(|hash| {
            let block = inventory.block(hash)?;
            let bytes = supplier.buy(hash)?;
            ensure!(Block::of(&bytes)? == block, "wrong screening object");
            objects.insert(hash, bytes.clone());
            Ok(bytes)
        })?;
        self.verify_copy(channel, now()?, &material, &objects)
    }
}
