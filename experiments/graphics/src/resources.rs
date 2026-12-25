//! One pending turn per guest. Only the host can resolve an approved edition.
use crate::{batch::Image, engine::Guest, package::digest, session::Owner};
use anyhow::{Context, Result, bail, ensure};
use crypto::Id;
use protocol::resources::{Link, address::ResourceAddress};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicU32, Ordering},
};

pub const MAP: &str = "maps/valley.bin";
pub const MILL: &str = "images/mill.rgba";
pub const CHUNK: usize = 1024;

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub address: String,
    pub sha256: String,
    pub size: usize,
    pub format: String,
    pub offline: bool,
}
pub type Catalog = BTreeMap<String, Asset>;

#[derive(Debug, PartialEq)]
pub enum Request {
    Read(String, usize),
    Texture(String),
    Ready,
    Failed,
}

impl Request {
    pub fn turn(guest: &mut Guest, event: &[u8]) -> Result<Self> {
        Self::parse(&guest.resource(event).map_err(anyhow::Error::msg)?)
    }
    fn parse(raw: &[u8]) -> Result<Self> {
        let (head, text) = raw.split_at_checked(5).context("short request")?;
        ensure!(text.len() <= 512, "long resource name");
        let name = std::str::from_utf8(text)?;
        let offset = u32::from_le_bytes(head[1..].try_into()?) as usize;
        Ok(match (head[0], name, offset) {
            (3, "", 0) => Self::Ready,
            (4, "", 0) => Self::Failed,
            (1, name, n) if !name.is_empty() => Self::Read(name.into(), n),
            (2, name, 0) if !name.is_empty() => Self::Texture(name.into()),
            _ => bail!("invalid resource request"),
        })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Access {
    Read,
    Present,
}

/// A host decision made for one exact pack, separate from its delivery.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Grant {
    pub owner: Owner,
    pub address: String,
    pub access: Access,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ticket(Id);

struct Pending {
    ticket: Ticket,
    grant: Grant,
    offset: usize,
    pack: Asset,
}

#[derive(Default)]
pub struct Broker {
    pending: Option<Pending>,
    image: Option<(Grant, Image)>,
}

impl Broker {
    pub fn begin(
        &mut self,
        owner: &Owner,
        catalog: &Catalog,
        request: Request,
        grant: &Grant,
    ) -> Result<Ticket> {
        ensure!(self.pending.is_none(), "another request is pending");
        let (name, offset, access, format) = match request {
            Request::Read(name, n) => (name, n, Access::Read, "data"),
            Request::Texture(name) => (name, 0, Access::Present, "rgba8"),
            _ => bail!("no resource requested"),
        };
        let pack = if name.starts_with("ids:") {
            catalog.values().find(|a| a.address == name)
        } else {
            catalog.get(&name)
        }
        .context("unknown resource")?;
        let address: ResourceAddress = pack.address.parse()?;
        ensure!(
            address.network == Some(owner.context.parse()?)
                && matches!(address.link, Link::Revision(_)),
            "wrong network or revision"
        );
        ensure!(
            grant.owner == *owner
                && grant.address == pack.address
                && grant.access == access
                && pack.format == format,
            "no access to this revision"
        );
        ensure!(pack.size <= 16 << 20 && offset < pack.size, "invalid range");
        let ticket = Ticket(Id::new()?);
        self.pending = Some(Pending {
            ticket,
            grant: grant.clone(),
            offset,
            pack: pack.clone(),
        });
        Ok(ticket)
    }

    pub fn cancel(&mut self, ticket: Ticket) -> Result<[u8; 1]> {
        ensure!(
            self.pending.as_ref().is_some_and(|p| p.ticket == ticket),
            "expired request"
        );
        self.pending = None;
        Ok([5])
    }

    pub fn finish(&mut self, ticket: Ticket, current: &Grant, bytes: &[u8]) -> Result<Vec<u8>> {
        ensure!(
            self.pending.as_ref().is_some_and(|p| p.ticket == ticket),
            "expired request"
        );
        let p = self.pending.take().unwrap();
        ensure!(p.grant == *current, "approval changed");
        ensure!(
            bytes.len() == p.pack.size && digest(bytes) == p.pack.sha256,
            "substituted bytes"
        );
        match current.access {
            Access::Read => {
                let end = bytes.len().min(p.offset + CHUNK);
                let mut event = vec![if end == bytes.len() { 2 } else { 1 }];
                event.extend_from_slice(&bytes[p.offset..end]);
                Ok(event)
            }
            Access::Present => {
                ensure!(bytes.len() == 8 * 8 * 4, "expected trial sprite");
                static NEXT: AtomicU32 = AtomicU32::new(1);
                #[allow(deprecated)]
                let handle = NEXT
                    .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |h| h.checked_add(1))
                    .map_err(|_| anyhow::anyhow!("exhausted handles"))?;
                let hash = p.pack.sha256.parse::<crypto::Address>()?;
                let image = Image::load(handle, 8, 8, bytes.to_vec(), hash.as_bytes())
                    .map_err(anyhow::Error::msg)?;
                self.image = Some((p.grant, image));
                Ok([&[3][..], &handle.to_le_bytes()].concat())
            }
        }
    }

    pub fn images(&self, current: &Grant) -> Result<&[Image]> {
        let (grant, image) = self.image.as_ref().context("missing texture")?;
        ensure!(grant == current, "stale texture");
        Ok(std::slice::from_ref(image))
    }
}

/// Scripted approval of one map and one texture. The source callback runs only
/// after the matching turn and grant. Keep the verified copy across chunks.
pub fn load(
    guest: &mut Guest,
    catalog: &Catalog,
    owner: &Owner,
    map_name: &str,
    runtime: bool,
    mut source: impl FnMut(&str, &str) -> Result<Vec<u8>>,
) -> Result<(Broker, Grant, usize)> {
    let grant = |key: &str, access| -> Result<Grant> {
        Ok(Grant {
            owner: owner.clone(),
            address: catalog.get(key).context("missing pack")?.address.clone(),
            access,
        })
    };
    let data = grant(map_name, Access::Read)?;
    let texture = grant(MILL, Access::Present)?;
    let mut start = vec![0];
    if runtime {
        start.extend_from_slice(data.address.as_bytes());
    }
    let mut request = Request::turn(guest, &start)?;
    let mut broker = Broker::default();
    let mut map = None;
    let mut chunks = 0;
    for _ in 0..32 {
        let (key, grant) = match request {
            Request::Ready => {
                broker.images(&texture)?;
                return Ok((broker, texture, chunks));
            }
            Request::Failed => bail!("guest rejected resource"),
            Request::Read(..) => (map_name, &data),
            Request::Texture(..) => (MILL, &texture),
        };
        let completion = (|| -> Result<Vec<u8>> {
            let ticket = broker.begin(owner, catalog, request, grant)?;
            if key == map_name {
                if map.is_none() {
                    map = Some(source(key, &grant.address)?);
                }
                chunks += 1;
                broker.finish(ticket, grant, map.as_ref().unwrap())
            } else {
                broker.finish(ticket, grant, &source(key, &grant.address)?)
            }
        })();
        match completion {
            Ok(event) => request = Request::turn(guest, &event)?,
            Err(error) => {
                ensure!(
                    Request::turn(guest, &[4])? == Request::Failed,
                    "expected terminal refusal"
                );
                return Err(error);
            }
        }
    }
    bail!("resource turn limit")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        batch::Frame,
        package::{Admission, install},
    };
    use crypto::Address;
    use protocol::resources::{Collection, Exact};
    const GAME: &[u8] = include_bytes!("../fixtures/river.pkg");
    const ALT: &[u8] = include_bytes!("../fixtures/alternate.pkg");
    const PLAIN: &[u8] = include_bytes!("../river/valley.bin");
    const PACKED: &[u8] = include_bytes!("../river/alternate.bin");
    const SPRITE: &[u8] = include_bytes!("../mill.rgba");

