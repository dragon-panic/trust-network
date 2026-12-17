mod graph;
use super::{
    World, binary, block_market::provision_role, personal_network::Node,
    resource_operators::Operators,
};
use anyhow::{Result, ensure};
use cucumber::then;
use serde_json::json;
use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader},
    process::{Command, Stdio},
};
use trust_network::{
    Address, Id, Wallet,
    archive::{
        self,
        paid::{Account, Accounts},
    },
    profiles,
};

pub(super) fn start(ops: &Operators, name: &str, kind: &str, flags: &[&str]) -> Result<Node> {
    let mut node = Node(
        Command::new(binary("tn-node"))
            .current_dir(&ops.root)
            .env("KERUX_COUNTERS", ops.root.join(format!("{name}.traffic")))
            .args(["--home", name, kind, "--network", "pin"])
            .args(flags)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut line = String::new();
    BufReader::new(node.0.stdout.take().unwrap()).read_line(&mut line)?;
    ensure!(line.contains("ready"), "{kind} did not start");
    Ok(node)
}

struct Market {
    x: Wallet,
    y: Wallet,
    bank: Wallet,
    pins: Accounts,
    _ledger: Node,
    _clearer: Node,
    _supplier: Node,
}
impl Market {
    fn new(ops: &Operators) -> Result<Self> {
        Self::accounts(ops, None)
    }
    fn accounts(ops: &Operators, operator: Option<Id>) -> Result<Self> {
        let x = Wallet::new()?;
        let y = Wallet::new()?;
        let bank = Wallet::new()?;
        let clear = Wallet::new()?;
        let pins = Accounts {
            custodian: bank.credential(),
            clearer: clear.credential(),
        };
        let mut customers = vec![ops.mira.id(), ops.jo.id()];
        customers.extend(operator);
        provision_role(ops, "x", "archive", &x, &customers)?;
        let mut credits = customers.iter().map(|&id| (id, 10)).collect::<Vec<_>>();
        credits.push((x.id(), 10));
        customers.extend([x.id(), clear.id()]);
        provision_role(ops, "y", "archive", &y, &[x.id()])?;
        provision_role(ops, "bank", "payment", &bank, &customers)?;
        provision_role(ops, "clear", "clearer", &clear, &[x.id(), y.id()])?;
        store::save(
            &ops.root.join("credits"),
            &json!({"clearer":pins.clearer,
            "credits":credits}),
        )?;
        let _ledger = start(ops, "bank", "ledger", &["--opening", "credits"])?;
        let _clearer = start(
            ops,
            "clear",
            "clear",
            &["--custodian", &bank.id().to_string()],
        )?;
        for (file, price, max, budget) in [("sell", 3, 0, 0), ("trade", 2, 3, 3)] {
            store::save(
                &ops.root.join(file),
                &json!({"pins":pins,"sale_price":price,
                "max_price":max,"budget":budget,"expires":u64::MAX}),
            )?;
        }
        let _supplier = start(ops, "y", "archive", &["--trade", "sell"])?;
        Ok(Self {
            x,
            y,
            bank,
            pins,
            _ledger,
            _clearer,
            _supplier,
        })
    }
    fn supply(
        &self,
        ops: &Operators,
    ) -> Result<(archive::Block, Vec<u8>, archive::Block, Vec<u8>)> {
        let data = vec![3; 4096];
        let other = vec![4; 4096];
        let b = archive::Block::of(&data)?;
        let extra = archive::Block::of(&other)?;
        archive::open(&ops.authority, &self.x, self.y.credential())?.deposit(
            Id::new()?,
            &BTreeMap::from([(b.hash, data.clone()), (extra.hash, other.clone())]),
            u64::MAX,
        )?;
        store::save(
            &ops.root.join("policy"),
            &json!({"upstreams":[self.y.id().to_string()],
        "ttl":3600,"max_block_bytes":4096,"concurrency":4}),
        )?;
        Ok((b, data, extra, other))
    }
    fn launch(&self, ops: &Operators) -> Result<Node> {
        start(
            ops,
            "x",
            "archive",
            &["--trade", "trade", "--distribution", "policy"],
        )
    }
    fn account<'a>(&self, ops: &'a Operators, payer: &'a Wallet) -> Account<'a, Wallet> {
        Account {
            network: &ops.authority,
            payer,
            pins: self.pins,
            purpose: Address::of(b"archive/acquisition/1"),
        }
    }
    fn ledger(&self, ops: &Operators) -> payment::Payment<'_> {
        payment::Payment::at(&ops.root.join("bank/payment/providers"), &self.bank)
    }
}

