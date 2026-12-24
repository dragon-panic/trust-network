use super::{
    World,
    archive_trade::start,
    block_market::provision_role,
    record_directory::consumer,
    resource_operators::{FIRST, Operators},
};
use anyhow::{Result, ensure};
use cucumber::then;
use serde_json::json;
use service_host::directory_host::{self, Enrollment};
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};
use trust_network::{
    Address, Id, Wallet, archive,
    authorization::{Grant, Rights},
    cas, profiles,
    resolution::Registration,
    resources::{
        Collection, Content, Data, Link, Payload, Record, Target, address::ResourceAddress,
    },
};

pub(super) struct Resource {
    pub(super) address: ResourceAddress,
    key: [u8; 32],
    bytes: Vec<u8>,
    pub(super) sealed: Vec<u8>,
    pub(super) index: Address,
}

pub(super) fn publish(
    ops: &Operators,
    origin: &Wallet,
    collection: Collection,
    name: &str,
    bytes: Vec<u8>,
    key: [u8; 32],
    inventory: &mut BTreeMap<Address, Vec<u8>>,
) -> Result<Resource> {
    let sealed = crypto::aead::seal(&key, b"resource", &bytes)?;
    let payload = Payload::of(&sealed);
    let record = ops.mira.sign(Record {
        item: collection.item(Address::of(name.as_bytes())),
        schema: "artifact/encrypted/1".into(),
        revision: 1,
        content: Content::Data(payload),
    })?;
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    let revision = route.revision();
    let pin = route.client().submit_data(revision, record, &sealed[..])?;
    let (root, _) = cas::pack(
        &sealed[..],
        payload.length,
        &[],
        cas::Mode::Small,
        |hash, ciphertext| {
            inventory.insert(hash, ciphertext.to_vec());
            Ok(())
        },
    )?;
    let index = root.root;
    let lab = service_host::Network::open(&ops.root.join(FIRST))?;
    let host = lab.wallet("ids")?;
    identity::collections::Collections::new(&lab.providers, &host, ops.network.credential())
        .set_source(
            &pin,
            payload,
            &Data::ArchiveLink {
                service: origin.id(),
                root,
            },
        )?;
    Ok(Resource {
        index,
        address: ResourceAddress {
            network: Some(ops.network.id()),
            link: Link::Revision(pin),
        },
        key,
        bytes,
        sealed,
    })
}

#[derive(serde::Serialize, serde::Deserialize, Debug, PartialEq)]
struct PublicLink {
    link: String,
    key: [u8; 32],
}

impl From<&Resource> for PublicLink {
    fn from(resource: &Resource) -> Self {
        Self {
            link: resource.address.to_string(),
            key: resource.key,
        }
    }
}

fn fetch(
    root: &Path,
    program: &Path,
    reader: &str,
    address: &str,
    supplier: Id,
) -> Result<Vec<u8>> {
    let result = Command::new(program)
        .current_dir(root)
        .args([
            "network/attachment.json",
            "--item",
            reader,
            address,
            &supplier.to_string(),
        ])
        .output()?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(result.stdout)
}

fn outside(
    root: &Path,
    program: &Path,
    reader: &str,
    resource: &Resource,
    supplier: Id,
) -> Result<()> {
    let sealed = fetch(
        root,
        program,
        reader,
        &resource.address.to_string(),
        supplier,
    )?;
    ensure!(
        sealed == resource.sealed
            && crypto::aead::open(&resource.key, b"resource", &sealed)? == resource.bytes,
        "resource content changed"
    );
    Ok(())
}

