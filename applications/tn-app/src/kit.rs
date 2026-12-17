//! The local application trial's private package and public release link. Inspection
//! verifies data. Only the host can authorize a specific installed fixture.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use trust_network::{
    Address, Credential, Signed, Signer, Statement,
    cas::{
        Mode, Share,
        merkle::{self, Material},
    },
    data::Edition,
    directory::TrackerHint,
    resources::{Content, Exact, Item, Payload, Record},
};

pub const SCHEMA: &str = "trial/app-release/1";
pub const MAX_PACKAGE: usize = 2 * 1024 * 1024;
pub const INTERFACE: &str = "tn:trial/photo@0.1.0";
pub const SQUARE: &[u8] =
    include_bytes!("../../../experiments/local-applications/fixtures/square-1.0.wasm");
pub const V13: &[u8] =
    include_bytes!("../../../experiments/local-applications/fixtures/crop-1.3.wasm");
pub const V14: &[u8] =
    include_bytes!("../../../experiments/local-applications/fixtures/crop-1.4.wasm");

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub name: String,
    pub payload: Payload,
    pub root: Address,
}

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub app: String,
    pub version: String,
    pub interface: String,
    pub state: String,
    pub actions: Vec<String>,
    pub capabilities: Vec<String>,
    pub parts: Vec<Part>,
}
impl Statement for Manifest {
    const SCHEMA: &'static str = "trial/app-manifest/1";
}
impl Manifest {
    pub fn additions<'a>(&'a self, previous: &Self) -> Vec<&'a str> {
        self.capabilities
            .iter()
            .filter(|p| !previous.capabilities.contains(p))
            .map(String::as_str)
            .collect()
    }
}

fn metadata(app: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    if app == "Panels" {
        (
            "tn:trial/estimate@0.1.0",
            "estimate/1",
            "estimate/1 Calculate",
            "parts",
        )
    } else {
        (INTERFACE, "rectangle/1", "photography/1 Develop", "ramp")
    }
}

fn declaration(app: &str, version: &str) -> Result<(&'static [u8], Vec<String>)> {
    if app == "Panels" && version == "1.0" {
        return Ok((
            include_bytes!("../../../experiments/local-applications/fixtures/estimator-1.0.wasm"),
            vec![
                "unit-price".into(),
                "quantity".into(),
                "propose-stock".into(),
            ],
        ));
    }
    if app == "Square" && version == "1.0" {
        return Ok((
            SQUARE,
            vec![
                "dimensions".into(),
                "prior-recipe".into(),
                "propose-save".into(),
            ],
        ));
    }
    ensure!(app == "Crop", "unknown editor");
    let mut features = vec![
        "dimensions".into(),
        "prior-recipe".into(),
        "manual-rectangle".into(),
    ];
    let bytes = match version {
        "1.3" => V13,
        "1.4" => {
            features.push("propose-save".into());
            V14
        }
        _ => anyhow::bail!("unsupported editor release"),
    };
    Ok((bytes, features))
}

pub struct Inspected<'a> {
    pub signed: Signed<Manifest>,
    pub component: &'a [u8],
    pub digest: Address,
}

