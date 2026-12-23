//! A small grayscale photo format and two independently signed extensions.
use anyhow::{Result, ensure};
use client::ResourceClient;
use crypto::{Signed, Wallet};
use protocol::resources::{
    Collection, Content, Exact, Item, Link, MAX_PAGE, Query, Record, Reply, Request, Stored,
    versioned,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const PHOTO: &str = "media/photo/1";
pub const DEVELOPMENT: &str = "photography/development/1";
pub const RATING: &str = "reviews/rating/1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Photo {
    pub width: u16,
    pub height: u16,
    pub pixels: Vec<u8>,
    pub inline: BTreeMap<String, Vec<u8>>,
}

impl Photo {
    fn validate(&self) -> Result<()> {
        ensure!(
            self.width > 0
                && self.height > 0
                && self.pixels.len() == usize::from(self.width) * usize::from(self.height),
            "invalid grayscale image"
        );
        ensure!(
            self.inline
                .keys()
                .all(|name| versioned(name) && name.matches('/').count() >= 2),
            "expected namespaced inline schema"
        );
        Ok(())
    }

    pub fn sign(&self, signer: &Wallet, item: Item, revision: u64) -> Result<Signed<Record>> {
        self.validate()?;
        ensure!(
            signer.id() == item.collection.subject && revision > 0,
            "invalid photo revision"
        );
        signer.sign(Record {
            item,
            revision,
            schema: PHOTO.into(),
            content: Content::Value(serde_json::to_vec(self)?),
        })
    }
}

/// A basic viewer needs no connection to any extension provider.
pub struct View {
    pub photo: Photo,
    pub pin: Exact,
}

pub fn open<F: FnMut(Request) -> Result<Reply>>(
    client: &mut ResourceClient<F>,
    item: Item,
) -> Result<View> {
    let stored = client.read(item, PHOTO)?;
    let body = &stored.record.body;
    let Content::Value(bytes) = &body.content else {
        anyhow::bail!("expected inline photo")
    };
    let photo: Photo = serde_json::from_slice(bytes)?;
    photo.validate()?;
    let pin = Record::verify(
        &stored.record,
        stored.resolution.body.credential,
        item,
        PHOTO,
    )?;
    Ok(View { photo, pin })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Crop {
    pub left: u16,
    pub top: u16,
    pub width: u16,
    pub height: u16,
}

impl Crop {
    fn validate(&self, photo: &Photo) -> Result<()> {
        ensure!(
            self.width > 0
                && self.height > 0
                && self
                    .left
                    .checked_add(self.width)
                    .is_some_and(|x| x <= photo.width)
                && self
                    .top
                    .checked_add(self.height)
                    .is_some_and(|y| y <= photo.height),
            "crop outside image"
        );
        Ok(())
    }
}

impl View {
    /// This editor cannot transform opaque metadata when changing the pixels.
    pub fn crop(&self, owner: &Wallet, crop: &Crop) -> Result<Signed<Record>> {
        ensure!(
            self.photo.inline.is_empty(),
            "cannot preserve inline extension"
        );
        crop.validate(&self.photo)?;
        let pixels = self
            .photo
            .pixels
            .chunks_exact(usize::from(self.photo.width))
            .skip(usize::from(crop.top))
            .take(usize::from(crop.height))
            .flat_map(|row| {
                row.iter()
                    .skip(usize::from(crop.left))
                    .take(usize::from(crop.width))
                    .copied()
            })
            .collect();
        let next = self
            .pin
            .revision
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("photo revision exhausted"))?;
        Photo {
            width: crop.width,
            height: crop.height,
            pixels,
            inline: BTreeMap::new(),
        }
        .sign(owner, self.pin.item, next)
    }

    pub fn recipe(&self, owner: &Wallet, item: Item, crop: &Crop) -> Result<Signed<Record>> {
        crop.validate(&self.photo)?;
        extension(
            owner,
            item,
            DEVELOPMENT,
            Link::Revision(self.pin.clone()),
            crop,
        )
    }

    pub fn rate(&self, reviewer: &Wallet, item: Item, stars: u8) -> Result<Signed<Record>> {
        ensure!((1..=5).contains(&stars), "invalid rating");
        extension(
            reviewer,
            item,
            RATING,
            Link::Address {
                item: self.pin.item,
                schema: PHOTO.into(),
            },
            &stars,
        )
    }

    /// The caller selects a single authorized source. Retain the signed
    /// envelopes so consumers can attribute a rating to its author.
    pub fn extensions<F: FnMut(Request) -> Result<Reply>>(
        &self,
        client: &mut ResourceClient<F>,
        collection: Collection,
        schema: &str,
    ) -> Result<Vec<Stored>> {
        ensure!(matches!(schema, DEVELOPMENT | RATING), "unknown extension");
        let mut result = Vec::new();
        let mut after = None;
        loop {
            let page = client.list(Query {
                collection,
                linked_to: Some(self.pin.item),
                schema: Some(schema.into()),
                after,
                limit: MAX_PAGE,
            })?;
            for entry in page.records {
                let Content::Linked { target, value } = &entry.record.body.content else {
                    anyhow::bail!("missing extension target")
                };
                if !target.matches(&self.pin) {
                    continue;
                }
                match (schema, target) {
                    (DEVELOPMENT, Link::Revision(_)) => {
                        serde_json::from_slice::<Crop>(value)?.validate(&self.photo)?
                    }
                    (RATING, Link::Address { .. }) => ensure!(
                        (1..=5).contains(&serde_json::from_slice::<u8>(value)?),
                        "invalid rating"
                    ),
                    _ => anyhow::bail!("wrong extension link"),
                }
                result.push(entry);
            }
            if page.next.is_none() {
                return Ok(result);
            }
            after = page.next;
        }
    }
}

fn extension(
    owner: &Wallet,
    item: Item,
    schema: &str,
    target: Link,
    value: &impl Serialize,
) -> Result<Signed<Record>> {
    ensure!(
        owner.id() == item.collection.subject,
        "wrong extension author"
    );
    owner.sign(Record {
        item,
        revision: 1,
        schema: schema.into(),
        content: Content::Linked {
            target,
            value: serde_json::to_vec(value)?,
        },
    })
}
