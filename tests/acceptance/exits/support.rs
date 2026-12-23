//! Simulated allocation agents propose charges to Jo's signing host. The
//! custodian is independent of both agents and keeps the actual balance.
use super::*;
use circuit::{Ncs, Pattern};
use payment::{Funding, Instruction, Limit, Payment, Posting, Unit};
use serde::Deserialize;
use std::path::PathBuf;
use trust_network::{Credential, Statement};

#[derive(Clone, Serialize, Deserialize)]
struct Mandate {
    agent: Credential,
    allocations: Vec<(Credential, u64, bool)>,
    cap: u64,
}
impl Statement for Mandate {
    const SCHEMA: &'static str = "trial/support-plan/1";
}
#[derive(Clone, Serialize, Deserialize)]
struct Bill {
    plan: Address,
    month: u64,
    payee: Credential,
    amount: u64,
}
impl Statement for Bill {
    const SCHEMA: &'static str = "trial/support-bill/1";
}

struct Host<'a> {
    ops: &'a Operators,
    home: PathBuf,
    bank: Wallet,
    clear: Wallet,
    purpose: Address,
}

impl<'a> Host<'a> {
    fn open(ops: &'a Operators) -> Result<Self> {
        let home = ops.root.join("support");
        Ok(Self {
            ops,
            bank: store::load(&home.join("bank"))?,
            clear: store::load(&home.join("clear"))?,
            home,
            purpose: Address::of(b"support"),
        })
    }
    fn plan(&self) -> Result<Signed<Mandate>> {
        let name = if self.home.join("retired").exists() {
            "new-plan"
        } else {
            "plan"
        };
        let plan: Signed<Mandate> = store::load(&self.home.join(name))?;
        plan.verify(self.ops.jo.credential())?;
        Ok(plan)
    }
    fn ledger(&self) -> Payment<'_> {
        Payment::at(&self.home, &self.bank)
    }
    fn request(&self, agent: &Wallet, month: u64, index: usize) -> Result<Signed<Bill>> {
        let p = self.plan()?;
        let (payee, amount, _) = p.body.allocations[index];
        agent.sign(Bill {
            plan: p.reference()?,
            month,
            payee,
            amount,
        })
    }
    fn pending(&self) -> bool {
        self.home.join("pending").exists()
    }
    fn charge(&self, request: Signed<Bill>, lose: bool) -> Result<()> {
        ensure!(!self.pending(), "reconcile the debit first");
        let p = self.plan()?;
        request.verify(p.body.agent)?;
        let bill = &request.body;
        ensure!(
            bill.plan == p.reference()?
                && p.body
                    .allocations
                    .contains(&(bill.payee, bill.amount, false)),
            "unauthorized allocation"
        );
        let payer = &self.ops.jo;
        let network = self.ops.network.credential();
        let dir = directory::Directory::attach(&self.home, network);
        let ncs = Ncs::at(&self.home, network);
        let mut channel = ncs.establish(&dir, payer, &self.bank, "payment/1")?;
        let ledger = self.ledger();
        let limit = Limit {
            payer: payer.id(),
            purpose: self.purpose,
            cap: p.body.cap,
        };
        channel.call(Pattern::Command, &limit, |caller, l| {
            ledger.authorize_limit(caller, l)
        })?;
        let terms = Funding {
            order: orders::OrderId {
                production: payer.id(),
                reference: Id::for_obligation(Address::of(&serde_json::to_vec(&(
                    self.purpose,
                    bill.payee.id,
                    bill.month,
                ))?)),
            },
            offer: self.purpose,
            payer: payer.credential(),
            payee: bill.payee,
            clearer: self.clear.credential(),
            arbiter: self.clear.credential(),
            custodian: self.bank.credential(),
            unit: Unit::CooperativeCredit,
            limit: bill.amount,
            through: bill.month,
        };
        store::save(&self.home.join("pending"), &terms)?;
        let funds = channel.call(Pattern::Command, &terms, |c, t| {
            ledger.reserve_under_limit(c, self.purpose, t, bill.month)
        })?;
        let instruction = self.clear.sign(Instruction {
            order: terms.order,
            reservation: funds.reference()?,
            payee: bill.payee.id,
            unit: terms.unit,
            amount: bill.amount,
        })?;
        let mut clearing = ncs.establish(&dir, &self.clear, &self.bank, "payment/1")?;
        let posted = clearing.call(Pattern::Command, &instruction, |c, i| {
            ledger.post(c, i, bill.month)
        })?;
        if !lose {
            self.accept(&terms, &posted)?;
        }
        Ok(())
    }
    fn accept(&self, f: &Funding, r: &Signed<Posting>) -> Result<()> {
        r.verify(self.bank.credential())?;
        ensure!(r.body.order == f.order && r.body.payee == f.payee.id && r.body.paid == f.limit);
        store::save(&self.home.join(format!("receipt-{}", f.through)), r)?;
        fs::remove_file(self.home.join("pending"))?;
        Ok(())
    }
    fn reconcile(&self) -> Result<()> {
        let network = self.ops.network.credential();
        let dir = directory::Directory::attach(&self.home, network);
        let ncs = Ncs::at(&self.home, network);
        let mut channel = ncs.establish(&dir, &self.ops.jo, &self.bank, "payment/1")?;
        let (_, lines) = channel.call(Pattern::Query, &self.purpose, |c, p| {
            self.ledger().statement(c, p)
        })?;
        lines.verify(self.bank.credential())?;
        let terms: Funding = store::load(&self.home.join("pending"))?;
        let entry = lines
            .body
            .orders
            .iter()
            .find(|l| l.reservation.body == terms)
            .unwrap();
        self.accept(&terms, entry.posting.as_ref().unwrap())
    }
    fn switch(&self, new: &Wallet) -> Result<()> {
        ensure!(!self.pending(), "unresolved payment");
        let mut plan = self.plan()?.body;
        plan.agent = new.credential();
        store::save(&self.home.join("new-plan"), &self.ops.jo.sign(plan)?)?;
        fs::rename(self.home.join("original"), self.home.join("retired"))?;
        Ok(())
    }
}

