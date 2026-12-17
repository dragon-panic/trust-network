use super::*;
use std::{collections::BTreeMap, sync::Mutex, time::UNIX_EPOCH};
use trust_network::{
    archive::{
        self, Cache, Pool, graph,
        paid::{Account, Accounts},
    },
    cas::merkle::Node,
    data::Blocks,
};

pub(super) struct Services {
    seed: Wallet,
    spare: Wallet,
    x: Wallet,
    y: Wallet,
    pins: Accounts,
}

pub(super) fn prepare(ops: &Operators, releases: [&Release; 2]) -> Result<Services> {
    let bank = Wallet::new()?;
    let clear = Wallet::new()?;
    let pins = Accounts {
        custodian: bank.credential(),
        clearer: clear.credential(),
    };
    let s = Services {
        seed: Wallet::new()?,
        spare: Wallet::new()?,
        x: Wallet::new()?,
        y: Wallet::new()?,
        pins,
    };
    for (name, w) in [
        ("seed", &s.seed),
        ("spare", &s.spare),
        ("x", &s.x),
        ("y", &s.y),
    ] {
        provision_role(ops, name, "archive", w, &[ops.mira.id(), ops.jo.id()])?;
        if name != "spare" {
            let _node = start(ops, name, "archive", &[])?;
            let mut host = archive::open(&ops.authority, &ops.mira, w.credential())?;
            for r in releases {
                host.deposit(Id::new()?, &r.objects, u64::MAX)?;
            }
        }
    }
    provision_role(ops, "bank", "payment", &bank, &[ops.jo.id(), clear.id()])?;
    provision_role(ops, "clear", "clearer", &clear, &[s.x.id(), s.y.id()])?;
    store::save(
        &ops.root.join("credits"),
        &json!({"clearer":pins.clearer,"credits":[(ops.jo.id(),100)]}),
    )?;
    store::save(
        &ops.root.join("sell"),
        &json!({"pins":pins,"sale_price":1,"max_price":0,"budget":0,"expires":u64::MAX}),
    )?;
    Ok(s)
}

pub(super) fn seed(ops: &Operators, f: &Fixture, change: bool, m: &mut Measure) -> Result<()> {
    let s = &f.provider;
    let mut original = Some(start(ops, "seed", "archive", &[])?);
    let _replacement;
    let seller = if change {
        m.decisions.push("choose new seed");
        _replacement = start(ops, "spare", "archive", &[])?;
        let mut host = archive::open(&ops.authority, &ops.mira, s.spare.credential())?;
        let pool = Pool::connect(&ops.authority, &ops.mira, s.seed.id(), &[s.seed.id()], &())?;
        let mut transfer = BTreeMap::new();
        for r in [&f.crop, &f.square] {
            let bytes = r
                .link
                .recover(ops.mira.credential(), r.link.record.body.item, |h| {
                    if let Some(b) = transfer.get(&h) {
                        return Ok(Vec::clone(b));
                    }
                    let data = pool.fetch(s.seed.id(), h)?;
                    m.download += data.len();
                    transfer.insert(h, data.clone());
                    Ok(data)
                })?;
            assert_eq!(bytes, r.file);
        }
        host.deposit(Id::new()?, &transfer, u64::MAX)?;
        let check = Pool::connect(
            &ops.authority,
            &ops.mira,
            s.spare.id(),
            &[s.spare.id()],
            &(),
        )?;
        for (&h, bytes) in &transfer {
            let actual = check.fetch(s.spare.id(), h)?;
            assert_eq!(&actual, bytes);
            m.download += actual.len();
            m.repeated += actual.len();
        }
        drop(original.take());
        m.steps
            .extend(["copy inventory", "read back and verify", "stop first seed"]);
        s.spare.id()
    } else {
        s.seed.id()
    };
    for r in [&f.crop, &f.square] {
        let pool = Pool::connect(&ops.authority, &ops.jo, seller, &[seller], &())?;
        let bytes = r
            .link
            .recover(ops.mira.credential(), r.link.record.body.item, |h| {
                let data = pool.fetch(seller, h)?;
                m.download += data.len();
                Ok(data)
            })?;
        assert_eq!(bytes, r.file);
    }
    Ok(())
}

