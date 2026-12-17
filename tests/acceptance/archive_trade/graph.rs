use super::*;
use std::{fs, path::PathBuf, time::UNIX_EPOCH};
use trust_network::archive::{Cache, graph as g};
use trust_network::cas::{Mode, merkle};

struct Local(PathBuf);
impl Cache for Local {
    fn get(&self, hash: Address) -> Result<Option<Vec<u8>>> {
        let file = self.0.join(hash.to_string());
        Ok(if file.try_exists()? {
            Some(fs::read(file)?)
        } else {
            None
        })
    }
    fn put(&self, hash: Address, data: &[u8]) -> Result<()> {
        store::install_or_compare(&self.0.join(hash.to_string()), data)
    }
}

#[then("a seed, a resumed range and a whole archive earn exactly their three agreed prices")]
fn orders(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let market = Market::new(ops)?;
    let pins = market.pins;
    let seller = market.x.credential();
    store::save(
        &ops.root.join("seed-policy"),
        &json!({"pins":pins,"sale_price":1,
        "seed_price":2,"max_term":31536000,"max_price":0,"budget":0,"expires":u64::MAX}),
    )?;
    let launch = || start(ops, "x", "archive", &["--trade", "seed-policy"]);
    let mut service = launch()?;
    let publisher = &ops.mira;
    let payer = market.account(ops, &ops.jo);
    let mut objects = BTreeMap::new();
    let source = (0..251u8)
        .cycle()
        .take(Mode::Small.capacity() * 3 + 1)
        .collect::<Vec<_>>();
    let (share, _) = merkle::pack(
        source.as_slice(),
        source.len() as u64,
        Mode::Small,
        |h, b| {
            objects.insert(h, b.to_vec());
            Ok(())
        },
    )?;
    let now = UNIX_EPOCH.elapsed()?.as_secs();
    let root = share.root;
    let mut host = archive::open(&ops.authority, publisher, seller)?;
    host.deposit(Id::new()?, &objects, now + 1800)?;
    let mut seed = market.account(ops, publisher);
    seed.purpose = Address::of(b"seed");
    let mut paid = 0;
    for (selection, price, buyer, account, dir) in [
        (
            g::Selection::Seed {
                through: now + 31536000,
            },
            2,
            publisher,
            &seed,
            "seed",
        ),
        (
            g::Selection::Range { first: 1, count: 2 },
            2,
            &ops.jo,
            &payer,
            "partial",
        ),
        (g::Selection::Whole, 4, &ops.jo, &payer, "whole"),
    ] {
        let home = ops.root.join(dir);
        let local = Local(home.join("objects"));
        fs::create_dir_all(&local.0)?;
        if dir == "seed" {
            for (&hash, data) in &objects {
                local.put(hash, data)?;
            }
        }
        let wanted = g::Request {
            operation: Id::new()?,
            buyer: buyer.credential(),
            root,
            selection,
            ceiling: price,
            deadline: now + 240,
        };
        store::save(&home.join("request"), &wanted)?;
        let mut client = archive::open(&ops.authority, buyer, seller)?;
        let before = market.ledger(ops).balance(buyer.id())?;
        let quote = client.graph_quote(&wanted)?;
        assert_eq!(quote.body.price, price);
        let after = market.ledger(ops).balance(buyer.id())?;
        assert_eq!(
            (before.reserved, before.available),
            (after.reserved, after.available)
        );
        let mut wrong = wanted.clone();
        wrong.root = Address::of(b"another root");
        assert!(
            account
                .approve_graph(seller, &wrong, quote.clone())
                .is_err()
        );
        let approval = account.approve_graph(seller, &wanted, quote)?;
        store::save(&home.join("approval"), &approval)?;
        let funded = account.reserve_graph(approval.clone(), 10)?;
        assert_eq!(account.reserve_graph(approval, 10)?, funded);
        store::save(&home.join("reservation"), &funded)?;
        let receipt = client.graph_accept(pins, &funded)?;
        store::save(&home.join("receipt"), &receipt)?;
        if dir == "partial" {
            let mut pipe = ops.authority.channel(buyer, seller, profiles::ARCHIVE)?;
            let mut parts = 0;
            let mut interrupt = archive::ArchiveClient::new(buyer.id(), seller, |pattern, req| {
                let part = pipe.call(pattern, &req)?;
                parts += 1;
                if parts == 3 {
                    anyhow::bail!("interrupted");
                }
                Ok(part)
            });
            assert!(
                interrupt
                    .verify_graph(pins, buyer, &funded, &receipt, &local)
                    .is_err()
            );
            assert_eq!(fs::read_dir(&local.0)?.count(), 2);
            let (usage, _) = account.statement()?;
            assert_eq!((usage.body.reserved, usage.body.posted), (2, 0));
            drop(service);
            service = launch()?;
        }
        let mut resumed = archive::open(&ops.authority, buyer, seller)?;
        let restored = store::load(&home.join("reservation"))?;
        assert_eq!(resumed.graph_accept(pins, &restored)?, receipt);
        let claim = resumed.verify_graph(pins, buyer, &restored, &receipt, &local)?;
        store::save(&home.join("claim"), &claim)?;
        let range = if dir == "partial" {
            Mode::Small.capacity() as u64..3 * Mode::Small.capacity() as u64
        } else {
            0..source.len() as u64
        };
        let mut out = vec![];
        merkle::read(
            &share,
            source.len() as u64,
            range.clone(),
            |h| Ok(local.get(h)?.unwrap()),
            &mut out,
        )?;
        assert_eq!(out, source[range.start as usize..range.end as usize]);
        if dir == "partial" {
            let mut pipe = ops.authority.channel(buyer, seller, profiles::ARCHIVE)?;
            let mut lost = archive::ArchiveClient::new(buyer.id(), seller, |pattern, req| {
                let _: archive::Reply = pipe.call(pattern, &req)?;
                anyhow::bail!("lost posting reply")
            });
            assert!(
                lost.settle_graph(pins, &claim)
                    .unwrap_err()
                    .to_string()
                    .contains("lost posting")
            );
            drop(service);
            service = launch()?;
        }
        let mut retry = archive::open(&ops.authority, buyer, seller)?;
        let posted = retry.settle_graph(pins, &store::load(&home.join("claim"))?)?;
        assert_eq!(retry.settle_graph(pins, &claim)?, posted);
        let (usage, lines) = account.statement()?;
        assert_eq!(usage.body.reserved, 0);
        assert_eq!(usage.body.posted, if dir == "whole" { 6 } else { price });
        assert_eq!(
            lines
                .body
                .orders
                .iter()
                .filter(|l| l.posting.as_ref() == Some(&posted.posting))
                .count(),
            1
        );
        paid += price;
        assert_eq!(market.ledger(ops).balance(seller.id)?.available, 10 + paid);
        println!(
            "{}",
            json!({"selection":dir,"price":price,"inventory_bytes":funded.approval.body.0.body.inventory.bytes,
            "evidence_bytes":serde_json::to_vec(&(&claim,&posted))?.len(),"postings":1})
        );
    }
    let mut single = archive::open(&ops.authority, publisher, seller)?;
    let unit = market.account(ops, publisher);
    let mut evidence = 0;
    let mut recovered = Vec::new();
    merkle::read(
        &share,
        source.len() as u64,
        0..source.len() as u64,
        |h| {
            let quote = single.stock_quote(h)?;
            let order = unit.approve(seller, quote.body.block, quote, Id::new()?, 1)?;
            let (data, claim) = single.receive(pins, publisher, unit.reserve(order, 5)?)?;
            let posting = single.settle(pins, &claim)?;
            evidence += serde_json::to_vec(&(&claim, &posting))?.len();
            Ok(data)
        },
        &mut recovered,
    )?;
    assert_eq!(recovered, source);
    let (usage, lines) = unit.statement()?;
    assert_eq!(
        (
            usage.body.posted,
            usage.body.reserved,
            lines.body.orders.len()
        ),
        (5, 0, 5)
    );
    println!(
        "{}",
        json!({"selection":"single","price":usage.body.posted,"inventory_bytes":objects.values().map(Vec::len).sum::<usize>(),
        "evidence_bytes":evidence,"postings":lines.body.orders.len()})
    );
    drop(service);
    Ok(())
}

