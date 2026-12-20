//! Replay the independent 4,097-position edition. Repeated positions leave
//! only two distinct data objects, so the trial measures discovery and reuse.
use super::*;
use trust_network::{
    Signed,
    archive::{Pool, RootOffer},
    data::{Blocks, Edition},
    directory::TrackerHint,
    resources::Record,
};

fn fixture() -> Result<(Edition, BTreeMap<Address, Vec<u8>>)> {
    let input: serde_json::Value =
        serde_json::from_str(include_str!("../../../interop/merkle.json"))?;
    let record: Signed<Record> = serde_json::from_value(input["cases"][7]["record"].clone())?;
    let pin = Record::verify(&record, record.issuer, record.body.item, "sample/data/1")?;
    let root = record.body.content.manifest().unwrap();
    let material = serde_json::to_vec(&json!({"root":root,"key":(0..32).collect::<Vec<_>>()}))?;
    let mut edition = Edition::open(&pin, &record, record.issuer, &material)?;
    let mut objects = BTreeMap::new();
    edition.copy(
        |hash| {
            let hex = input["objects"][hash.to_string()].as_str().unwrap();
            let bytes = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
                .collect::<Result<Vec<_>, _>>()?;
            objects.insert(hash, bytes.clone());
            Ok(bytes)
        },
        std::io::sink(),
    )?;
    Ok((edition, objects))
}