#[then("a direct paid order survives a lost posting reply and a seller restart")]
fn direct(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let m = Market::new(ops)?;
    let seller = start(ops, "x", "archive", &["--trade", "trade"])?;
    let data = vec![68; 4096];
    let b = archive::Block::of(&data)?;
    let payer = m.account(ops, &ops.jo);
    let xc = m.x.credential();
    let mut customer = archive::open(&ops.authority, &ops.jo, xc)?;
    customer.deposit(
        Id::new()?,
        &BTreeMap::from([(b.hash, data.clone())]),
        u64::MAX,
    )?;
    let q = customer.quote(b.hash)?;
    assert!(customer.fetch(Id::new()?, &q).is_err());
    assert!(payer.approve(xc, b, q.clone(), Id::new()?, 1).is_err());
    let order = payer.approve(xc, b, q, Id::new()?, 2)?;
    assert!(m.account(ops, &ops.mira).reserve(order.clone(), 2).is_err());
    let funded = payer.reserve(order, 2)?;
    let (bytes, claim) = customer.receive(m.pins, &ops.jo, funded)?;
    assert_eq!(data, bytes);
    let mut channel = ops.authority.channel(&ops.jo, xc, profiles::ARCHIVE)?;
    let mut lost = archive::ArchiveClient::new(ops.jo.id(), xc, move |pattern, req| {
        let _: archive::Reply = channel.call(pattern, &req)?;
        anyhow::bail!("lost posting reply")
    });
    assert!(
        lost.settle(m.pins, &claim)
            .unwrap_err()
            .to_string()
            .contains("lost posting")
    );
    drop(seller);
    let _restarted = start(ops, "x", "archive", &["--trade", "trade"])?;
    let mut retry = archive::open(&ops.authority, &ops.jo, xc)?;
    let posting = retry.settle(m.pins, &claim)?;
    let (usage, lines) = payer.statement()?;
    assert_eq!(
        (usage.body.posted, usage.body.reserved, usage.body.unused),
        (2, 0, 0)
    );
    assert_eq!(lines.body.orders.len(), 1);
    assert_eq!(
        lines.body.orders[0].posting.as_ref(),
        Some(&posting.posting)
    );
    assert_eq!(m.ledger(ops).balance(m.x.id())?.available, 12);
    Ok(())
}

#[then("two sales at two credits share one purchase at three and exhaust the operator budget")]
fn profit(w: &mut World) -> Result<()> {
    resale(w, false)
}

#[then("an interrupted settlement and a cancelled sale leave the reseller one credit down")]
fn loss(w: &mut World) -> Result<()> {
    resale(w, true)
}

#[then(
    "after restart the reseller can release the expired reservation once and buy a different block"
)]
fn recover_budget(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let mut m = Market::new(ops)?;
    let (a, _, b, bytes) = m.supply(ops)?;
    let account = m.account(ops, &m.x);

    // Drive X's first order explicitly so Y can disappear exactly between
    // funding and dispatch, without racing the automatic buyer.
    let mut upstream = archive::open(&ops.authority, &m.x, m.y.credential())?;
    let quote = upstream.stock_quote(a.hash)?;
    let order = account.approve(m.y.credential(), a, quote, Id::new()?, 3)?;
    let funded = account.reserve(order, 3)?;
    m._supplier.0.kill()?;
    m._supplier.0.wait()?;
    assert!(upstream.receive(m.pins, &m.x, funded).is_err());
    m._supplier = start(ops, "y", "archive", &["--trade", "sell"])?;

    // Only B is requested from now on. Even with ten credits in X's
    // account the three-credit acquisition limit must block this purchase.
    let reseller = m.launch(ops)?;
    let xc = m.x.credential();
    let mut customer = archive::open(&ops.authority, &ops.jo, xc)?;
    let payer = m.account(ops, &ops.jo);
    let request = payer.approve(xc, b, customer.quote(b.hash)?, Id::new()?, 2)?;
    let sale = payer.reserve(request, 2)?;
    let error = customer.receive(m.pins, &ops.jo, sale.clone()).unwrap_err();
    ensure!(
        format!("{error:#}").contains("spending limit reached"),
        "{error:#}"
    );
    drop(reseller);
    let _again = m.launch(ops)?;

    let (usage, lines) = account.statement()?;
    assert_eq!((usage.body.reserved, usage.body.unused), (3, 0));
    assert_eq!(lines.body.orders.len(), 1);
    let original = &lines.body.orders[0].reservation.body;
    // Exercise the custodian's inclusive claim deadline on an authenticated
    // circuit without sleeping through the five-minute claim window.
    let ncs = circuit::Ncs::at(
        &ops.root.join("network/providers"),
        ops.network.credential(),
    );
    let mut channel = ncs.establish(&ops.directory, &m.x, &m.bank, "payment/1")?;
    let mut release = |now| {
        channel.call(circuit::Pattern::Command, &original.order, |caller, id| {
            m.ledger(ops).refund_expired(caller, id, now)
        })
    };
    assert!(release(original.through).is_err());
    release(original.through + 1)?;
    release(original.through + 1)?;
    let (usage, _) = account.statement()?;
    assert_eq!(
        (usage.body.reserved, usage.body.unused, usage.body.refunded),
        (0, 3, 3)
    );

    let mut customer = archive::open(&ops.authority, &ops.jo, xc)?;
    let (received, claim) = customer.receive(m.pins, &ops.jo, sale)?;
    assert_eq!(received, bytes);
    customer.settle(m.pins, &claim)?;
    let (usage, lines) = account.statement()?;
    assert_eq!(
        (usage.body.posted, usage.body.reserved, usage.body.unused),
        (3, 0, 0)
    );
    assert_eq!(lines.body.orders.len(), 2);
    for line in lines.body.orders {
        let expired = line.reservation.body == *original;
        assert_eq!(line.returned, expired);
        assert_eq!(line.posting.is_some(), !expired);
    }
    assert_eq!(m.ledger(ops).balance(m.x.id())?.available, 9);
    assert_eq!(m.ledger(ops).balance(m.y.id())?.available, 3);
    assert_eq!(m.ledger(ops).balance(ops.jo.id())?.available, 8);
    Ok(())
}