#[then("the IDS pays once for an accepted edition and refuses a changed seed order")]
fn ids_seed(w: &mut World) -> Result<()> {
    use super::super::resource_operators::{FIRST, SECOND};
    use std::os::unix::fs::DirBuilderExt;
    use trust_network::resources::{Collection, Content, Payload, Record};
    use trust_network::{
        archive::Pool,
        data::{Blocks, Edition},
    };
    let ops = w.operators.as_mut().unwrap();
    let ids = ops.locator(FIRST).ids;
    let market = Market::accounts(ops, Some(ids.id))?;
    store::save(
        &ops.root.join("seed-policy"),
        &json!({"pins":market.pins,"sale_price":0,
        "seed_price":2,"max_term":31536000,"max_price":0,"budget":0,"expires":u64::MAX}),
    )?;
    let _service = start(ops, "x", "archive", &["--trade", "seed-policy"])?;
    let collection = Collection::named(ops.mira.id(), "works");
    let schema = "sample/data/1";
    ops.define(&ops.mira, collection, vec![schema.into()], FIRST)?;
    let objects = ops.root.join("objects");
    fs::create_dir(&objects)?;
    let bytes = [7; 8176];
    let (share, _) = merkle::pack(&bytes[..], bytes.len() as u64, Mode::Small, |h, b| {
        store::install_or_compare(&objects.join(h.to_string()), b)
    })?;
    let record = ops.mira.sign(Record {
        item: collection.item(Address::of(b"work")),
        schema: schema.into(),
        revision: 1,
        content: Content::MerkleV1 {
            payload: Payload::of(&bytes),
            root: share.root,
            previous: None,
        },
    })?;
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    let revision = route.revision();
    let pin = route
        .client()
        .submit_data(revision, record.clone(), &bytes[..])?;
    drop(route);
    ops.stop(FIRST)?;
    let home = ops.root.join("operator");
    fs::DirBuilder::new().mode(0o700).create(&home)?;
    fs::rename(ops.root.join(FIRST), home.join("ids"))?;
    let now = UNIX_EPOCH.elapsed()?.as_secs();
    let mut order = json!({"pin":pin,"seller":market.x.credential(),"pins":market.pins,
        "operation":Id::new()?,"through":now+31536000,"ceiling":2,"deadline":now+240});
    let run = |policy: &serde_json::Value| -> Result<_> {
        fs::write(ops.root.join("order.json"), serde_json::to_vec(policy)?)?;
        Ok(Command::new(binary("tn-node"))
            .current_dir(&ops.root)
            .args([
                "--home",
                "operator",
                "seed",
                "--order",
                "order.json",
                "--objects",
                "objects",
            ])
            .output()?)
    };
    let mut wrong = order.clone();
    wrong["pin"]["digest"] = json!(Address::of(b"another edition"));
    assert!(!run(&wrong)?.status.success());
    assert_eq!(market.ledger(ops).balance(ids.id)?.available, 10);
    let reply = run(&order)?;
    ensure!(
        reply.status.success(),
        "seed failed {}",
        String::from_utf8_lossy(&reply.stderr)
    );
    assert_eq!(reply.stdout, run(&order)?.stdout);
    let proof: serde_json::Value = serde_json::from_slice(&reply.stdout)?;
    assert_eq!(proof["root"], json!(share.root));
    assert_eq!(proof["through"], order["through"]);
    assert_eq!(proof["credits"], 2);
    order["ceiling"] = 3.into();
    assert!(!run(&order)?.status.success());
    assert_eq!(market.ledger(ops).balance(ids.id)?.available, 8);
    assert_eq!(market.ledger(ops).balance(market.x.id())?.available, 12);

    // Keep the seed agreement with X while moving only the IDS. The new
    // publisher-side upload consists solely of an appendix and a new root.
    fs::rename(home.join("ids"), ops.root.join(FIRST))?;
    ops.start(FIRST)?;
    let cutoff = ops.export("works", Some(SECOND))?;
    let handoff = ops.stage("works", SECOND, &cutoff)?;
    ops.switch(&handoff)?;
    ops.stop(FIRST)?;
    let appendix = b"Postscript from the new host";
    let mut delta = BTreeMap::new();
    let (extra, _) = merkle::pack(&appendix[..], appendix.len() as u64, Mode::Small, |h, b| {
        delta.insert(h, b.to_vec());
        Ok(())
    })?;
    let mut parent = None;
    let boundary = merkle::join(
        &[
            (share.root, bytes.len() as u64),
            (extra.root, appendix.len() as u64),
        ],
        |h| {
            if h == share.root {
                Ok(fs::read(objects.join(h.to_string()))?)
            } else {
                Ok(delta[&h].clone())
            }
        },
        |h, b| {
            parent = Some((h, b.to_vec()));
            Ok(())
        },
    )?;
    let (root, data) = parent.unwrap();
    delta.insert(root, data);
    assert_eq!(delta.len(), 3);
    let updated = [&bytes[..], appendix].concat();
    let next = ops.mira.sign(Record {
        item: pin.item,
        schema: schema.into(),
        revision: 2,
        content: Content::MerkleV1 {
            payload: Payload::of(&updated),
            root,
            previous: Some(pin.digest),
        },
    })?;
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    let revision = route.revision();
    let second = route
        .client()
        .submit_data(revision, next.clone(), &updated[..])?;
    let seller = market.x.credential();
    archive::open(&ops.authority, &ops.mira, seller)?.deposit(Id::new()?, &delta, now + 1800)?;
    let original = serde_json::to_vec(&share)?;
    let joined = serde_json::to_vec(&merkle::Material {
        root,
        boundaries: vec![boundary],
        streams: vec![share, extra],
    })?;
    drop(route);
    ops.stop(SECOND)?;
    fs::rename(objects, ops.root.join("offline"))?;
    for (p, s, material, expected) in [
        (&pin, &record, &original, &bytes[..]),
        (&second, &next, &joined, &updated[..]),
    ] {
        let mut edition = Edition::open(p, s, ops.mira.credential(), material)?;
        let pool = Pool::connect(&ops.authority, &ops.jo, seller.id, &[seller.id], &())?;
        let mut output = vec![];
        edition.copy(|h| pool.fetch(seller.id, h), &mut output)?;
        assert!(edition.verified());
        assert_eq!(output, expected);
    }
    assert_eq!(market.ledger(ops).balance(ids.id)?.available, 8);
    assert_eq!(market.ledger(ops).balance(market.x.id())?.available, 12);
    println!(
        "{}",
        json!({"retained_root_bytes":proof["inventory"]["bytes"],
        "new_bytes":delta.values().map(Vec::len).sum::<usize>(),"seed_credits":2,
        "verified_revisions":[pin.revision,second.revision]})
    );
    Ok(())
}
