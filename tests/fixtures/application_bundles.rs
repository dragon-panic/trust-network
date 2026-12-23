//! Reviewed packages and the sample publishers used by the Archive scenarios.
//! The host checks the signed distribution. These fixtures additionally pin
//! the guest bytes and capabilities expected for each simulated installation.
#[path = "catalog.rs"]
pub mod catalog;
use anyhow::{Context, Result, ensure};
use std::collections::BTreeMap;
use tn_app::kit::{INTERFACE, Inspected, Manifest, Part, PublicLink, SCHEMA, unpack};
use trust_network::{
    Address, Credential, Signer,
    cas::{
        Mode, Share,
        merkle::{self, Material},
    },
    directory::TrackerHint,
    resources::{Content, Exact, Item, Payload, Record},
};

const SQUARE: &[u8] = include_bytes!("../../applications/fixtures/square.tnapp");
const V13: &[u8] = include_bytes!("../../applications/fixtures/crop-previous.tnapp");
const V14: &[u8] = include_bytes!("../../applications/fixtures/crop.tnapp");

fn metadata(app: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    if app == "Panels" {
        (INTERFACE, "estimate/1", "estimate/1 Calculate", "parts")
    } else {
        (INTERFACE, "rectangle/1", "photography/1 Develop", "ramp")
    }
}

fn declaration(app: &str, version: &str) -> Result<(&'static [u8], Vec<String>)> {
    if app == "Panels" && version == "1.0" {
        return Ok((
            include_bytes!("../../applications/fixtures/panels.tnapp"),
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

/// The direct-file and IDS paths share the same byte validator. No executable,
/// host path, identity pin or ambient rights come from the package.
pub fn inspect(bytes: &[u8], publisher: Credential) -> Result<Inspected<'_>> {
    let inspected = unpack(bytes, publisher)?;
    let m = &inspected.signed.body;
    let (interface, state, action, asset) = metadata(&m.app);
    let (expected, features) = declaration(&m.app, &m.version)?;
    ensure!(
        m.interface == interface
            && m.state == state
            && m.actions == [action]
            && m.capabilities == features,
        "unsupported declaration"
    );
    ensure!(
        inspected.release == expected && m.parts[2].name == asset,
        "unapproved release"
    );
    Ok(inspected)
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
        Self::editor("Crop", include_bytes!("../../applications/crop/guide.md"))
    }
    pub fn square() -> Result<Self> {
        Self::editor(
            "Square",
            include_bytes!("../../applications/square/guide.md"),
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
                include_bytes!("../../guest-kit/wit-host/host.wit").to_vec(),
                &mut objects,
            )?,
            pack("parts", parts.into_bytes(), &mut objects)?,
            pack(
                "guide",
                include_bytes!("../../applications/panels/guide.md").to_vec(),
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
                include_bytes!("../../guest-kit/wit-host/host.wit").to_vec(),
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
        let release = pack("release", bytes.to_vec(), &mut objects)?;
        let parts = std::iter::once(&release).chain(&self.common);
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

#[test]
fn signed_update_reuses_dependencies_but_does_not_inherit_approval() -> Result<()> {
    use trust_network::{
        Id, Wallet,
        resources::{Collection, MAX_VALUE_BYTES},
    };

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
    assert_ne!(old.release, new.release);
    for r in [&v13, &v14] {
        assert!(r.file.len() > MAX_VALUE_BYTES);
        let link: PublicLink = serde_json::from_slice(&serde_json::to_vec(&r.link)?)?;
        let bytes = link.recover(dev.credential(), item, |h| Ok(r.objects[&h].clone()))?;
        assert_eq!(bytes, r.file);
        assert!(inspect(&bytes, Wallet::new()?.credential()).is_err());
        assert!(inspect(&bytes[..bytes.len() - 1], dev.credential()).is_err());
    }
    let mut unsupported = new.signed.body.clone();
    unsupported.interface = "tn:host@9.9.9".into();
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