/// The direct-file and IDS paths share the same byte validator. No executable,
/// host path, identity pin or ambient rights come from the package.
pub fn inspect(bytes: &[u8], publisher: Credential) -> Result<Inspected<'_>> {
    ensure!(
        (8..=MAX_PACKAGE).contains(&bytes.len()) && &bytes[..4] == b"TNP1",
        "invalid package"
    );
    let n = u32::from_be_bytes(bytes[4..8].try_into()?) as usize;
    ensure!(n <= 16384 && n <= bytes.len() - 8, "oversized manifest");
    let signed: Signed<Manifest> = serde_json::from_slice(&bytes[8..8 + n])?;
    signed.verify(publisher)?;
    let m = &signed.body;
    let (interface, state, action, asset) = metadata(&m.app);
    let (expected, features) = declaration(&m.app, &m.version)?;
    ensure!(
        m.interface == interface
            && m.state == state
            && m.actions == [action]
            && m.capabilities == features,
        "unsupported declaration"
    );
    let mut rest = &bytes[8 + n..];
    ensure!(m.parts.len() == 5, "invalid part count");
    for (entry, name) in m
        .parts
        .iter()
        .zip(["component", "interface", asset, "guide", "example"])
    {
        ensure!(
            entry.name == name && entry.payload.length <= rest.len() as u64,
            "invalid package part"
        );
        let (part, next) = rest.split_at(entry.payload.length as usize);
        ensure!(
            entry.payload == Payload::of(part),
            "wrong {name} digest or length"
        );
        if name == "component" {
            ensure!(part == expected, "unapproved component");
        }
        rest = next;
    }
    ensure!(rest.is_empty(), "trailing package bytes");
    Ok(Inspected {
        signed,
        component: &bytes[8 + n..8 + n + expected.len()],
        digest: Address::of(bytes),
    })
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicLink {
    pub record: Signed<Record>,
    pub material: Material,
    pub tracker: TrackerHint,
}
impl PublicLink {
    pub fn pin(&self, publisher: Credential, item: Item) -> Result<Exact> {
        let pin = Record::verify(&self.record, publisher, item, SCHEMA)?;
        ensure!(
            self.record.body.content.manifest() == Some(self.material.root),
            "substituted package root"
        );
        Ok(pin)
    }
    pub fn recover(
        &self,
        publisher: Credential,
        item: Item,
        mut get: impl FnMut(Address) -> Result<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        let pin = self.pin(publisher, item)?;
        let mut edition = Edition::open(
            &pin,
            &self.record,
            publisher,
            &serde_json::to_vec(&self.material)?,
        )?;
        ensure!(
            edition.payload().length <= MAX_PACKAGE as u64,
            "package too large"
        );
        let mut bytes = Vec::new();
        let mut parent = None;
        edition.copy(
            |h| {
                let data = get(h)?;
                if h == self.material.root {
                    parent = Some(merkle::Node::root(h, &data)?);
                }
                Ok(data)
            },
            &mut bytes,
        )?;
        ensure!(edition.verified(), "incomplete edition");
        let checked = inspect(&bytes, publisher)?;
        let node = parent.context("missing package manifest")?;
        ensure!(
            node.joined()
                && node.children().len() == 6
                && checked
                    .signed
                    .body
                    .parts
                    .iter()
                    .zip(&node.children()[1..])
                    .all(|(part, edge)| part.root == edge.hash),
            "substituted dependency"
        );
        Ok(bytes)
    }
}

pub(crate) type Objects = BTreeMap<Address, Vec<u8>>;
pub(crate) struct Source {
    info: Part,
    access: Share,
    data: Vec<u8>,
}
pub(crate) fn pack(name: &str, data: Vec<u8>, store: &mut Objects) -> Result<Source> {
    let payload = Payload::of(&data);
    let (access, _) = merkle::pack(&data[..], payload.length, Mode::Small, |h, b| {
        store.insert(h, b.to_vec());
        Ok(())
    })?;
    Ok(Source {
        info: Part {
            name: name.into(),
            payload,
            root: access.root,
        },
        access,
        data,
    })
}

/// One public dependency set can serve several revisions. Do not reuse its
/// keys for private material or for a release with a narrower audience.
pub struct Project {
    app: &'static str,
    common: Vec<Source>,
    objects: Objects,
}

pub struct Release {
    pub link: PublicLink,
    pub file: Vec<u8>,
    pub objects: Objects,
}

impl Project {
    pub fn sample() -> Result<Self> {
        Self::editor(
            "Crop",
            include_bytes!("../../../experiments/local-applications/crop/guide.md"),
        )
    }
    pub fn square() -> Result<Self> {
        Self::editor(
            "Square",
            include_bytes!("../../../experiments/local-applications/square/guide.md"),
        )
    }
    pub fn estimator() -> Result<Self> {
        let mut objects = Objects::new();
        let parts = (0..3072)
            .map(|i| format!("{i},Panel {i}\n"))
            .collect::<String>();
        let common = vec![
            pack(
                "interface",
                include_bytes!(
                    "../../../experiments/local-applications/wit-estimator/estimate.wit"
                )
                .to_vec(),
                &mut objects,
            )?,
            pack("parts", parts.into_bytes(), &mut objects)?,
            pack(
                "guide",
                include_bytes!("../../../experiments/local-applications/estimator/guide.md")
                    .to_vec(),
                &mut objects,
            )?,
            pack(
                "example",
                br#"{"part":7,"quantity":3}"#.to_vec(),
                &mut objects,
            )?,
        ];
        Ok(Self {
            app: "Panels",
            common,
            objects,
        })
    }
    fn editor(app: &'static str, guide: &[u8]) -> Result<Self> {
        let mut objects = Objects::new();
        let common = vec![
            pack(
                "interface",
                include_bytes!("../../../experiments/local-applications/wit-photo/photo.wit")
                    .to_vec(),
                &mut objects,
            )?,
            pack(
                "ramp",
                (0..128 * 128).map(|i| (i / 128 + i % 128) as u8).collect(),
                &mut objects,
            )?,
            pack("guide", guide.to_vec(), &mut objects)?,
            pack(
                "example",
                br#"{"left":16,"top":24,"width":64,"height":64}"#.to_vec(),
                &mut objects,
            )?,
        ];
        Ok(Self {
            app,
            common,
            objects,
        })
    }