#[then(
    expr = "Z finds a signed Merkle edition from X alone after a gap and the {word} returns first"
)]
fn failover(w: &mut World, tier: String) -> Result<()> {
    use records::routing::{distance, node};
    let ops = w.operators.as_ref().unwrap();
    let (mut edition, objects) = fixture()?;
    let root = edition.root();
    let tree = cas::merkle::Node::root(root, &objects[&root])?;
    let (x, y, z) = (Wallet::new()?, Wallet::new()?, Wallet::new()?);
    let a = Wallet::new()?;
    let key = tracker_key(a.id(), archive::merkle_key(root));
    let (mut b, mut d) = (Wallet::new()?, Wallet::new()?);
    if distance(node(b.id()), key) > distance(node(d.id()), key) {
        std::mem::swap(&mut b, &mut d);
    }
    let peers = [x.id(), y.id(), z.id()];
    for (name, operator) in [("a", &a), ("b", &b), ("d", &d)] {
        provision_role(ops, name, "tracker", operator, &peers)?;
    }
    provision_role(ops, "x", "archive", &x, &[ops.jo.id(), z.id()])?;
    provision_role(ops, "y", "archive", &y, &[ops.mira.id(), x.id(), z.id()])?;
    provision_role(ops, "z", "archive", &z, &[ops.mira.id()])?;
    let serve_tracker = |name, capacity| tracker(ops, name, capacity, &peers, &peers);
    let primary = serve_tracker("a", 4)?;
    let overloaded = serve_tracker("b", 0)?;
    let _empty = serve_tracker("d", 4)?;
    let serve = |name: &str| {
        let file = format!("{name}-{}.json", Id::new()?);
        let roots = if name == "y" {
            vec![root.to_string()]
        } else {
            vec![]
        };
        store::save(
            &ops.root.join(&file),
            &json!({"upstreams":[],"ttl":3600,"max_block_bytes":4096,
            "concurrency":4,"trackers":[{"primary":a.id().to_string(),"lookup":name!="y",
            "publish":name!="z","merkle":true,"roots":roots,"lease":12,
            "fallbacks":[d.id().to_string(),b.id().to_string()]}]}),
        )?;
        start(ops, name, "archive", &["--distribution", &file])
    };
    let complete = |name: &str, seller: Id| -> Result<bool> {
        let directory = records::Directory::at(
            &ops.root.join(name).join("tracker/providers"),
            ops.network.id(),
        );
        let now = std::time::UNIX_EPOCH.elapsed()?.as_secs();
        let page = directory.lookup(key, None, now)?;
        for record in page.records {
            if record.issuer.id == seller && record.body.live(now) {
                let RootOffer::MerkleV1(mask) =
                    serde_json::from_slice(record.body.value.as_ref().unwrap())?;
                return mask.entire(&tree);
            }
        }
        Ok(false)
    };
    let origin = serve("y")?;
    archive::open(&ops.authority, &ops.mira, y.credential())?.deposit(
        Id::new()?,
        &objects,
        u64::MAX,
    )?;
    wait(|| complete("a", y.id()))?;
    let supplier = serve("x")?;
    let hint = TrackerHint {
        primary: a.id(),
        busy: None,
    };
    let pool = |actor, service| {
        Pool::connect(&ops.authority, actor, service, &[service], &())?
            .tracked(&hint)?
            .merkle(root)
    };
    let full = |edition: &mut Edition, pool: &Pool, service| -> Result<()> {
        let mut unique = BTreeMap::new();
        let stats = edition.copy(
            |hash| {
                if let Some(bytes) = unique.get(&hash) {
                    return Ok(Vec::clone(bytes));
                }
                let bytes = pool.fetch(service, hash)?;
                unique.insert(hash, bytes.clone());
                Ok(bytes)
            },
            std::io::sink(),
        )?;
        assert!(edition.verified());
        assert_eq!(stats.data_blocks, 4097);
        assert_eq!(unique.len(), objects.len());
        Ok(())
    };
    full(&mut edition, &pool(&ops.jo, x.id())?, x.id())?;
    wait(|| complete("a", x.id()))?;
    assert_eq!((calls(ops, "b"), calls(ops, "d")), (0, 0));
    drop(origin);
    drop(primary);
    let busy = serve_tracker("a", 0)?;
    let since = Instant::now();
    let _reader = serve("z")?;
    let gap = pool(&ops.mira, z.id())?.fetch(z.id(), root).unwrap_err();
    assert!(gap.to_string().contains(&root.to_string()));
    assert!(!complete("d", x.id())?);
    wait(|| complete("d", x.id()))?;
    let listings = renewal::Listings::new([key], x.id());
    let mirror_revisions = listings.read(ops, "d")?;
    ensure!(mirror_revisions[0] > 0, "missing Merkle mirror lease");
    let listing = since.elapsed().as_millis();
    let buyer = pool(&ops.mira, z.id())?;
    let end = edition.payload().length;
    let mut tail = vec![];
    edition.range(end - 1..end, |h| buyer.fetch(z.id(), h), &mut tail)?;
    assert_eq!(tail, b"!");
    assert!(!edition.verified());
    let seek = since.elapsed().as_millis();
    full(&mut edition, &buyer, z.id())?;
    let verified = since.elapsed().as_millis();
    assert_eq!(
        fs::read_dir(ops.root.join("x/tracking").join(a.id().to_string()))?.count(),
        1
    );
    let (_first, _second) = if tier == "primary" {
        drop(busy);
        let first = serve_tracker("a", 4)?;
        wait(|| {
            Ok(renewal::renewed(listings.read(ops, "a")?, mirror_revisions)
                && complete("a", x.id())?)
        })?;
        drop(overloaded);
        (first, serve_tracker("b", 4)?)
    } else {
        drop(overloaded);
        let first = serve_tracker("b", 4)?;
        wait(|| {
            Ok(renewal::renewed(listings.read(ops, "b")?, mirror_revisions)
                && complete("b", x.id())?)
        })?;
        let first_revisions = listings.read(ops, "b")?;
        drop(busy);
        let second = serve_tracker("a", 4)?;
        wait(|| {
            Ok(renewal::renewed(listings.read(ops, "a")?, first_revisions)
                && complete("a", x.id())?)
        })?;
        (first, second)
    };
    let quiet = (calls(ops, "b"), calls(ops, "d"));
    std::thread::sleep(Duration::from_secs(13));
    assert_eq!(quiet, (calls(ops, "b"), calls(ops, "d")));
    assert!(!complete("b", x.id())? && !complete("d", x.id())? && complete("a", x.id())?);
    println!(
        "{}",
        json!({"first":tier,"root_offer_ms":listing,"tail_ms":seek,"verified_ms":verified,
        "a":calls(ops,"a"),"b":quiet.0,"d":quiet.1,"positions":4097,"distinct":objects.len()})
    );
    drop(supplier);
    Ok(())
}
