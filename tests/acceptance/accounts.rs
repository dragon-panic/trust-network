use super::{World, orders};
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use files::FileRoles;
use std::sync::Barrier;
use trust_tests::{
    circuit::Pattern,
    clearing::{Clearinghouse, Evidence, Pickup, ReceiptBundle, Settlement},
    crypto::{Address, Id, Signed, Wallet},
    lab::Lab,
    payment::{Funding, Instruction, Payment, Posting, Ruling, Unit},
};

#[derive(Default)]
pub(super) struct Case {
    hold_operation: Option<Id>,
    joined: Option<Id>,
    dispute: Option<Id>,
    funds: Option<Signed<Funding>>,
    evidence: Option<Evidence>,
    settlement: Option<Settlement>,
    first: Option<Signed<Posting>>,
    second: Option<Signed<Posting>>,
    failure: Option<String>,
    concurrent: Vec<bool>,
    bundle: Option<ReceiptBundle>,
}

#[given("an inspection offer at two credits per eligible KiB up to sixty KiB")]
fn offer(w: &mut World) -> Result<()> {
    orders::prepare(w, false)
}
#[given("the production reserves 120 credits with its chosen payment provider")]
fn reserve(w: &mut World) -> Result<()> {
    let job = w.orders.job.as_ref().unwrap();
    w.accounts.funds = Some(job.reserve(w.lab()?)?);
    Ok(())
}
fn evidence(w: &mut World) -> Result<Evidence> {
    orders::accept(w)?;
    orders::complete(w)?;
    let lab = w.lab()?;
    let job = w.orders.job.as_ref().unwrap();
    let reader = lab.wallet("reader")?;
    let completion = lab.call(
        &reader,
        "runner",
        Pattern::Query,
        &job.offer.body.order,
        |s, c, id| trust_tests::orders::Function::at(&lab.providers, s).collect(c, id, 25),
    )?;
    let pickup = Pickup::after_reading(&reader, &completion, &job.bytes)?;
    Ok(Evidence {
        order: job.record.clone().unwrap(),
        reservation: w.accounts.funds.clone().unwrap(),
        completion,
        pickup,
    })
}
fn assess(lab: &Lab, e: &Evidence) -> Result<Settlement> {
    lab.call(
        &lab.wallet("reader")?,
        "clearer",
        Pattern::Command,
        e,
        |s, c, evidence| {
            Clearinghouse::at(&lab.providers, s, lab.attachment.parties()?).assess(c, evidence)
        },
    )
}
fn post(lab: &Lab, instruction: &Signed<Instruction>) -> Result<Signed<Posting>> {
    lab.call(
        &lab.wallet("clearer")?,
        "payment",
        Pattern::Command,
        instruction,
        |s, c, i| Payment::at(&lab.providers, s).post(c, i, 30),
    )
}
fn earn(w: &mut World) -> Result<()> {
    let e = evidence(w)?;
    w.accounts.settlement = Some(assess(w.lab()?, &e)?);
    w.accounts.evidence = Some(e);
    Ok(())
}
#[when("the runner reports 45 eligible KiB and the named reader acknowledges that output")]
fn confirm(w: &mut World) -> Result<()> {
    earn(w)
}
#[then("the clearinghouse signs a calculation for 90 credits")]
fn earned(w: &mut World) -> Result<()> {
    let c = &w.accounts.settlement.as_ref().unwrap().calculation;
    c.verify(w.lab()?.attachment.role("clearer")?)?;
    assert_eq!(c.body.eligible_kib, 45);
    assert_eq!(c.body.earned, 90);
    Ok(())
}
#[then("the payment account still shows a reservation for 120 credits")]
fn still_reserved(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let p = lab.wallet("payment")?;
    let view = Payment::at(&lab.providers, &p).balance(lab.attachment.role("mira")?.id)?;
    assert_eq!(view.reserved, 120);
    assert_eq!(view.postings, 0);
    Ok(())
}

