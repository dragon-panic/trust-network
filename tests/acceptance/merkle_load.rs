//! A prescribed buyer queue admits four readers per Archive. Include queue
//! time in playback latency. Each cold buyer starts with the publisher's pin.
use crate::{
    World, archive_trade::start, block_market::provision_role, resource_operators::Operators,
};
use anyhow::{Result, ensure};
use cucumber::then;
use serde_json::json;
use service_host::directory_host::{self, Enrollment};
use std::{
    collections::BTreeMap,
    sync::{Barrier, Condvar, Mutex},
    time::{Instant, UNIX_EPOCH},
};
use trust_network::{
    Address, Authority, Credential, Id, Wallet,
    archive::{
        self, Cache, graph,
        paid::{Account, Accounts},
    },
    cas::{Mode, Share, merkle},
    resolution::Registration,
};

#[derive(Default)]
struct Queue {
    state: Mutex<(usize, usize, usize)>,
    wait: Condvar,
}
impl Queue {
    fn run<T>(&self, body: impl FnOnce() -> T) -> T {
        let mut q = self.state.lock().unwrap();
        if q.0 == 4 {
            q.1 += 1;
            q.2 = q.2.max(q.1);
            q = self.wait.wait_while(q, |v| v.0 == 4).unwrap();
            q.1 -= 1;
        }
        q.0 += 1;
        drop(q);
        let out = body();
        self.state.lock().unwrap().0 -= 1;
        self.wait.notify_one();
        out
    }
}

