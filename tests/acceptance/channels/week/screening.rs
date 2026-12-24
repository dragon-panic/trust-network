use super::*;
use crate::{archive_trade::start, block_market::provision_role};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
use trust_network::{
    Statement,
    authorization::{Grant, Rights},
    cas,
    channels::screening::{Consent, Release, Screening},
    profiles,
    publications::work,
    resources::{Content, Definition as Schema, Payload, Record, Stored, Target, private},
};

const HOME: &str = "class-archive";
pub(super) const PHOTO: &[u8] = b"private photograph 47: kitchen flooded, do not quote";

fn film() -> Result<Vec<u8>> {
    let out = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-nostdin",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=160x90:rate=6",
            "-frames:v",
            "6",
            "-an",
            "-c:v",
            "libvpx-vp9",
            "-threads",
            "1",
            "-cpu-used",
            "8",
            "-f",
            "webm",
            "pipe:1",
        ])
        .output()?;
    ensure!(
        out.status.success(),
        "WebM fixture failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(out.stdout)
}

fn decode(video: &[u8]) -> Result<Address> {
    let mut process = Command::new("ffmpeg")
        .args([
            "-v", "error", "-xerror", "-threads", "1", "-i", "pipe:0", "-an", "-pix_fmt",
            "yuv420p", "-threads", "1", "-f", "rawvideo", "pipe:1",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    process.stdin.take().unwrap().write_all(video)?;
    let out = process.wait_with_output()?;
    ensure!(
        out.status.success() && out.stdout.len() == 160 * 90 * 3 / 2 * 6,
        "expected six decoded frames"
    );
    Ok(Address::of(&out.stdout))
}

fn inspect(path: &Path, excluded: &[&[u8]]) -> Result<()> {
    if path.is_dir() {
        for entry in path.read_dir()? {
            inspect(&entry?.path(), excluded)?;
        }
    } else if path.is_file() {
        let data = fs::read(path)?;
        for bytes in excluded {
            ensure!(
                !data.windows(bytes.len()).any(|w| w == *bytes),
                "unexpected copy at {}",
                path.display()
            );
        }
    }
    Ok(())
}

pub(super) fn install(t: &Workshop, post: &Stored, photo: &Stored) -> Result<()> {
    let ops = &t.ops;
    let channel = t.terms.body.channel;
    let supplier = Wallet::new()?;
    let class = [ops.mira.id(), ops.jo.id(), t.lee.id()];
    provision_role(
        ops,
        HOME,
        "archive",
        &supplier,
        &[ops.network.id(), class[0], class[1], class[2]],
    )?;
    let _archive = start(ops, HOME, "archive", &[])?;
    let video = film()?;
    let mut objects = BTreeMap::new();
    let (share, _) = cas::merkle::pack(
        &video[..],
        video.len() as u64,
        cas::Mode::Small,
        |hash, data| {
            objects.insert(hash, data.to_vec());
            Ok(())
        },
    )?;
    let material = serde_json::to_vec(&share)?;
    let Kind::Post { work, revision, .. } = Event::decode(&post.record)?.header.kind else {
        anyhow::bail!("expected Mira's announcement")
    };
    let item = Consent::item(ops.mira.id(), work)?;
    let edition = ops.mira.sign(Record {
        item,
        schema: work::WEBM.into(),
        revision,
        content: Content::MerkleV1 {
            payload: Payload::of(&video),
            root: share.root,
            previous: None,
        },
    })?;
    let through = types::now()? + 14 * 86400;
    let consent = ops.mira.sign(Consent {
        channel,
        post: Event::pin(&post.record)?,
        edition: Record::verify(&edition, ops.mira.credential(), item, work::WEBM)?,
        archive: supplier.credential(),
        agreement: Id::new()?,
        through,
        material: Address::of(&material),
    })?;
    let release = Release {
        consent,
        post: post.clone(),
        edition,
    };
    let mut declined = release.clone();
    declined.post = photo.clone();
    assert!(
        declined
            .retain(&ops.authority, &ops.network, channel, &material, &objects)
            .is_err()
    );
    store::save(&ops.root.join("screening-release"), &release)?;
    let screening = release.retain(&ops.authority, &ops.network, channel, &material, &objects)?;
    let retry = release.retain(&ops.authority, &ops.network, channel, &material, &objects)?;
    assert_eq!(retry.receipt, screening.receipt);
    assert_eq!(
        screening.verify_copy(channel, through - 1, &material, &objects)?,
        video
    );
    assert!(
        screening
            .verify_copy(channel, through, &material, &objects)
            .is_err()
    );
    let key_item = release.key_item()?;
    assign(ops, key_item.collection, FIRST, &class)?;
    let mut route = ops
        .authority
        .open_collection(&ops.network, key_item.collection)?;
    let revision = route.revision();
    let mut ids = route.client();
    ids.define(Schema {
        collection: key_item.collection,
        schemas: vec![private::SCHEMA.into()],
        metadata: Default::default(),
    })?;
    let key = private::encrypt(&t.keys.key, 1, key_item, 0, Consent::SCHEMA, &material)?;
    ids.submit(revision, ops.network.sign(key)?)?;
    t.call(&t.lee, Action::Open { key: None })?;
    assert!(screening.play(&ops.authority, &t.lee, channel).is_err());
    for reader in class {
        let target = Target::Item(key_item);
        ids.grant(
            target,
            ops.network.sign(Grant {
                issuance: Id::new()?,
                network: channel.network,
                subject: reader.into(),
                service: ops.locator(FIRST).ids.id,
                profile: profiles::IDS.into(),
                scope: target.scope()?,
                rights: Rights::Direct(vec![target.read()]),
                through: through - 1,
            })?,
        )?;
    }
    let path = ops.root.join("screening");
    store::save(&path, &(screening, decode(&video)?))?;
    let home = ops.root.join(HOME);
    let archive = service_host::Network::open(&home.join("archive"))?;
    let dir = archive
        .providers
        .join(supplier.id().to_string())
        .join("market/blocks");
    // Compare the entire physical inventory, including public nodes.
    assert_eq!(dir.read_dir()?.count(), objects.len());
    for (hash, bytes) in objects {
        assert_eq!(fs::read(dir.join(hash.to_string()))?, bytes);
    }
    let exclusions = &[
        PHOTO,
        &serde_json::to_vec(PHOTO)?[..],
        &video[..64],
        &material[..],
    ];
    inspect(&home, exclusions)?;
    inspect(&path, exclusions)?;
    Ok(())
}

pub(super) fn offline(t: &Workshop) -> Result<()> {
    let ops = &t.ops;
    let ncs = circuit::Ncs::at(
        &ops.root.join("network/providers"),
        ops.network.credential(),
    );
    let (screening, _): (Screening, Address) = store::load(&ops.root.join("screening"))?;
    for service in [
        ops.network.id(),
        ops.locator(FIRST).ids.id,
        ops.locator(SECOND).ids.id,
        screening.release.consent.body.archive.id,
    ] {
        ncs.permit(&ops.network, Id::new()?, ops.mira.id(), service, false)?;
    }
    assert!(t.call(&ops.mira, Action::Open { key: None }).is_err());
    Ok(())
}

pub(super) fn play(t: &Workshop, entries: &[Stored]) -> Result<()> {
    let ops = &t.ops;
    let (screening, frames): (Screening, Address) = store::load(&ops.root.join("screening"))?;
    assert_eq!(screening.release.post, entries[0]);
    assert_eq!(screening.release.consent.issuer, ops.mira.credential());
    assert_eq!(screening.receipt.body.inventory.customer, ops.network.id());
    assert_eq!(
        screening.receipt.issuer,
        screening.release.consent.body.archive
    );
    assert_eq!(t.terms.body.administrator, ops.jo.id());
    t.terms.verify(ops.network.credential())?;
    for entry in entries {
        let message = Event::decode(&entry.record)?.open(&t.keys.key)?;
        assert!(!message.as_bytes().windows(PHOTO.len()).any(|w| w == PHOTO));
    }
    for name in [
        HOME,
        SECOND,
        "moving.json",
        "lee-cursor",
        "jo-cursor",
        "screening",
    ] {
        inspect(&ops.root.join(name), &[PHOTO, &serde_json::to_vec(PHOTO)?])?;
    }
    let _archive = start(ops, HOME, "archive", &[])?;
    let bytes = screening.play(&ops.authority, &t.lee, t.terms.body.channel)?;
    assert_eq!(decode(&bytes)?, frames);
    Ok(())
}
