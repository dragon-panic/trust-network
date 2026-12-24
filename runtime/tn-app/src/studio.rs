//! Trusted host for the private photography experiment. Only Selection and
//! Rectangle cross the worker interface. The host holds all resource pins.
use crate::kit::{self, Approval, Inspected, Rectangle, Selection};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use trust_network::{
    Address, Authority, Id, Signer,
    authorization::Permission,
    profiles,
    resources::{Content, Exact, Item, Link, Record, Stored},
};

pub const PHOTO: &str = "media/photo/1";
pub const RECIPE: &str = "photography/development/1";
const PROFILE: &str = "photography/1";
pub const DEFINITION: &str = "bb815343e2f7f53c794f580b37c3f515cc9f9906640efbdded3a87543ecbcb5c";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handler {
    release: Address,
    manual: bool,
    save: bool,
}

impl Handler {
    /// Match the local adapter's pinned vocabulary. Installation never
    /// registers this component as a remote service.
    pub fn find(package: &Inspected, approval: &Approval, schemas: &[&str]) -> Option<Self> {
        let m = &package.signed.body;
        if !package.authorized(approval) || m.actions != ["photography/1 Develop"] {
            return None;
        }
        let known = profiles::find(PROFILE)?;
        let hash = Address::of(&serde_json::to_vec(known).ok()?);
        if hash.to_string() != DEFINITION
            || !profiles::actions(schemas).any(|(name, op)| {
                name == PROFILE
                    && op.permission == Permission::Command("Develop".into())
                    && op.requires == [PHOTO]
                    && op.produces == [RECIPE]
            })
        {
            return None;
        }
        let allows = |right| m.capabilities.iter().any(|s| s == right);
        Some(Self {
            release: package.digest,
            manual: allows("manual-rectangle"),
            save: allows("propose-save"),
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Photo {
    pub width: u16,
    pub height: u16,
    pub pixels: Vec<u8>,
    pub inline: BTreeMap<String, Vec<u8>>,
}

impl Photo {
    pub fn check(&self) -> Result<()> {
        ensure!(
            self.width != 0
                && self.height != 0
                && self.pixels.len() == usize::from(self.width) * usize::from(self.height),
            "invalid grayscale frame"
        );
        Ok(())
    }

    pub fn rendition(&self, crop: Rectangle) -> Result<Self> {
        self.check()?;
        crop.check(self.width.into(), self.height.into())?;
        let pixels = self
            .pixels
            .chunks_exact(self.width as usize)
            .skip(crop.top as usize)
            .take(crop.height as usize)
            .flat_map(|row| {
                row.iter()
                    .skip(crop.left as usize)
                    .take(crop.width as usize)
            })
            .copied()
            .collect();
        Ok(Photo {
            width: crop.width.try_into()?,
            height: crop.height.try_into()?,
            pixels,
            inline: BTreeMap::new(),
        })
    }
}

struct Review {
    handle: Id,
    source: Exact,
    photo: Photo,
    crop: Option<Rectangle>,
}

#[derive(Default)]
pub struct Studio {
    preferred: BTreeMap<Id, Address>,
    active: Option<(Id, Handler)>,
    review: Option<Review>,
    pub reads: Vec<Item>,
    pub writes: Vec<Exact>,
}

impl Studio {
    pub fn launch(&mut self, persona: Id, handler: Handler, remember: bool) {
        self.close();
        self.active = Some((persona, handler));
        if remember {
            self.preferred.insert(persona, handler.release);
        }
    }
    pub fn preference(&self, persona: Id, candidates: &[Handler]) -> Option<Handler> {
        candidates
            .iter()
            .copied()
            .find(|h| self.preferred.get(&persona) == Some(&h.release))
    }
    pub fn close(&mut self) {
        self.active = None;
        self.review = None;
    }
    pub fn cancel(&mut self) {
        self.review = None;
    }
    fn read(
        &mut self,
        authority: &Authority,
        owner: &impl Signer,
        item: Item,
        schema: &str,
    ) -> Result<Stored> {
        ensure!(
            self.active.is_some_and(|(id, _)| id == owner.id())
                && item.collection.subject == owner.id(),
            "wrong persona"
        );
        let mut route = authority.open_collection(owner, item.collection)?;
        self.reads.push(item);
        route.client().read(item, schema)
    }

    /// A picker can supply only an IDS item. A new selection invalidates the
    /// previous handle even if the new read is denied.
    pub fn select(
        &mut self,
        authority: &Authority,
        owner: &impl Signer,
        item: Item,
        recipe: Option<&Exact>,
        approved: bool,
    ) -> Result<Id> {
        self.cancel();
        ensure!(approved, "selection declined");
        let stored = self.read(authority, owner, item, PHOTO)?;
        let source = Record::verify(
            &stored.record,
            stored.resolution.body.credential,
            item,
            PHOTO,
        )?;
        let Content::Value(data) = stored.record.body.content else {
            anyhow::bail!("expected inline photo")
        };
        let photo: Photo = serde_json::from_slice(&data)?;
        photo.check()?;
        let crop = if let Some(exact) = recipe {
            let saved = self.read(authority, owner, exact.item, RECIPE)?;
            exact.verify(&saved.record, saved.resolution.body.credential)?;
            let Content::Linked { target, value } = saved.record.body.content else {
                anyhow::bail!("missing linked source")
            };
            ensure!(
                target == Link::Revision(source.clone()),
                "source revision changed"
            );
            let crop: Rectangle = serde_json::from_slice(&value)?;
            crop.check(photo.width.into(), photo.height.into())?;
            Some(crop)
        } else {
            None
        };
        let handle = Id::new()?;
        self.review = Some(Review {
            handle,
            source,
            photo,
            crop,
        });
        Ok(handle)
    }
    fn reviewed(&self, handle: Id) -> Result<&Review> {
        self.review
            .as_ref()
            .filter(|r| r.handle == handle)
            .context("expired selection")
    }
    pub fn original(&self, handle: Id) -> Result<&Photo> {
        Ok(&self.reviewed(handle)?.photo)
    }

    pub fn input(&self, handle: Id, manual: Option<Rectangle>) -> Result<Selection> {
        let r = self.reviewed(handle)?;
        let (_, handler) = self.active.context("editor closed")?;
        ensure!(
            handler.manual || manual.is_none(),
            "editor takes no manual selection"
        );
        Ok(Selection {
            width: r.photo.width.into(),
            height: r.photo.height.into(),
            prior: r.crop,
            manual,
        })
    }
    pub fn preview(&self, handle: Id) -> Result<String> {
        let r = self.reviewed(handle)?;
        let width = r.photo.width.into();
        let height = r.photo.height.into();
        kit::preview(
            &r.photo.pixels,
            width,
            height,
            r.crop.unwrap_or(Rectangle {
                left: 0,
                top: 0,
                width,
                height,
            }),
        )
    }
    pub fn propose(&mut self, handle: Id, crop: Rectangle) -> Result<()> {
        let r = self.reviewed(handle)?;
        crop.check(r.photo.width.into(), r.photo.height.into())?;
        self.review.as_mut().unwrap().crop = Some(crop);
        Ok(())
    }

    /// A review can authorize one host write. Recheck the source against
    /// fresh placement, then link the precise bytes actually shown.
    pub fn save(
        &mut self,
        authority: &Authority,
        owner: &impl Signer,
        handle: Id,
        target: Item,
        kind: Save,
        approved: bool,
    ) -> Result<Exact> {
        self.reviewed(handle)?;
        let r = self.review.take().unwrap();
        ensure!(approved, "save declined");
        let (_, handler) = self.active.context("closed")?;
        ensure!(
            handler.save && target.collection.subject == owner.id(),
            "save unavailable"
        );
        let crop = r.crop.context("no recipe")?;
        let fresh = self.read(authority, owner, r.source.item, PHOTO)?;
        r.source
            .verify(&fresh.record, fresh.resolution.body.credential)?;
        let (schema, content) = match kind {
            Save::Recipe => (
                RECIPE,
                Content::Linked {
                    target: Link::Revision(r.source),
                    value: serde_json::to_vec(&crop)?,
                },
            ),
            Save::Rendition => {
                let image = r.photo.rendition(crop)?;
                (PHOTO, Content::Value(serde_json::to_vec(&image)?))
            }
        };
        let record = owner.sign(Record {
            item: target,
            revision: 1,
            schema: schema.into(),
            content,
        })?;
        let mut route = authority.open_collection(owner, target.collection)?;
        let revision = route.revision();
        let pin = route.client().submit(revision, record)?;
        self.writes.push(pin.clone());
        Ok(pin)
    }
}

#[derive(Clone, Copy)]
pub enum Save {
    Recipe,
    Rendition,
}

#[cfg(test)]
mod tests {
    #[test]
    fn expected_action_vocabulary() {
        let known = trust_network::profiles::find(super::PROFILE).unwrap();
        assert_eq!(
            trust_network::Address::of(&serde_json::to_vec(known).unwrap()).to_string(),
            super::DEFINITION
        );
    }
}