pub(super) fn prepare(ops: &Operators) -> Result<()> {
    let home = ops.root.join("support");
    fs::create_dir(&home)?;
    for name in ["bank", "clear", "original", "replacement"] {
        store::save(&home.join(name), &Wallet::new()?)?;
    }
    let h = Host::open(ops)?;
    let dir = directory::Directory::attach(&home, ops.network.credential());
    let ncs = Ncs::at(&home, ops.network.credential());
    for w in [&h.bank, &h.clear, &ops.jo] {
        dir.register(
            &ops.network,
            w.sign(directory::Registration {
                network: ops.network.id(),
                recovery: ops.network.credential(),
            })?,
            None,
        )?;
    }
    for w in [&h.clear, &ops.jo] {
        ncs.permit(
            &ops.network,
            trust_network::Id::new()?,
            w.id(),
            h.bank.id(),
            true,
        )?;
    }
    h.ledger().admit(h.clear.credential())?;
    h.ledger().issue_opening(ops.jo.id(), 10)?;
    let agent: Wallet = store::load(&home.join("original"))?;
    store::save(
        &home.join("plan"),
        &ops.jo.sign(Mandate {
            agent: agent.credential(),
            allocations: vec![
                (ops.mira.credential(), 2, false),
                (ops.network.credential(), 1, true),
            ],
            cap: 6,
        })?,
    )?;
    h.charge(h.request(&agent, 1, 0)?, false)
}

pub(super) fn audit(ops: &Operators, changed: bool) -> Result<usize> {
    let h = Host::open(ops)?;
    let initial: Signed<Mandate> = store::load(&h.home.join("plan"))?;
    initial.verify(ops.jo.credential())?;
    let p = h.plan()?;
    assert_eq!(p.body.agent != initial.body.agent, changed);
    assert_eq!(initial.body.allocations, p.body.allocations);
    assert_eq!(p.body.cap, 6);
    let balance = h.ledger().balance(ops.jo.id())?;
    assert_eq!(balance.reserved, 0);
    assert_eq!(balance.available, 10 - balance.postings * 2);
    assert_eq!(
        h.ledger().balance(ops.mira.id())?.available,
        balance.postings * 2
    );
    for month in 1..=balance.postings {
        let r: Signed<Posting> = store::load(&h.home.join(format!("receipt-{month}")))?;
        r.verify(h.bank.credential())?;
        assert_eq!((r.body.payee, r.body.paid), (ops.mira.id(), 2));
    }
    Ok(usize::from(h.pending()))
}

pub(super) fn handoff(
    ops: &Operators,
    f: &Fixture,
    change: bool,
    fault: bool,
    m: &mut Measure,
) -> Result<()> {
    let h = Host::open(ops)?;
    let old = store::load(&h.home.join("original"))?;
    let new = store::load(&h.home.join("replacement"))?;
    let stale = h.request(&old, 3, 0)?;
    h.charge(h.request(&old, 2, 0)?, fault)?;
    let start = Instant::now();
    if fault {
        assert!(h.pending() && h.switch(&new).is_err() && h.charge(stale.clone(), false).is_err());
        m.pending_peak = 1;
        m.interrupted = true;
        f.offline(ops)?;
        Host::open(ops)?.reconcile()?;
        m.steps.push("recover missing receipt from custodian");
    }
    let agent = if change {
        h.switch(&new)?;
        assert!(h.charge(stale, false).is_err());
        m.steps.push("retire old signing authority");
        m.decisions.push("approve new agent and schedule");
        m.payment = true;
        m.unavailable_ms = start.elapsed().as_millis();
        &new
    } else {
        &old
    };
    assert!(h.charge(h.request(agent, 3, 1)?, false).is_err());
    for _ in 0..2 {
        h.charge(h.request(agent, 3, 0)?, false)?;
    }
    assert_eq!(h.ledger().balance(ops.jo.id())?.postings, 3);
    Ok(())
}