#[when("the same earned 90 credit instruction reaches the custodian twice")]
fn double(w: &mut World) -> Result<()> {
    earn(w)?;
    let lab = w.lab()?;
    let instruction = &w.accounts.settlement.as_ref().unwrap().instruction;
    let first = post(lab, instruction)?;
    let second = post(&Lab::open(&lab.path)?, instruction)?;
    w.accounts.first = Some(first);
    w.accounts.second = Some(second);
    Ok(())
}
#[then("the provider returns the same signed execution receipt twice")]
fn same_receipt(w: &mut World) -> Result<()> {
    assert_eq!(w.accounts.first, w.accounts.second);
    w.accounts
        .first
        .as_ref()
        .unwrap()
        .verify(w.lab()?.attachment.role("payment")?)
}
#[then("the runner receives 90 credits and the production recovers 30")]
fn balances(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let p = lab.wallet("payment")?;
    let service = Payment::at(&lab.providers, &p);
    let owner = service.balance(lab.attachment.role("mira")?.id)?;
    let payee = service.balance(lab.attachment.role("runner")?.id)?;
    assert_eq!(
        (owner.available, owner.reserved, owner.postings),
        (1_000_000 - 90, 0, 1)
    );
    assert_eq!(payee.available, 90);
    assert_eq!(w.accounts.first.as_ref().unwrap().body.released, 30);
    Ok(())
}
#[when("the reader's signed acknowledgment identifies a different output")]
fn disagree(w: &mut World) -> Result<()> {
    let mut e = evidence(w)?;
    let mut different = e.pickup.body.clone();
    different.observed.digest = Address::of(b"different output");
    e.pickup = w.lab()?.wallet("reader")?.sign(different)?;
    w.accounts.failure = Some(assess(w.lab()?, &e).unwrap_err().to_string());
    Ok(())
}
#[then("the clearinghouse cannot issue a posting instruction")]
fn no_instruction(w: &mut World) {
    assert!(w.accounts.failure.as_ref().unwrap().contains("disagree"));
    assert!(w.accounts.settlement.is_none());
}
#[when("a different clearinghouse signs a correctly shaped payment instruction")]
fn substituted(w: &mut World) -> Result<()> {
    earn(w)?;
    let instruction = &w.accounts.settlement.as_ref().unwrap().instruction;
    let changed = Wallet::new()?.sign(instruction.body.clone())?;
    w.accounts.failure = Some(post(w.lab()?, &changed).unwrap_err().to_string());
    Ok(())
}
#[then("the custodian refuses the instruction")]
fn refused(w: &mut World) {
    assert!(
        w.accounts
            .failure
            .as_deref()
            .unwrap()
            .contains("unrecognized signer")
    );
}
#[when("a replacement payment service receives the original instruction")]
fn replace(w: &mut World) -> Result<()> {
    earn(w)?;
    let lab = w.lab()?;
    let next = Wallet::new()?;
    lab.register(&next)?;
    let clearer = lab.wallet("clearer")?;
    lab.ncs()?.permit(
        &lab.wallet("ncs")?,
        trust_network::Id::new()?,
        clearer.id(),
        next.id(),
        true,
    )?;
    let service = Payment::at(&lab.providers, &next);
    service.admit(clearer.credential())?;
    let result = lab.session(&clearer, &next, "payment/1", |c| {
        c.call(
            Pattern::Command,
            &w.accounts.settlement.as_ref().unwrap().instruction,
            |ctx, i| service.post(ctx, i, 30),
        )
    });
    w.accounts.failure = Some(result.unwrap_err().to_string());
    Ok(())
}
#[then("the replacement cannot spend the original reservation")]
fn wrong_custodian(w: &mut World) -> Result<()> {
    assert!(
        w.accounts
            .failure
            .as_ref()
            .unwrap()
            .contains("unknown reservation")
    );
    still_reserved(w)
}

#[when("two requests compete for the last available credits")]
fn race(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let cashier = lab.wallet("payment")?;
    let available = Payment::at(&lab.providers, &cashier)
        .balance(lab.attachment.role("mira")?.id)?
        .available;
    let barrier = Barrier::new(2);
    let results = std::thread::scope(|scope| -> Result<Vec<bool>> {
        let mut handles = Vec::new();
        let funds = w.accounts.funds.as_ref().unwrap();
        for _ in 0..2 {
            let mut f = funds.body.clone();
            f.order.reference = Id::new()?;
            f.limit = available;
            let gate = &barrier;
            handles.push(scope.spawn(move || -> Result<bool> {
                let payer = lab.wallet("mira")?;
                gate.wait();
                let result = lab.call(&payer, "payment", Pattern::Command, &f, |s, c, req| {
                    Payment::at(&lab.providers, s).reserve(c, req, 25)
                });
                match result {
                    Ok(_) => Ok(true),
                    Err(e) => {
                        ensure!(e.to_string().contains("insufficient available"), "{e}");
                        Ok(false)
                    }
                }
            }));
        }
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    })?;
    w.accounts.concurrent = results;
    Ok(())
}
#[then("only one competing reservation is funded")]
fn one_winner(w: &mut World) -> Result<()> {
    assert_eq!(w.accounts.concurrent.iter().filter(|p| **p).count(), 1);
    let lab = w.lab()?;
    let p = lab.wallet("payment")?;
    assert_eq!(
        Payment::at(&lab.providers, &p)
            .balance(lab.attachment.role("mira")?.id)?
            .available,
        0
    );
    Ok(())
}