    fn example(pkg: &[u8], map: &[u8]) -> (Guest, Catalog, Owner) {
        let Admission::Graphics(app) =
            install(pkg, &["drawing/1", "resources/1", "ticks/1"], 1).unwrap()
        else {
            panic!()
        };
        let network = Id::new().unwrap();
        let owner = Owner {
            release: app.release,
            instance: 42,
            persona: "Jo".into(),
            context: network.to_string(),
        };
        let mut catalog = Catalog::new();
        for (name, bytes, format) in [(MAP, map, "data"), (MILL, SPRITE, "rgba8")] {
            let address = ResourceAddress {
                network: Some(network),
                link: Link::Revision(Exact {
                    item: Collection::named(network, "test").item(Address::of(name.as_bytes())),
                    revision: 1,
                    schema: "trial/pack/1".into(),
                    digest: Address::of(bytes),
                }),
            };
            catalog.insert(
                name.into(),
                Asset {
                    address: address.to_string(),
                    sha256: digest(bytes),
                    size: bytes.len(),
                    format: format.into(),
                    offline: true,
                },
            );
        }
        (app.program.start().unwrap(), catalog, owner)
    }

    #[test]
    fn reject_malformed_requests() {
        for raw in [
            &[0u8; 4][..],
            &[1; 518],
            &[1, 0, 0, 0, 0, 255],
            &[2, 1, 0, 0, 0, 45],
            &[3, 0, 0, 0, 0, 65],
            &[5; 5],
        ] {
            assert!(Request::parse(raw).is_err());
        }
    }

