use super::*;
use trust_network::cas::merkle::{self, Material};
use trust_network::{
    Signed,
    archive::Pool,
    data::{Blocks, Edition},
    resources::{Exact, Relation},
};

type Objects = BTreeMap<Address, Vec<u8>>;

fn part(bytes: &[u8], objects: &mut Objects) -> Result<cas::Share> {
    Ok(
        merkle::pack(bytes, bytes.len() as u64, cas::Mode::Small, |h, b| {
            objects.insert(h, b.to_vec());
            Ok(())
        })?
        .0,
    )
}

fn publish(
    ops: &Operators,
    name: &str,
    root: Address,
    bytes: &[u8],
    prior: Option<&Exact>,
) -> Result<(Exact, Signed<Record>)> {
    let collection = recordings(ops);
    let record = ops.mira.sign(Record {
        item: collection.item(Address::of(name.as_bytes())),
        schema: SCHEMA.into(),
        revision: prior.map_or(1, |p| p.revision + 1),
        content: Content::MerkleV1 {
            payload: Payload::of(bytes),
            root,
            previous: prior.map(|p| p.digest),
        },
    })?;
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    let rev = route.revision();
    let pin = route.client().submit_data(rev, record.clone(), bytes)?;
    Ok((pin, record))
}

#[then("Jo checks two joined recording revisions with separate keys and reuses unchanged passages")]
fn recordings_trial(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    ops.define(&ops.mira, recordings(ops), vec![SCHEMA.into()], FIRST)?;
    enroll_supplier(ops)?;
    let (_service, credential) = start(ops)?;
    let size = cas::Mode::Small.capacity();
    let source = (0..251u8).cycle().take(9 * size).collect::<Vec<_>>();
    let mut correction = source.clone();
    correction[4 * size + 2] ^= 1;
    let mut insertion = source.clone();
    insertion.insert(4 * size + 2, 42);
    let build = |input: &[u8], old: Option<&(Objects, Material)>| -> Result<(Objects, Material)> {
        let mut objects = Objects::new();
        let mut streams = vec![];
        let mut parts = vec![];
        for (i, bytes) in input.chunks(size).enumerate() {
            let share = if let Some((prior, grant)) = old
                && source.chunks(size).nth(i) == Some(bytes)
            {
                let share = grant.streams[i].clone();
                let node = merkle::Node::root(share.root, &prior[&share.root])?;
                for h in [share.root, node.children()[0].hash] {
                    objects.insert(h, prior[&h].clone());
                }
                share
            } else {
                part(bytes, &mut objects)?
            };
            parts.push((share.root, bytes.len() as u64));
            streams.push(share);
        }
        let mut extra = Objects::new();
        let boundaries = merkle::join(
            &parts,
            |h| Ok(objects[&h].clone()),
            |h, b| {
                extra.insert(h, b.to_vec());
                Ok(())
            },
        )?;
        objects.extend(extra);
        Ok((
            objects,
            Material {
                root: boundaries.root,
                boundaries: vec![boundaries],
                streams,
            },
        ))
    };
    let original = build(&source, None)?;
    let fixed = build(&correction, Some(&original))?;
    let mut seed = archive::open(&ops.authority, &ops.mira, credential)?;
    for (name, version, expected) in [
        ("original", &original, 19),
        ("correction", &fixed, 3),
        ("fresh", &build(&correction, None)?, 19),
        ("insertion", &build(&insertion, Some(&original))?, 13),
    ] {
        let changed = version
            .0
            .iter()
            .filter(|(h, _)| name == "original" || !original.0.contains_key(h))
            .map(|(_, v)| v.len())
            .collect::<Vec<_>>();
        assert_eq!(changed.len(), expected);
        println!(
            "{}",
            serde_json::json!({"case":name,"new_nodes":changed.iter().filter(|&&n|n<4096).count(),
            "new_leaves":changed.iter().filter(|&&n|n==4096).count(),"new_bytes":changed.iter().sum::<usize>(),
            "saved_bytes":version.0.values().map(Vec::len).sum::<usize>()-changed.iter().sum::<usize>()})
        );
    }
    let mut prior = None;
    let mut editions = vec![];
    for ((objects, grant), bytes) in [(&original, &source), (&fixed, &correction)] {
        let (pin, record) = publish(ops, "recording", grant.root, bytes, prior.as_ref())?;
        let material = serde_json::to_vec(grant)?;
        seed.deposit(Id::new()?, objects, u64::MAX)?;
        editions.push((
            Edition::open(&pin, &record, ops.mira.credential(), &material)?,
            bytes,
        ));
        prior = Some(pin);
    }
    let pool = Pool::connect(
        &ops.authority,
        &ops.jo,
        credential.id,
        &[credential.id],
        &(),
    )?;
    let mut local = Objects::new();
    for (mut edition, bytes) in editions {
        let mut out = Vec::new();
        let before = local.len();
        edition.copy(
            |h| {
                if let Some(b) = local.get(&h) {
                    return Ok(b.clone());
                }
                let data = pool.fetch(credential.id, h)?;
                local.insert(h, data.clone());
                Ok(data)
            },
            &mut out,
        )?;
        assert_eq!(local.len() - before, if before == 0 { 19 } else { 3 });
        assert!(edition.verified());
        assert_eq!(&out, bytes);
    }
    Ok(())
}