#[then(
    "after the origin leaves a reader recovers all four resources and a visitor can follow both applications to the library but cannot read the recording"
)]
fn recover(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let x = Wallet::new()?;
    let y = Wallet::new()?;
    let z = Wallet::new()?;
    let ads = Wallet::new()?;
    let lee = Wallet::new()?;
    let visitor = Wallet::new()?;
    let readers = [&lee, &visitor];
    let reader_proof = |w: &&Wallet| {
        w.sign(Registration {
            network: ops.network.id(),
            recovery: ops.network.credential(),
        })
    };
    directory_host::enroll(
        &ops.root.join("network"),
        Enrollment {
            participants: readers.iter().map(reader_proof).collect::<Result<_>>()?,
            identity: None,
            permissions: readers
                .iter()
                .flat_map(|w| {
                    [
                        (w.id(), ops.network.id()),
                        (w.id(), ops.locator(FIRST).ids.id),
                    ]
                })
                .collect(),
        },
    )?;
    let root = ops.root.clone();
    for (name, wallet) in [("jo", &ops.jo), ("lee", &lee), ("visitor", &visitor)] {
        store::save(&root.join(name), wallet)?;
    }
    provision_role(ops, "x", "archive", &x, &[ops.jo.id(), z.id()])?;
    provision_role(ops, "y", "archive", &y, &[ops.mira.id(), x.id()])?;
    provision_role(ops, "z", "archive", &z, &[lee.id(), visitor.id()])?;
    provision_role(ops, "ads", "directory", &ads, &[x.id(), z.id()])?;
    let directory = start(ops, "ads", "directory", &[])?;
    let origin = start(ops, "y", "archive", &[])?;
    store::save(
        &root.join("first"),
        &json!({"upstreams":[y.id().to_string()],
        "publish":[ads.id().to_string()],"ttl":3600,"max_block_bytes":4096,"concurrency":4}),
    )?;
    store::save(
        &root.join("next"),
        &json!({"upstreams":[],"lookup":[ads.id().to_string()],
        "ttl":3600,"max_block_bytes":4096,"concurrency":4}),
    )?;
    let first = start(ops, "x", "archive", &["--distribution", "first"])?;
    let collection = Collection::named(ops.mira.id(), "releases");
    ops.define(
        &ops.mira,
        collection,
        vec!["artifact/encrypted/1".into()],
        FIRST,
    )?;
    let mut blocks = BTreeMap::new();
    let library = publish(
        ops,
        &y,
        collection,
        "library",
        b"export const rate = 44100;".to_vec(),
        [11; 32],
        &mut blocks,
    )?;
    let package = |name: &str| {
        serde_json::to_vec(&json!({"name":name,"library":PublicLink::from(&library),
        "main":"import { rate } from 'library'; export default rate;"}))
    };
    let a = publish(
        ops,
        &y,
        collection,
        "listen",
        package("listen")?,
        [12; 32],
        &mut blocks,
    )?;
    let b = publish(
        ops,
        &y,
        collection,
        "edit",
        package("edit")?,
        [13; 32],
        &mut blocks,
    )?;
    let film = publish(
        ops,
        &y,
        collection,
        "recording",
        (0..18000).map(|n| (n % 251) as u8).collect(),
        [14; 32],
        &mut blocks,
    )?;
    let all = [&library, &a, &b, &film];
    let receipts = archive::open(&ops.authority, &ops.mira, y.credential())?.deposit(
        Id::new()?,
        &blocks,
        u64::MAX,
    )?;
    assert_eq!(
        receipts.iter().map(|r| r.body.bytes).sum::<u64>(),
        blocks.len() as u64 * 4096
    );
    store::save(
        &root.join("public-links"),
        &[PublicLink::from(&a), PublicLink::from(&b)],
    )?;
    for actor in [&ops.jo, &lee, &visitor] {
        ops.directory.permit_lookup(
            &ops.network,
            trust_network::Id::new()?,
            collection,
            actor.id(),
            true,
        )?;
        for r in all
            .iter()
            .take(if actor.id() == visitor.id() { 3 } else { 4 })
        {
            let target = Target::Item(r.address.link.item());
            let grant = ops.mira.sign(Grant {
                issuance: Id::new()?,
                network: ops.network.credential(),
                subject: actor.id().into(),
                service: ops.locator(FIRST).ids.id,
                profile: profiles::IDS.into(),
                scope: target.scope()?,
                rights: Rights::Direct(vec![target.read()]),
                through: u64::MAX,
            })?;
            ops.authority
                .open_collection(&ops.mira, collection)?
                .client()
                .grant(target, grant)?;
        }
    }
    let program = consumer()?;
    for r in all {
        outside(&root, &program, "jo", r, x.id())?;
    }
    drop(origin);
    fs::remove_file(root.join("jo"))?;
    let catalog = records::Directory::at(&root.join("ads/directory/providers"), ops.network.id());
    let start_time = Instant::now();
    for &hash in blocks.keys() {
        while catalog
            .lookup(
                archive::availability_key(hash),
                None,
                std::time::UNIX_EPOCH.elapsed()?.as_secs(),
            )?
            .records
            .is_empty()
        {
            ensure!(
                start_time.elapsed() < Duration::from_secs(45),
                "publication timeout"
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    let next = start(ops, "z", "archive", &["--distribution", "next"])?;
    for r in all {
        outside(&root, &program, "lee", r, z.id())?;
    }
    let dispatch = |home: &str, owner: &Wallet| {
        ::archive::Market::at(&root.join(home).join("archive/providers"), owner, 1 << 30)
            .dispatched_bytes()
    };
    let payload = blocks.len() as u64 * 4096;
    assert_eq!(dispatch("y", &y)?, payload);
    assert_eq!(dispatch("x", &x)?, 2 * payload);
    drop((first, directory));
    // The visitor receives only the two application links. Resolve the
    // shared dependency once, using the pin and key inside both packages.
    let open_public = |link: &PublicLink| -> Result<Vec<u8>> {
        let sealed = fetch(&root, &program, "visitor", &link.link, z.id())?;
        crypto::aead::open(&link.key, b"resource", &sealed)
    };
    #[derive(serde::Deserialize)]
    struct Package {
        name: String,
        library: PublicLink,
    }
    let links: [PublicLink; 2] = store::load(&root.join("public-links"))?;
    let listen: Package = serde_json::from_slice(&open_public(&links[0])?)?;
    let edit: Package = serde_json::from_slice(&open_public(&links[1])?)?;
    assert_eq!(listen.name, "listen");
    assert_eq!(edit.name, "edit");
    assert_eq!(listen.library, edit.library);
    assert_eq!(open_public(&listen.library)?, library.bytes);
    assert_eq!(listen.library.link, library.address.to_string());
    let mut route = ops.authority.open_collection(&visitor, collection)?;
    assert!(
        route
            .client()
            .open_item(film.address.link.item(), film.address.link.schema())
            .is_err()
    );
    outside(&root, &program, "lee", &film, z.id())?;
    assert_eq!(dispatch("z", &z)?, 2 * payload);
    assert_eq!(dispatch("x", &x)?, 2 * payload);
    ops.stop(FIRST)?;
    assert!(outside(&root, &program, "lee", &film, z.id()).is_err());
    ops.start(FIRST)?;
    outside(&root, &program, "lee", &film, z.id())?;
    drop(next);
    let missing = outside(&root, &program, "lee", &film, z.id()).unwrap_err();
    ensure!(
        blocks
            .keys()
            .any(|h| format!("{missing:#}").contains(&h.to_string())),
        "missing availability error: {missing:#}"
    );
    Ok(())
}