fn request_hold(lab: &Lab, actor: &str, operation: Id, terms: &Funding, now: u64) -> Result<Id> {
    lab.call(
        &lab.wallet(actor)?,
        "payment",
        Pattern::Command,
        &(operation, terms.clone()),
        |s, c, (op, terms)| Payment::at(&lab.providers, s).hold(c, op, &terms, now),
    )
}

#[when("the custodian records a dispute hold before the instruction arrives")]
fn hold(w: &mut World) -> Result<()> {
    earn(w)?;
    let lab = w.lab()?;
    let operation = Id::new()?;
    let terms = &w.accounts.funds.as_ref().unwrap().body;
    let dispute = request_hold(lab, "mira", operation, terms, 30)?;
    w.accounts.failure = Some(
        post(lab, &w.accounts.settlement.as_ref().unwrap().instruction)
            .unwrap_err()
            .to_string(),
    );
    w.accounts.hold_operation = Some(operation);
    w.accounts.dispute = Some(dispute);
    Ok(())
}
fn allow_posting(w: &mut World) -> Result<()> {
    assert!(w.accounts.failure.as_ref().unwrap().contains("held"));
    still_reserved(w)?;
    let lab = w.lab()?;
    let a = lab.wallet("arbiter")?;
    let funds = w.accounts.funds.as_ref().unwrap();
    let ruling = Ruling {
        dispute: w.accounts.dispute.unwrap(),
        reservation: funds.reference()?,
        allow_posting: true,
    };
    let deliver = |signed: &Signed<Ruling>| {
        lab.call(&a, "payment", Pattern::Command, signed, |s, c, r| {
            Payment::at(&lab.providers, s).resolve(c, funds.body.order, r)
        })
    };
    assert!(deliver(&Wallet::new()?.sign(ruling.clone())?).is_err());
    deliver(&a.sign(ruling)?)
}
#[then("the held credits stay reserved until the named arbitrator acts")]
fn rule(w: &mut World) -> Result<()> {
    allow_posting(w)?;
    let lab = w.lab()?;
    assert_eq!(
        post(lab, &w.accounts.settlement.as_ref().unwrap().instruction)?
            .body
            .paid,
        90
    );
    Ok(())
}

#[when("the clearer joins the dispute and the arbitrator allows posting")]
fn join_and_resolve(w: &mut World) -> Result<()> {
    let joined = Id::new()?;
    let terms = &w.accounts.funds.as_ref().unwrap().body;
    let dispute = request_hold(w.lab()?, "clearer", joined, terms, 30)?;
    assert_eq!(Some(dispute), w.accounts.dispute);
    w.accounts.joined = Some(joined);
    allow_posting(w)
}

#[then("after restart both requests recover the dispute without blocking payment")]
fn retry_resolved(w: &mut World) -> Result<()> {
    let lab = Lab::open(&w.lab()?.path)?;
    let cashier = lab.wallet("payment")?;
    let ledger = Payment::at(&lab.providers, &cashier);
    let journal = lab.providers.join(cashier.id().to_string()).join("payment");
    let before = super::history::revisions(&journal)?;
    let digest = ledger.rebuild()?;
    let operation = w.accounts.hold_operation.unwrap();
    let joined = w.accounts.joined.unwrap();
    let dispute = w.accounts.dispute.unwrap();
    let terms = &w.accounts.funds.as_ref().unwrap().body;
    let gate = Barrier::new(2);
    let retry = || {
        gate.wait();
        request_hold(&lab, "mira", operation, terms, 30)
    };
    std::thread::scope(|scope| -> Result<()> {
        let other = scope.spawn(retry);
        assert_eq!(retry()?, dispute);
        assert_eq!(other.join().unwrap()?, dispute);
        Ok(())
    })?;
    assert_eq!(request_hold(&lab, "clearer", joined, terms, 30)?, dispute);
    let mut changed = terms.clone();
    changed.limit += 1;
    assert!(request_hold(&lab, "mira", operation, &changed, 30).is_err());
    assert!(request_hold(&lab, "clearer", operation, terms, 30).is_err());
    assert!(request_hold(&lab, "jo", operation, terms, 30).is_err());
    assert!(request_hold(&lab, "mira", Id::new()?, terms, u64::MAX).is_err());
    assert_eq!(ledger.reservation(terms.order)?.dispute, None);
    assert_eq!(ledger.rebuild()?, digest);
    assert_eq!(super::history::revisions(&journal)?, before);

    let instruction = &w.accounts.settlement.as_ref().unwrap().instruction;
    let receipt = post(&lab, instruction)?;
    assert_eq!(
        request_hold(&lab, "mira", operation, terms, u64::MAX)?,
        dispute
    );
    assert_eq!(post(&lab, instruction)?, receipt);
    assert_eq!(ledger.balance(terms.payee.id)?.available, 90);
    assert_eq!(super::history::revisions(&journal)?, before + 1);
    Ok(())
}

