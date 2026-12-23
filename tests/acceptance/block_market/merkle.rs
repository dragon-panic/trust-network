//! Root-bound publication, independent delivery and verified local inventory.
use super::*;

#[then(
    "an outside reader verifies block 3500 with three objects and the whole edition after repair"
)]
fn merkle_seek(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let collection = recordings(ops);
    ops.define(&ops.mira, collection, vec![SCHEMA.into()], FIRST)?;
    let mode = cas::Mode::Small;
    let length = 4096 * mode.capacity();
    let sealed = crypto::aead::seal(&[37; 32], b"recording", &vec![9; length - 40])?;
    assert_eq!(sealed.len(), length);
    let payload = Payload::of(&sealed);
    let mut objects = BTreeMap::new();
    let (share, stats) = cas::merkle::pack(&sealed[..], payload.length, mode, |hash, bytes| {
        objects.insert(hash, bytes.to_vec());
        Ok(())
    })?;
    assert_eq!((stats.index_blocks, stats.data_blocks), (65, 4096));
    let root = cas::merkle::Node::root(share.root, &objects[&share.root])?;
    let missing = root.children()[0].hash;
    let branch = objects.remove(&missing).unwrap();
    let item = collection.item(Address::of(b"file"));
    let record = ops.mira.sign(Record {
        item,
        schema: SCHEMA.into(),
        revision: 1,
        content: Content::MerkleV1 {
            payload,
            root: share.root,
            previous: None,
        },
    })?;
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    let assignment = route.revision();
    let pin = route
        .client()
        .submit_data(assignment, record, &sealed[..])?;
    drop(route);
    ops.directory.permit_lookup(
        &ops.network,
        trust_network::Id::new()?,
        collection,
        ops.jo.id(),
        true,
    )?;
    grant(ops, FIRST)?;
    let address = ResourceAddress {
        network: Some(ops.network.id()),
        link: Link::Revision(pin),
    };
    store::save(&ops.root.join("jo"), &ops.jo)?;
    fs::write(
        ops.root.join("material"),
        trust_network::data::reader_material(&share)?,
    )?;
    enroll_supplier(ops)?;
    let (_node, supplier) = start(ops)?;
    let mut seed = archive::open(&ops.authority, &ops.mira, supplier)?;
    seed.deposit(Id::new()?, &objects, u64::MAX)?;
    assert!(seed.have(missing)?.is_none());
    drop(seed);
    let program = consumer()?;
    for status in ["gap", "complete"] {
        if status == "complete" {
            archive::open(&ops.authority, &ops.mira, supplier)?.deposit(
                Id::new()?,
                &BTreeMap::from([(missing, branch.clone())]),
                u64::MAX,
            )?;
        }
        let result = Command::new(&program)
            .current_dir(&ops.root)
            .args([
                "network/attachment.json",
                "--merkle",
                "jo",
                &address.to_string(),
                &supplier.id.to_string(),
                "material",
                status,
            ])
            .output()?;
        ensure!(
            result.status.success(),
            "{status}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        let start = 3500 * mode.capacity();
        assert_eq!(result.stdout, sealed[start..start + 37]);
    }
    Ok(())
}

#[then(
    "an edition survives a host, tracker and supplier change and rejects a different root for the same bytes"
)]
fn merkle_move(w: &mut World) -> Result<()> {
    use trust_network::data::{Blocks, Edition, reader_material};
    let ops = w.operators.as_mut().unwrap();
    let collection = recordings(ops);
    ops.define(&ops.mira, collection, vec![SCHEMA.into()], FIRST)?;
    let item = collection.item(Address::of(b"file"));
    let bytes = crypto::aead::seal(&[17; 32], b"recording", &[1; 34000])?;
    let payload = Payload::of(&bytes);
    let mut objects = BTreeMap::new();
    let (share, _) = cas::merkle::pack(
        &bytes[..],
        payload.length,
        cas::Mode::Small,
        |hash, data| {
            objects.insert(hash, data.to_vec());
            Ok(())
        },
    )?;
    let (repacked, _) =
        cas::merkle::pack(&bytes[..], payload.length, cas::Mode::Small, |_, _| Ok(()))?;
    let material = reader_material(&share)?;
    let sign = |revision, previous, root| {
        ops.mira.sign(Record {
            item,
            schema: SCHEMA.into(),
            revision,
            content: Content::MerkleV1 {
                payload,
                root,
                previous,
            },
        })
    };
    let record = sign(1, None, share.root)?;
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    let assignment = route.revision();
    let pin = route
        .client()
        .submit_data(assignment, record.clone(), &bytes[..])?;
    let mut substituted = record.clone();
    substituted.body.content = sign(1, None, repacked.root)?.body.content;
    assert!(Record::verify(&substituted, ops.mira.credential(), item, SCHEMA).is_err());
    assert!(
        Edition::open(
            &pin,
            &record,
            ops.mira.credential(),
            &reader_material(&repacked)?
        )
        .is_err()
    );
    let stale = sign(2, Some(payload.sha256), share.root)?;
    assert!(
        route
            .client()
            .submit_data(assignment, stale, &bytes[..])
            .is_err()
    );

    let old = Wallet::new()?;
    let new = Wallet::new()?;
    for (name, wallet) in [("old", &old), ("new", &new)] {
        provision(ops, name, wallet, &[ops.jo.id(), ops.mira.id()])?;
    }
    let old_hint = Id::new()?;
    let new_hint = Id::new()?;
    for (host, hint) in [(FIRST, old_hint), (SECOND, new_hint)] {
        store::save(&ops.root.join(host).join("tracker.json"), &hint.to_string())?;
    }
    for (host, name, hint) in [(FIRST, "old", old_hint), (SECOND, "new", new_hint)] {
        if host == SECOND {
            let package = ops.export("recordings", Some(SECOND))?;
            let handoff = ops.stage("recordings", SECOND, &package)?;
            ops.switch(&handoff)?;
            ops.stop(FIRST)?;
        }
        ops.directory.permit_lookup(
            &ops.network,
            trust_network::Id::new()?,
            collection,
            ops.jo.id(),
            true,
        )?;
        let mut reader_route = ops.authority.open_collection(&ops.jo, collection)?;
        assert!(reader_route.client().open_item(item, SCHEMA).is_err());
        grant(ops, host)?;
        let mut client = reader_route.client();
        let mut reader = client.open_item(item, SCHEMA)?;
        assert_eq!(reader.pin(), &pin);
        assert_eq!(reader.metadata().record, record);
        assert_eq!(reader.tracker().unwrap().primary, hint);
        reader.copy(&(), std::io::sink())?;
        assert!(reader.verified());
        let (_node, supplier) = start_named(ops, name, None)?;
        archive::open(&ops.authority, &ops.mira, supplier)?.deposit(
            Id::new()?,
            &objects,
            u64::MAX,
        )?;
        let pool =
            archive::Pool::connect(&ops.authority, &ops.jo, supplier.id, &[supplier.id], &())?;
        let mut edition = reader.edition(&material)?;
        let mut out = vec![];
        edition.copy(|h| pool.fetch(supplier.id, h), &mut out)?;
        assert!(edition.verified() && out == bytes);
    }
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    let rev = route.revision();
    let next = ops.mira.sign(Record {
        item,
        schema: SCHEMA.into(),
        revision: 2,
        content: Content::MerkleV1 {
            payload,
            root: repacked.root,
            previous: Some(pin.digest),
        },
    })?;
    let update = route.client().submit_data(rev, next, &bytes[..])?;
    assert_ne!(update.digest, pin.digest);
    let mut offline = Edition::open(&pin, &record, ops.mira.credential(), &material)?;
    offline.copy(|h| Ok(objects[&h].clone()), std::io::sink())?;
    assert!(offline.verified());
    Ok(())
}

