use crate::World;
use anyhow::{Result, ensure};
use cucumber::then;
use trust_network::{Address, Id, Wallet};

#[derive(serde::Serialize, serde::Deserialize)]
struct Mandate {
    purpose: Address,
    payee: Id,
    monthly: u64,
    stop: Option<u64>,
}
impl trust_network::Statement for Mandate {
    const SCHEMA: &'static str = "trial/voluntary-support/1";
}

// Exercise actual custodian balances and duplicate suppression under a
// simulated monthly mandate. This clock is independent of Archive leases.
#[then("a monthly contribution posts once and cancellation stops future payments")]
fn support(w: &mut World) -> Result<()> {
    use circuit::{Ncs, Pattern};
    use payment::{Funding, Instruction, Limit, Payment, Unit};
    let bank = Wallet::new()?;
    let clear = Wallet::new()?;
    let payer = &Wallet::new()?;
    let network = Wallet::new()?;
    let mira = Wallet::new()?;
    let home = w.temp.0.join("support");
    let directory = directory::Directory::attach(&home, network.credential());
    let ncs = Ncs::at(&home, network.credential());
    for w in [&bank, &clear, payer] {
        directory.register(
            &network,
            w.sign(directory::Registration {
                network: network.id(),
                recovery: network.credential(),
            })?,
            None,
        )?;
    }
    for w in [&clear, payer] {
        ncs.permit(&network, trust_network::Id::new()?, w.id(), bank.id(), true)?;
    }
    let ledger = Payment::at(&home, &bank);
    ledger.admit(clear.credential())?;
    ledger.issue_opening(payer.id(), 8)?;
    let purpose = Address::of(format!("personal-support/{}", mira.id()).as_bytes());
    let limit = Limit {
        payer: payer.id(),
        purpose,
        cap: 6,
    };
    let mut channel = ncs.establish(&directory, payer, &bank, "payment/1")?;
    channel.call(Pattern::Command, &limit, |caller, l| {
        ledger.authorize_limit(caller, l)
    })?;
    let mut clearing = ncs.establish(&directory, &clear, &bank, "payment/1")?;
    let schedule = home.join("mandate");
    let cancelled = home.join("cancellation");
    store::save(
        &schedule,
        &payer.sign(Mandate {
            purpose,
            payee: mira.id(),
            monthly: 2,
            stop: None,
        })?,
    )?;
    for month in [1, 1, 2, 3] {
        if month == 2 {
            store::save(
                &cancelled,
                &payer.sign(Mandate {
                    purpose,
                    payee: mira.id(),
                    monthly: 2,
                    stop: Some(month),
                })?,
            )?;
        }
        let mandate: trust_network::Signed<Mandate> = store::load(if cancelled.try_exists()? {
            &cancelled
        } else {
            &schedule
        })?;
        mandate.verify(payer.credential())?;
        ensure!(mandate.body.purpose == purpose && mandate.body.payee == mira.id());
        if mandate.body.stop.is_some_and(|end| month >= end) {
            continue;
        }
        let terms = Funding {
            order: orders::OrderId {
                production: payer.id(),
                reference: Id::for_obligation(Address::of(format!("{purpose}/{month}").as_bytes())),
            },
            offer: purpose,
            payer: payer.credential(),
            payee: mira.credential(),
            clearer: clear.credential(),
            arbiter: clear.credential(),
            custodian: bank.credential(),
            unit: Unit::CooperativeCredit,
            limit: mandate.body.monthly,
            through: month,
        };
        let funds = channel.call(Pattern::Command, &terms, |caller, f| {
            ledger.reserve_under_limit(caller, purpose, f, month)
        })?;
        let instruction = clear.sign(Instruction {
            order: terms.order,
            reservation: funds.reference()?,
            payee: mira.id(),
            unit: terms.unit,
            amount: mandate.body.monthly,
        })?;
        let receipt = clearing.call(Pattern::Command, &instruction, |caller, i| {
            ledger.post(caller, i, month)
        })?;
        receipt.verify(bank.credential())?;
        assert_eq!((receipt.body.payee, receipt.body.paid), (mira.id(), 2));
    }
    let jo = ledger.balance(payer.id())?;
    assert_eq!((jo.available, jo.reserved, jo.postings), (6, 0, 1));
    let credited = ledger.balance(mira.id())?.available;
    assert_eq!(credited, 2);
    println!(
        "{}",
        serde_json::json!({"postings":jo.postings,"available":jo.available,"credited":credited})
    );
    Ok(())
}