    #[test]
    fn two_map_encodings_and_two_routes() -> Result<()> {
        let mut expected = None;
        for (pkg, map) in [(GAME, PLAIN), (ALT, PACKED)] {
            for runtime in [false, true] {
                let (mut guest, catalog, owner) = example(pkg, map);
                let (broker, grant, count) =
                    load(&mut guest, &catalog, &owner, MAP, runtime, |name, _| {
                        Ok(if name == MAP { map } else { SPRITE }.to_vec())
                    })?;
                assert_eq!(count, map.len().div_ceil(CHUNK));
                let mut frames = vec![];
                for (k, a, b) in [(0, 0, 42), (3, 470, 285), (4, 2, 0)] {
                    let (state, batch) = guest.step(k, a, b, 0).unwrap();
                    let frame = Frame::decode(&batch, 800, 450, broker.images(&grant)?).unwrap();
                    frames.push((state, digest(&frame.paint())));
                }
                assert_eq!(frames[1].0, [1, 2, 0, 0, 80]);
                assert_eq!(frames[1], frames[2]);
                assert_eq!(&frames, expected.get_or_insert(frames.clone()));
                let mut other = grant.clone();
                other.owner.instance += 1;
                assert!(broker.images(&other).is_err());
            }
        }
        let (mut guest, catalog, owner) = example(ALT, PLAIN);
        assert!(
            load(&mut guest, &catalog, &owner, MAP, false, |_, _| Ok(
                PLAIN.to_vec()
            ))
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn reject_wrong_context_before_reading_and_allow_fresh_start() -> Result<()> {
        let (mut guest, catalog, mut owner) = example(GAME, PLAIN);
        let context = owner.context.clone();
        owner.context = Id::new()?.to_string();
        let failure = load(&mut guest, &catalog, &owner, MAP, true, |_, _| {
            panic!("unexpected read")
        });
        assert!(failure.is_err());
        owner.context = context;
        load(&mut guest, &catalog, &owner, MAP, true, |key, _| {
            Ok(if key == MAP { PLAIN } else { SPRITE }.to_vec())
        })?;
        Ok(())
    }

    #[test]
    fn refusal_and_late_replies() -> Result<()> {
        let (mut guest, catalog, owner) = example(GAME, PLAIN);
        let grant = Grant {
            owner: owner.clone(),
            address: catalog[MAP].address.clone(),
            access: Access::Read,
        };
        let mut broker = Broker::default();
        let request = Request::turn(&mut guest, &[0])?;
        let ticket = broker.begin(&owner, &catalog, request, &grant)?;
        let cancelled = broker.cancel(ticket)?;
        assert_eq!(Request::turn(&mut guest, &cancelled)?, Request::Failed);
        let new = broker.begin(&owner, &catalog, Request::turn(&mut guest, &[0])?, &grant)?;
        let mut replacement = grant.clone();
        replacement.owner.instance += 1;
        assert!(broker.finish(ticket, &replacement, PLAIN).is_err());
        let mut corrupt = PLAIN.to_vec();
        corrupt[19] ^= 1;
        assert!(broker.finish(new, &grant, &corrupt).is_err());
        assert_eq!(Request::turn(&mut guest, &[4])?, Request::Failed);
        for field in 0..6 {
            let ticket = broker.begin(&owner, &catalog, Request::Read(MAP.into(), 0), &grant)?;
            let mut other = grant.clone();
            match field {
                0 => other.owner.instance += 1,
                1 => other.owner.release.clear(),
                2 => other.owner.context.clear(),
                3 => other.owner.persona.clear(),
                4 => other.address = catalog[MILL].address.clone(),
                _ => other.access = Access::Present,
            }
            assert!(broker.finish(ticket, &other, PLAIN).is_err());
            assert!(broker.finish(ticket, &grant, PLAIN).is_err());
        }
        for name in [MILL.to_string(), catalog[MILL].address.clone()] {
            let mut image = Grant {
                owner: owner.clone(),
                address: catalog[MILL].address.clone(),
                access: Access::Present,
            };
            assert!(
                broker
                    .begin(&owner, &catalog, Request::Read(name.clone(), 0), &image)
                    .is_err()
            );
            image.access = Access::Read;
            assert!(
                broker
                    .begin(&owner, &catalog, Request::Read(name, 0), &image)
                    .is_err()
            );
        }
        Ok(())
    }
}