#[then("Z finds two opening blocks at X and obtains the other path from Y until Y leaves")]
fn merkle_stock(w: &mut World) -> Result<()> {
    use trust_network::{
        archive::{ManifestPath, Pool, PositionRange},
        data::Blocks,
    };
    let ops = w.operators.as_ref().unwrap();
    let x = Wallet::new()?;
    let y = Wallet::new()?;
    let z = &ops.jo;
    provision(ops, "x", &x, &[z.id()])?;
    provision(ops, "y", &y, &[ops.mira.id(), x.id(), z.id()])?;
    let (x_node, xc) = start_named(ops, "x", None)?;
    let (y_node, yc) = start_named(ops, "y", None)?;
    let mode = cas::Mode::Small;
    let size = mode.capacity();
    let bytes = (0..251u8).cycle().take(64 * size + 1).collect::<Vec<_>>();
    let len = bytes.len() as u64;
    let mut objects = BTreeMap::new();
    let (share, _) = cas::merkle::pack(&bytes[..], len, mode, |hash, b| {
        objects.insert(hash, b.to_vec());
        Ok(())
    })?;
    archive::open(&ops.authority, &ops.mira, yc)?.deposit(Id::new()?, &objects, u64::MAX)?;
    let root = share.root;
    let path = ManifestPath::root(root);
    let layout = path.resolve(|h| Ok(objects[&h].clone()))?;
    let opening = PositionRange {
        root,
        first: 0,
        count: 3,
    };
    let first = opening.resolve(|h| Ok(objects[&h].clone()))?;
    let page = layout.node().children()[0].hash;
    let cache = |hash: Address, evict: bool| -> Result<()> {
        let mut command = Command::new(binary("tn-node"));
        command
            .current_dir(&ops.root)
            .args(["--home", "x", "cache", "--hash", &hash.to_string()]);
        if evict {
            command.arg("--evict");
        } else {
            command.args(["--source", &yc.id.to_string()]);
        }
        let result = command.output()?;
        ensure!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        Ok(())
    };
    for h in [root, page, first.hashes()[0], first.hashes()[1]] {
        cache(h, false)?;
    }
    let offer = archive::open(&ops.authority, z, xc)?
        .manifest_quote(root)?
        .body
        .terms
        .offer;
    let pool = Pool::connect(&ops.authority, z, xc.id, &[xc.id], &())?;
    let stock = pool.coverage(xc.id, &layout, offer)?.unwrap();
    assert_eq!(stock.mask.presence[0], 1);
    assert_eq!(stock.mask.complete, [0; 8]);
    assert!(!stock.mask.all_nodes);
    assert!(pool.coverage(yc.id, &layout, offer).is_err());
    assert!(
        pool.coverage(xc.id, &layout, Address::of(b"other offer"))
            .is_err()
    );
    assert_eq!(
        pool.range_stock(xc.id, &first, offer)?.unwrap().held,
        [Some(first.hashes()[0]), Some(first.hashes()[1]), None]
    );
    assert!(
        !ops.root
            .join("x/archive/providers")
            .join(xc.id.to_string())
            .join("market/orders")
            .exists()
    );
    let read = Id::new()?;
    let resume = || {
        let folder = ops.root.clone();
        archive::FreeOrders::new(read, move |order, quote| {
            store::prepared(&folder.join(order.to_string()), quote)
        })
    };
    // Lose the result and all client state except the instruction and quote.
    pool.with_orders(resume()).manifest(root)?;
    drop(x_node);
    let (_restart, _) = start_named(ops, "x", None)?;
    let retry = Pool::connect(&ops.authority, z, xc.id, &[xc.id], &())?.with_orders(resume());
    assert_eq!(retry.manifest(root)?, objects[&root]);
    assert_eq!(retry.hits(), 0);
    assert_eq!(
        ::archive::Market::at(&ops.root.join("x/archive/providers"), &x, 1 << 30)
            .dispatched_bytes()?,
        objects[&root].len() as u64
    );
    let host = local_storage::Installation::open(&ops.root.join("z-cache"))?;
    let saved = host.cache(1 << 20)?;
    let tail_hash = {
        let both = Pool::connect(&ops.authority, z, xc.id, &[xc.id, yc.id], &saved)?;
        let tail = PositionRange {
            root,
            first: 64,
            count: 1,
        }
        .resolve(|h| both.manifest(h))?;
        assert_eq!(tail.hashes().len(), 1);
        assert_eq!(
            both.traffic(),
            [
                (xc.id, objects[&root].len()),
                (yc.id, objects[&layout.node().children()[1].hash].len())
            ]
        );
        tail.hashes()[0]
    };
    drop(y_node);
    let known = Pool::connect(&ops.authority, z, xc.id, &[xc.id], &saved)?;
    let branch = ManifestPath {
        root,
        path: vec![0],
    }
    .resolve(|h| known.manifest(h))?;
    let mask = known.coverage(xc.id, &branch, offer)?.unwrap().mask;
    assert_eq!(mask.presence[0], 3);
    assert_eq!(mask.presence, mask.complete);
    let mut out = vec![];
    cas::merkle::read(
        &share,
        len,
        0..(2 * size) as u64,
        |h| known.fetch(xc.id, h),
        &mut out,
    )?;
    assert_eq!(out, bytes[..2 * size]);
    for (start, missing) in [(2 * size, first.hashes()[2]), (64 * size, tail_hash)] {
        let err = cas::merkle::read(
            &share,
            len,
            start as u64..start as u64 + 1,
            |h| known.fetch(xc.id, h),
            std::io::sink(),
        )
        .err()
        .unwrap();
        assert!(err.to_string().contains(&missing.to_string()), "{err:#}");
    }
    cache(page, true)?;
    let cold = Pool::connect(&ops.authority, z, xc.id, &[xc.id], &())?;
    assert_eq!(
        cold.coverage(xc.id, &layout, offer)?.unwrap().mask.presence,
        [0; 8]
    );
    assert!(cold.range_stock(xc.id, &first, offer)?.is_none());
    let err = cas::merkle::read(&share, len, 0..1, |h| cold.fetch(xc.id, h), std::io::sink())
        .err()
        .unwrap();
    assert!(err.to_string().contains(&page.to_string()));
    let mut direct = archive::open(&ops.authority, z, xc)?;
    for &h in &first.hashes()[..2] {
        assert!(direct.have(h)?.is_some());
    }
    Ok(())
}

mod reuse;