    pub fn build(
        &self,
        signer: &impl Signer,
        item: Item,
        version: &str,
        previous: Option<&Exact>,
        tracker: TrackerHint,
    ) -> Result<Release> {
        let (bytes, capabilities) = declaration(self.app, version)?;
        let mut objects = self.objects.clone();
        let component = pack("component", bytes.to_vec(), &mut objects)?;
        let parts = std::iter::once(&component).chain(&self.common);
        let (interface, state, action, _) = metadata(self.app);
        let signed = signer.sign(Manifest {
            app: self.app.into(),
            version: version.into(),
            interface: interface.into(),
            state: state.into(),
            actions: vec![action.into()],
            capabilities,
            parts: parts.clone().map(|p| p.info.clone()).collect(),
        })?;
        let raw = serde_json::to_vec(&signed)?;
        let header = pack(
            "header",
            [b"TNP1".as_slice(), &(raw.len() as u32).to_be_bytes(), &raw].concat(),
            &mut objects,
        )?;
        assemble(
            signer,
            item,
            SCHEMA,
            previous,
            tracker,
            objects,
            std::iter::once(&header).chain(parts),
        )
    }
}

pub(crate) fn assemble<'a>(
    signer: &impl Signer,
    item: Item,
    schema: &str,
    previous: Option<&Exact>,
    tracker: TrackerHint,
    mut objects: Objects,
    sources: impl Iterator<Item = &'a Source>,
) -> Result<Release> {
    ensure!(
        item.collection.subject == signer.id()
            && previous.is_none_or(|p| p.item == item && p.schema == schema),
        "unrelated publication"
    );
    let mut file = vec![];
    let mut spans = vec![];
    let mut streams = vec![];
    for source in sources {
        file.extend(&source.data);
        spans.push((source.access.root, source.info.payload.length));
        streams.push(source.access.clone());
    }
    let mut extra = Objects::new();
    let boundary = merkle::join(
        &spans,
        |h| Ok(objects[&h].clone()),
        |h, b| {
            extra.insert(h, b.to_vec());
            Ok(())
        },
    )?;
    objects.extend(extra);
    let material = Material {
        root: boundary.root,
        boundaries: vec![boundary],
        streams,
    };
    let revision = previous
        .map_or(0, |p| p.revision)
        .checked_add(1)
        .context("revision exhausted")?;
    let record = signer.sign(Record {
        item,
        schema: schema.into(),
        revision,
        content: Content::MerkleV1 {
            payload: Payload::of(&file),
            root: material.root,
            previous: previous.map(|p| p.digest),
        },
    })?;
    Ok(Release {
        link: PublicLink {
            record,
            material,
            tracker,
        },
        file,
        objects,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rectangle {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}
impl Rectangle {
    pub fn check(&self, width: u32, height: u32) -> Result<()> {
        ensure!(
            self.width != 0
                && self.height != 0
                && self
                    .left
                    .checked_add(self.width)
                    .is_some_and(|x| x <= width)
                && self
                    .top
                    .checked_add(self.height)
                    .is_some_and(|y| y <= height),
            "crop outside reviewed revision"
        );
        Ok(())
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub width: u32,
    pub height: u32,
    pub prior: Option<Rectangle>,
    pub manual: Option<Rectangle>,
}

/// An installation decision identifies one verified package at one home.
/// Reopening a different revision requires a new decision.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    publisher: Credential,
    package: Address,
    permissions: Vec<String>,
}

impl Inspected<'_> {
    pub fn approve(&self, permissions: &[String]) -> Result<Approval> {
        ensure!(
            permissions == self.signed.body.capabilities,
            "review requested permissions"
        );
        Ok(Approval {
            publisher: self.signed.issuer,
            package: self.digest,
            permissions: permissions.to_vec(),
        })
    }
    pub fn authorized(&self, approval: &Approval) -> bool {
        approval.publisher == self.signed.issuer
            && approval.package == self.digest
            && approval.permissions == self.signed.body.capabilities
    }
}

/// A small synthetic grayscale image kept by the host.
pub fn private_fixture() -> Vec<u8> {
    (0_i32..96)
        .flat_map(|y| {
            (0_i32..128).map(move |x| {
                if (x - 42).pow(2) + (y - 32).pow(2) < 196 {
                    245
                } else if y > 58 - (x - 83).abs() / 3 {
                    50
                } else {
                    (100 + y) as u8
                }
            })
        })
        .collect()
}

pub fn preview(pixels: &[u8], width: u32, height: u32, crop: Rectangle) -> Result<String> {
    crop.check(width, height)?;
    ensure!(
        u64::from(width) * u64::from(height) == pixels.len() as u64,
        "invalid grayscale frame"
    );
    let mut output = String::new();
    for y in (crop.top..crop.top + crop.height).step_by(crop.height.div_ceil(12) as usize) {
        for x in (crop.left..crop.left + crop.width).step_by(crop.width.div_ceil(32) as usize) {
            let value = pixels[y as usize * width as usize + x as usize];
            output.push(b" .:-=+*#%@"[value as usize * 9 / 255] as char);
        }
        output.push('\n');
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_network::{
        Id, Wallet,
        resources::{Collection, MAX_VALUE_BYTES},
    };

    #[test]
    fn signed_update_reuses_dependencies_but_does_not_inherit_approval() -> Result<()> {
        let project = Project::sample()?;
        let dev = Wallet::new()?;
        let item = Collection::named(dev.id(), "apps").item(Address::of(b"crop"));
        let tracker = TrackerHint {
            primary: Id::new()?,
            busy: None,
        };
        let v13 = project.build(&dev, item, "1.3", None, tracker.clone())?;
        let pin = v13.link.pin(dev.credential(), item)?;
        let mut v14 = project.build(&dev, item, "1.4", Some(&pin), tracker)?;
        let old = inspect(&v13.file, dev.credential())?;
        let new = inspect(&v14.file, dev.credential())?;
        let original = old.approve(&old.signed.body.capabilities)?;
        assert!(old.authorized(&original));
        assert!(!new.authorized(&original));
        assert!(new.approve(&old.signed.body.capabilities).is_err());
        assert_eq!(
            new.signed.body.additions(&old.signed.body),
            ["propose-save"]
        );
        assert_eq!(&old.signed.body.parts[1..], &new.signed.body.parts[1..]);
        assert_ne!(old.component, new.component);
        for r in [&v13, &v14] {
            assert!(r.file.len() > MAX_VALUE_BYTES);
            let link: PublicLink = serde_json::from_slice(&serde_json::to_vec(&r.link)?)?;
            let bytes = link.recover(dev.credential(), item, |h| Ok(r.objects[&h].clone()))?;
            assert_eq!(bytes, r.file);
            assert!(inspect(&bytes, Wallet::new()?.credential()).is_err());
            assert!(inspect(&bytes[..bytes.len() - 1], dev.credential()).is_err());
        }
        let mut unsupported = new.signed.body.clone();
        unsupported.interface = "tn:trial/photo@9.9.9".into();
        let header = serde_json::to_vec(&dev.sign(unsupported)?)?;
        let mut tampered = v14.file.clone();
        let pos = 8 + u32::from_be_bytes(tampered[4..8].try_into()?) as usize;
        let altered = [
            b"TNP1".as_slice(),
            &(header.len() as u32).to_be_bytes(),
            &header,
            &tampered[pos..],
        ]
        .concat();
        assert_eq!(
            inspect(&altered, dev.credential())
                .err()
                .unwrap()
                .to_string(),
            "unsupported declaration"
        );
        tampered[pos] ^= 1;
        assert!(inspect(&tampered, dev.credential()).is_err());
        v14.link.material.root = v13.link.material.root;
        assert!(
            v14.link
                .recover(dev.credential(), item, |_| panic!())
                .is_err()
        );
        Ok(())
    }
}