#[derive(Default)]
struct Accepted(Mutex<BTreeMap<Address, Vec<u8>>>);
impl Cache for Accepted {
    fn get(&self, h: Address) -> Result<Option<Vec<u8>>> {
        Ok(self.0.lock().unwrap().get(&h).cloned())
    }
    fn put(&self, h: Address, b: &[u8]) -> Result<()> {
        ensure!(
            Address::of(b) == h && self.0.lock().unwrap().insert(h, b.to_vec()).is_none(),
            "duplicate or damaged download"
        );
        Ok(())
    }
}

pub(super) fn seller(ops: &Operators, f: &Fixture, change: bool, m: &mut Measure) -> Result<()> {
    let s = &f.provider;
    let _seed = start(ops, "seed", "archive", &[])?;
    let _bank = start(ops, "bank", "ledger", &["--opening", "credits"])?;
    let _clear = start(
        ops,
        "clear",
        "clear",
        &["--custodian", &s.pins.custodian.id.to_string()],
    )?;
    let mut server = start(ops, "x", "archive", &["--trade", "sell"])?;
    let root = f.crop.link.material.root;
    let n = Node::root(root, &f.crop.objects[&root])?.positions();
    let cache = Accepted::default();
    let account = Account {
        network: &ops.authority,
        payer: &ops.jo,
        pins: s.pins,
        purpose: root,
    };
    let mut expected = BTreeMap::new();
    for (first, count) in [(0, 7), (7, n - 7)] {
        let seller = if first > 0 && change {
            let new = start(ops, "y", "archive", &["--trade", "sell"])?;
            drop(server);
            server = new;
            m.decisions.push("switch seller");
            m.steps.push("stop first seller");
            s.y.credential()
        } else {
            s.x.credential()
        };
        let mut client = archive::open(&ops.authority, &ops.jo, seller)?;
        let wanted = graph::Request {
            operation: Id::new()?,
            buyer: ops.jo.credential(),
            root,
            selection: graph::Selection::Range {
                first,
                count: count.try_into()?,
            },
            ceiling: u64::from(count),
            deadline: UNIX_EPOCH.elapsed()?.as_secs() + 240,
        };
        let quote = client.graph_quote(&wanted)?;
        let approval = account.approve_graph(seller, &wanted, quote)?;
        m.decisions.push("approve range");
        let funds = account.reserve_graph(approval, 100)?;
        let receipt = client.graph_accept(s.pins, &funds)?;
        let claim = client.verify_graph(s.pins, &ops.jo, &funds, &receipt, &cache)?;
        let posted = client.settle_graph(s.pins, &claim)?.posting.body;
        assert_eq!((posted.payee, posted.paid), (seller.id, u64::from(count)));
        *expected.entry(seller.id).or_insert(0u64) += posted.paid;
    }
    drop(server);
    let (usage, lines) = account.statement()?;
    assert_eq!((usage.body.reserved, usage.body.posted), (0, u64::from(n)));
    let mut paid = BTreeMap::new();
    assert_eq!(lines.body.orders.len(), 2);
    for l in lines.body.orders {
        let p = l.posting.unwrap().body;
        *paid.entry(p.payee).or_insert(0u64) += p.paid;
    }
    assert_eq!(expected, paid);
    m.charges = vec![paid[&s.x.id()], paid.get(&s.y.id()).copied().unwrap_or(0)];
    m.fee = usage.body.posted;
    let bytes = f
        .crop
        .link
        .recover(ops.mira.credential(), f.crop.link.record.body.item, |h| {
            Ok(cache.get(h)?.unwrap())
        })?;
    assert_eq!(bytes, f.crop.file);
    m.download = cache.0.lock().unwrap().values().map(Vec::len).sum();
    Ok(())
}