fn resale(w: &mut World, cancel: bool) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let mut m = Market::new(ops)?;
    let (b, data, extra, _) = m.supply(ops)?;
    let mut seller = m.launch(ops)?;
    let xc = m.x.credential();
    let pins = m.pins;
    let fund = |wallet: &Wallet, block: archive::Block| -> Result<_> {
        let q = archive::open(&ops.authority, wallet, xc)?.quote(block.hash)?;
        assert_eq!(q.body.terms.price, 2);
        let account = Account {
            network: &ops.authority,
            payer: wallet,
            pins,
            purpose: Address::of(b"reader"),
        };
        account.reserve(account.approve(xc, block, q, Id::new()?, 2)?, 6)
    };
    let jo = fund(&ops.jo, b)?;
    let mira = fund(&ops.mira, b)?;
    assert_eq!(m.ledger(ops).balance(m.x.id())?.reserved, 0);
    if cancel {
        // Force the clearer offline after the buyer has funded delivery. X
        // must retain the verified bytes and receipt without earning a fee.
        m._clearer.0.kill()?;
        m._clearer.0.wait()?;
        let mut client = archive::open(&ops.authority, &ops.jo, xc)?;
        assert!(client.receive(pins, &ops.jo, jo.clone()).is_err());
        let pending = ops
            .root
            .join("x/upstream")
            .join(b.hash.to_string())
            .join("verified");
        assert_eq!(std::fs::read(&pending)?, data);
        assert_eq!(m.ledger(ops).balance(m.x.id())?.reserved, 3);
        drop(seller);
        m._clearer = start(
            ops,
            "clear",
            "clear",
            &["--custodian", &m.bank.id().to_string()],
        )?;
        seller = m.launch(ops)?;
    }
    let purchase =
        |wallet: &Wallet, funded: archive::paid::Funded, disconnect: bool| -> Result<()> {
            if disconnect {
                let mut channel = ops.authority.channel(wallet, xc, profiles::ARCHIVE)?;
                let _: archive::Reply = channel.call(
                    circuit::Pattern::Command,
                    &archive::Request::FundedFetch {
                        funded: Box::new(funded),
                        offset: 0,
                    },
                )?;
                return Ok(());
            }
            let mut customer = archive::open(&ops.authority, wallet, xc)?;
            let (received, claim) = customer.receive(pins, wallet, funded)?;
            ensure!(received == data);
            let posting = customer.settle(pins, &claim)?;
            assert_eq!(customer.settle(pins, &claim)?, posting);
            Ok(())
        };
    std::thread::scope(|scope| -> Result<()> {
        let first = scope.spawn(|| purchase(&ops.jo, jo, cancel));
        purchase(&ops.mira, mira, false)?;
        first.join().unwrap()
    })?;
    drop(seller);
    let _again = m.launch(ops)?;
    let third = fund(&ops.mira, extra)?;
    let mut customer = archive::open(&ops.authority, &ops.mira, xc)?;
    assert!(customer.receive(pins, &ops.mira, third).is_err());
    assert!(customer.have(extra.hash)?.is_none());
    let (usage, lines) = m.account(ops, &m.x).statement()?;
    assert_eq!(
        (usage.body.posted, usage.body.reserved, usage.body.unused),
        (3, 0, 0)
    );
    assert_eq!(lines.body.orders.len(), 1);
    let receipt = &lines.body.orders[0];
    assert_eq!(receipt.reservation.body.payer, m.x.credential());
    assert_eq!(receipt.reservation.body.payee, m.y.credential());
    assert_eq!(receipt.posting.as_ref().unwrap().body.paid, 3);
    let account = m.ledger(ops).participant(m.x.id())?;
    account.verify(pins.custodian)?;
    assert_eq!(account.body.available, if cancel { 9 } else { 11 });
    let income: Vec<_> = account
        .body
        .lines
        .iter()
        .filter(|l| l.reservation.body.payee == xc)
        .collect();
    assert_eq!(
        income.iter().filter(|l| l.posting.is_some()).count(),
        if cancel { 1 } else { 2 }
    );
    for sale in income {
        assert!(
            [ops.mira.credential(), ops.jo.credential()].contains(&sale.reservation.body.payer)
        );
        if let Some(p) = &sale.posting {
            assert_eq!(p.body.paid, 2);
        }
    }
    assert_eq!(m.ledger(ops).balance(m.y.id())?.available, 3);
    let upstream = ops
        .root
        .join("y/archive/providers")
        .join(m.y.id().to_string())
        .join("market/orders");
    assert_eq!(std::fs::read_dir(upstream)?.count(), 1);
    Ok(())
}