type Inventory = BTreeMap<Address, Vec<u8>>;
#[derive(Default)]
struct Local(Mutex<Inventory>);
impl Cache for Local {
    fn get(&self, h: Address) -> Result<Option<Vec<u8>>> {
        Ok(self.0.lock().unwrap().get(&h).cloned())
    }
    fn put(&self, h: Address, data: &[u8]) -> Result<()> {
        ensure!(self.0.lock().unwrap().insert(h, data.to_vec()).is_none());
        Ok(())
    }
}
struct Batch {
    edition: Share,
    source: Vec<u8>,
    objects: Inventory,
}
struct Purchase {
    first: u128,
    done: u128,
    evidence: usize,
    amount: u64,
    orders: usize,
}
impl Batch {
    fn read(
        &self,
        payer: &Wallet,
        seller: Credential,
        pins: Accounts,
        network: &Authority,
        kind: &str,
        start: Instant,
    ) -> Result<Purchase> {
        let mut account = Account {
            network,
            payer,
            pins,
            purpose: self.edition.root,
        };
        account.purpose = Address::of(kind.as_bytes());
        let mut client = archive::open(network, payer, seller)?;
        let mut evidence = 0;
        let mut amount = 0;
        let mut first = None;
        let mut orders = 0;
        let length = self.source.len() as u64;
        let mut output = vec![];
        let cache = Local::default();
        // Playback starts after the first paid unit covering position zero
        // settles and the first byte decrypts. Completion includes all posts.
        let opening = |when: &mut Option<u128>| -> Result<()> {
            let mut byte = vec![];
            merkle::read(
                &self.edition,
                length,
                0..1,
                |h| Ok(cache.get(h)?.unwrap()),
                &mut byte,
            )?;
            assert_eq!(byte, [self.source[0]]);
            *when = Some(start.elapsed().as_micros());
            Ok(())
        };
        if kind == "individual" {
            merkle::read(
                &self.edition,
                length,
                0..length,
                |h| {
                    let quote = client.stock_quote(h)?;
                    let order = account.approve(seller, quote.body.block, quote, Id::new()?, 1)?;
                    let (bytes, claim) = client.receive(pins, payer, account.reserve(order, 5)?)?;
                    let settled = client.settle(pins, &claim)?;
                    amount += settled.posting.body.paid;
                    orders += 1;
                    evidence += serde_json::to_vec(&(&claim, settled))?.len();
                    cache.put(h, &bytes)?;
                    if orders == 2 {
                        opening(&mut first)?;
                    }
                    Ok(bytes)
                },
                &mut output,
            )?;
        } else {
            let selections = if kind == "range" {
                vec![
                    graph::Selection::Range { first: 0, count: 2 },
                    graph::Selection::Range { first: 2, count: 2 },
                ]
            } else {
                vec![graph::Selection::Whole]
            };
            for selection in selections {
                let request = graph::Request {
                    operation: Id::new()?,
                    buyer: payer.credential(),
                    root: self.edition.root,
                    selection,
                    ceiling: if kind == "range" { 2 } else { 4 },
                    deadline: UNIX_EPOCH.elapsed()?.as_secs() + 240,
                };
                let quote = client.graph_quote(&request)?;
                let approval = account.approve_graph(seller, &request, quote)?;
                let funded = account.reserve_graph(approval, 4)?;
                let receipt = client.graph_accept(pins, &funded)?;
                let claim = client.verify_graph(pins, payer, &funded, &receipt, &cache)?;
                let settled = client.settle_graph(pins, &claim)?;
                amount += settled.posting.body.paid;
                orders += 1;
                evidence += serde_json::to_vec(&(&claim, settled))?.len();
                if orders == 1 {
                    opening(&mut first)?;
                }
            }
            merkle::read(
                &self.edition,
                length,
                0..length,
                |h| Ok(cache.get(h)?.unwrap()),
                &mut output,
            )?;
        }
        let done = start.elapsed().as_micros();
        assert_eq!(self.source, output);
        assert_eq!(amount, if kind == "individual" { 5 } else { 4 });
        assert_eq!(*cache.0.lock().unwrap(), self.objects);
        let (usage, lines) = account.statement()?;
        assert_eq!(
            (
                usage.body.posted,
                usage.body.reserved,
                lines.body.orders.len()
            ),
            (amount, 0, orders)
        );
        Ok(Purchase {
            first: first.unwrap(),
            done,
            evidence,
            amount,
            orders,
        })
    }
    fn wave(&self, w: &World, n: usize, separate: bool, kind: &str) -> Result<()> {
        let path = w.temp.0.join(format!("{kind}{n}{separate}"));
        let ops = Operators::new(&path)?;
        let readers = (0..n).map(|_| Wallet::new()).collect::<Result<Vec<_>>>()?;
        let sellers = (0..if separate { n } else { 1 })
            .map(|_| Wallet::new())
            .collect::<Result<Vec<_>>>()?;
        directory_host::enroll(
            &path.join("network"),
            Enrollment {
                participants: readers
                    .iter()
                    .map(|r| {
                        r.sign(Registration {
                            network: ops.network.id(),
                            recovery: ops.network.credential(),
                        })
                    })
                    .collect::<Result<_>>()?,
                permissions: readers.iter().map(|r| (r.id(), ops.network.id())).collect(),
                identity: None,
            },
        )?;
        let bank = Wallet::new()?;
        let clear = Wallet::new()?;
        let pins = Accounts {
            custodian: bank.credential(),
            clearer: clear.credential(),
        };
        let mut buyers = readers.iter().map(Wallet::id).collect::<Vec<_>>();
        let credits = buyers.iter().map(|b| (*b, 5)).collect::<Vec<_>>();
        buyers.push(clear.id());
        provision_role(&ops, "bank", "payment", &bank, &buyers)?;
        provision_role(
            &ops,
            "clear",
            "clearer",
            &clear,
            &sellers.iter().map(Wallet::id).collect::<Vec<_>>(),
        )?;
        store::save(
            &path.join("credits"),
            &json!({"clearer":pins.clearer,"credits":credits}),
        )?;
        store::save(
            &path.join("sell"),
            &json!({"pins":pins,"sale_price":1,"max_price":0,"budget":0,"expires":u64::MAX}),
        )?;
        let _bank = start(&ops, "bank", "ledger", &["--opening", "credits"])?;
        let _clear = start(
            &ops,
            "clear",
            "clear",
            &["--custodian", &bank.id().to_string()],
        )?;
        let mut nodes = vec![];
        let mut queues = vec![];
        for (i, seller) in sellers.iter().enumerate() {
            let name = format!("x{i}");
            let mut allowed = if separate {
                vec![readers[i].id()]
            } else {
                buyers[..n].to_vec()
            };
            allowed.push(ops.mira.id());
            provision_role(&ops, &name, "archive", seller, &allowed)?;
            nodes.push(start(&ops, &name, "archive", &["--trade", "sell"])?);
            archive::open(&ops.authority, &ops.mira, seller.credential())?.deposit(
                Id::new()?,
                &self.objects,
                u64::MAX,
            )?;
            queues.push(Queue::default());
        }
        let gate = &Barrier::new(n);
        let results = std::thread::scope(|s| {
            let jobs = readers
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let j = i % sellers.len();
                    let seller = sellers[j].credential();
                    let queue = &queues[j];
                    let network = &ops.authority;
                    s.spawn(move || {
                        gate.wait();
                        let clock = Instant::now();
                        queue.run(|| self.read(r, seller, pins, network, kind, clock))
                    })
                })
                .collect::<Vec<_>>();
            jobs.into_iter()
                .map(|t| t.join().unwrap())
                .collect::<Result<Vec<_>>>()
        })?;
        let percentiles = |mut v: Vec<u128>| {
            v.sort_unstable();
            [v[(n - 1) / 2], v[(n * 95).div_ceil(100) - 1]]
        };
        let stored = self.objects.values().map(Vec::len).sum::<usize>();
        let charged = results.iter().map(|r| r.amount).sum::<u64>();
        let peak = queues
            .iter()
            .map(|q| q.state.lock().unwrap().2)
            .max()
            .unwrap();
        println!(
            "{}",
            json!({"order":kind,"readers":n,"separate":separate,
          "play_us":percentiles(results.iter().map(|r|r.first).collect()),
          "finish_us":percentiles(results.iter().map(|r|r.done).collect()),
          "seed":stored*sellers.len(),"peer":stored*n,"ids":0,"retries":0,
          "peak_waiting":peak,"claims":results.iter().map(|r|r.orders).sum::<usize>(),
          "evidence":results.iter().map(|r|r.evidence).sum::<usize>(),"reserved_total":charged,"posted":charged,
          "open":0,"risk_per_sale":match kind{"individual"=>1,"range"=>2,_=>4}})
        );
        Ok(())
    }
}

#[then("paid readers verify every delivery through a shared Archive and separate Archives")]
fn load(w: &mut World) -> Result<()> {
    let mut objects = Inventory::new();
    let source = (0..251u8)
        .cycle()
        .take(4 * Mode::Small.capacity())
        .collect::<Vec<_>>();
    let (edition, _) = merkle::pack(&source[..], source.len() as u64, Mode::Small, |h, b| {
        objects.insert(h, b.to_vec());
        Ok(())
    })?;
    let batch = Batch {
        edition,
        source,
        objects,
    };
    for n in [1, 10, 100] {
        for separate in [false, true] {
            for kind in ["whole", "range", "individual"] {
                batch.wave(w, n, separate, kind)?;
            }
        }
    }
    Ok(())
}