#[then(
    "removing Files preserves Viewer and its separately retained library after a single download"
)]
fn shared_install(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let collection = recordings(ops);
    let schema = "sample/bundle/1";
    ops.define(
        &ops.mira,
        collection,
        vec![SCHEMA.into(), schema.into()],
        FIRST,
    )?;
    enroll_supplier(ops)?;
    let (_service, credential) = start(ops)?;
    let mut seed = archive::open(&ops.authority, &ops.mira, credential)?;
    let library =
        include_bytes!("../../../../experiments/local-applications/wit-resources/resources.wit");
    let mut common = Objects::new();
    let share = part(library, &mut common)?;
    let (lib_pin, lib_record) = publish(ops, "interface", share.root, library, None)?;
    let pool = Pool::connect(
        &ops.authority,
        &ops.jo,
        credential.id,
        &[credential.id],
        &(),
    )?;
    let home = ops.root.join("installed");
    fs::create_dir(&home)?;
    let mut downloads = 0;
    let mut local = Objects::new();
    let mut contracts = vec![];
    for (name, package) in [
        (
            "files",
            include_bytes!("../../../../experiments/local-applications/fixtures/files.tnapp")
                .as_slice(),
        ),
        (
            "viewer",
            include_bytes!("../../../../experiments/local-applications/fixtures/viewer.tnapp")
                .as_slice(),
        ),
    ] {
        let mut objects = Objects::new();
        let component = part(package, &mut objects)?;
        let (pin, record) = publish(ops, name, component.root, package, None)?;
        let doc = ops.mira.sign(Record {
            item: collection.item(Address::of(format!("bundle-{name}").as_bytes())),
            revision: 1,
            schema: schema.into(),
            content: Content::Document {
                definition: None,
                links: vec![
                    Relation {
                        name: "package".into(),
                        target: Link::Revision(pin.clone()),
                    },
                    Relation {
                        name: "interface".into(),
                        target: Link::Revision(lib_pin.clone()),
                    },
                ],
                value: name.as_bytes().to_vec(),
            },
        })?;
        let mut route = ops.authority.open_collection(&ops.mira, collection)?;
        let rev = route.revision();
        let bundle = route.client().submit(rev, doc.clone())?;
        bundle.verify(&doc, ops.mira.credential())?;
        objects.extend(common.clone());
        let agreement = Id::new()?;
        let receipts = seed.deposit(agreement, &objects, u64::MAX)?;
        contracts.push((agreement, objects, receipts));
        for ((relation, link), (expected, signed, key, bytes)) in doc.body.content.links().zip([
            (&pin, &record, &component, package),
            (&lib_pin, &lib_record, &share, library.as_slice()),
        ]) {
            assert_eq!(link, &Link::Revision(expected.clone()));
            let mut edition = Edition::open(
                expected,
                signed,
                ops.mira.credential(),
                &serde_json::to_vec(key)?,
            )?;
            let mut verified = vec![];
            edition.copy(
                |h| {
                    if let Some(data) = local.get(&h) {
                        return Ok(data.clone());
                    }
                    let data = pool.fetch(credential.id, h)?;
                    if common.contains_key(&h) {
                        downloads += 1;
                    }
                    local.insert(h, data.clone());
                    Ok(data)
                },
                &mut verified,
            )?;
            assert!(edition.verified());
            assert_eq!(verified, bytes);
            let dest = if relation == "interface" {
                home.join("interface")
            } else {
                home.join(name)
            };
            if dest.exists() {
                assert_eq!(fs::read(dest)?, verified);
            } else {
                fs::write(dest, verified)?;
            }
        }
        store::save(&home.join(format!("{name}.json")), &doc)?;
    }
    assert_eq!(downloads, common.len());
    fs::remove_file(home.join("files"))?;
    fs::remove_file(home.join("files.json"))?;
    let (id, objects, receipts) = &contracts[1];
    assert_ne!(*id, contracts[0].0);
    assert_eq!(seed.deposit(*id, objects, u64::MAX)?, *receipts);
    for h in common.keys() {
        assert!(seed.have(*h)?.is_some());
    }
    assert_eq!(fs::read(home.join("interface"))?, library);
    assert_eq!(
        fs::read(home.join("viewer"))?,
        include_bytes!("../../../../experiments/local-applications/fixtures/viewer.tnapp")
    );
    Ok(())
}