#[when("the reader keeps the settled evidence bundle and the providers go offline")]
fn offline(w: &mut World) -> Result<()> {
    earn(w)?;
    let lab = w.lab()?;
    let s = w.accounts.settlement.clone().unwrap();
    let receipt = post(lab, &s.instruction)?;
    let bundle = ReceiptBundle {
        evidence: w.accounts.evidence.clone().unwrap(),
        settlement: s,
        execution: receipt,
    };
    let kept = serde_json::to_vec(&bundle)?;
    std::fs::rename(&lab.providers, w.temp.0.join("offline-services"))?;
    w.accounts.bundle = Some(serde_json::from_slice(&kept)?);
    Ok(())
}
#[then(
    "the retained offer, acceptance, result, acknowledgment, calculation and execution receipt cross-check"
)]
fn checked(w: &mut World) -> Result<()> {
    w.accounts
        .bundle
        .as_ref()
        .unwrap()
        .verify(w.lab()?.attachment.parties()?)
}
#[then("changing the reported amount invalidates the bundle")]
fn changed(w: &mut World) -> Result<()> {
    let mut bundle = w.accounts.bundle.clone().unwrap();
    bundle.execution.body.paid += 1;
    assert!(bundle.verify(w.lab()?.attachment.parties()?).is_err());
    Ok(())
}
#[when(expr = "the recognized clearer changes the {word} on the posting instruction")]
fn exceed(w: &mut World, field: String) -> Result<()> {
    earn(w)?;
    let mut instruction = w
        .accounts
        .settlement
        .as_ref()
        .unwrap()
        .instruction
        .body
        .clone();
    match field.as_str() {
        "unit" => instruction.unit = Unit::StorageCredit,
        "payee" => instruction.payee = Id::new()?,
        "amount" => instruction.amount = 121,
        other => panic!("unknown field {other}"),
    }
    let changed = w.lab()?.wallet("clearer")?.sign(instruction)?;
    w.accounts.failure = Some(post(w.lab()?, &changed).unwrap_err().to_string());
    Ok(())
}
#[then("the custodian rejects the changed funding terms")]
fn over_limit(w: &mut World) {
    assert!(
        w.accounts
            .failure
            .as_ref()
            .unwrap()
            .contains("exceeds funding terms")
    );
}

#[given("the production has reserved nine credits for a fixed fee on cut 7")]
fn fixed_fee(w: &mut World) -> Result<()> {
    orders::prepare(w, true)?;
    let runner = w.lab()?.wallet("runner")?;
    let jo = w.lab()?.wallet("jo")?;
    let job = w.orders.job.as_mut().unwrap();
    let mut terms = job.offer.body.clone();
    terms.price = trust_tests::orders::Price::Fixed(9);
    job.offer = runner.sign(terms)?;
    job.acceptance = jo.sign(trust_tests::orders::Acceptance {
        offer: job.offer.reference()?,
    })?;
    reserve(w)
}
#[when("the runner completes the original order")]
fn finish_original(w: &mut World) -> Result<()> {
    orders::complete(w)
}
#[when("the reader acknowledges the old edition and the fixed fee instruction is delivered twice")]
fn post_fixed(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let job = w.orders.job.as_ref().unwrap();
    let runner = lab.wallet("runner")?;
    let reader = lab.wallet("reader")?;
    let result = lab.call(
        &reader,
        "runner",
        Pattern::Query,
        &job.offer.body.order,
        |_, c, id| trust_tests::orders::Function::at(&lab.providers, &runner).collect(c, id, 75),
    )?;
    let e = Evidence {
        order: job.record.clone().unwrap(),
        reservation: w.accounts.funds.clone().unwrap(),
        pickup: Pickup::after_reading(&reader, &result, &job.bytes)?,
        completion: result,
    };
    let s = assess(lab, &e)?;
    let first = post(lab, &s.instruction)?;
    let second = post(lab, &s.instruction)?;
    w.accounts.first = Some(first);
    w.accounts.second = Some(second);
    Ok(())
}
#[then("one nine credit posting closes the production's reservation")]
fn fixed_post(w: &mut World) -> Result<()> {
    same_receipt(w)?;
    let lab = w.lab()?;
    let p = lab.wallet("payment")?;
    let accounts = Payment::at(&lab.providers, &p);
    let owner = accounts.balance(lab.attachment.role("mira")?.id)?;
    assert_eq!((owner.reserved, owner.postings), (0, 1));
    assert_eq!(
        accounts
            .balance(lab.attachment.role("runner")?.id)?
            .available,
        9
    );
    Ok(())
}
