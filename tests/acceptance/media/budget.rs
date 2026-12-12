use super::*;
use trust_internet::{
    crypto::{Address, Wallet},
    payment::{
        Funding, Payment, Ruling,
        budget::{Limit, Usage},
    },
    swarm::settlement,
};

fn purpose() -> Address {
    Address::of(b"one signed edition")
}

fn authorize(lab: &Lab, viewer: &Wallet, cap: u64) -> Result<()> {
    let limit = Limit {
        payer: viewer.id(),
        purpose: purpose(),
        cap,
    };
    let receipt = lab.call(viewer, "payment", Pattern::Command, &limit, |s, c, l| {
        Payment::at(&lab.providers, s).authorize_limit(c, l)
    })?;
    receipt.verify(lab.attachment.role("payment")?)?;
    assert_eq!(receipt.body, limit);
    Ok(())
}

fn usage(lab: &Lab, viewer: &Wallet) -> Result<Usage> {
    let result = lab.call(viewer, "payment", Pattern::Query, &purpose(), |s, c, p| {
        Payment::at(&lab.providers, s).usage(c, p)
    })?;
    result.verify(lab.attachment.role("payment")?)?;
    assert_eq!(
        result.body.limit,
        Limit {
            payer: viewer.id(),
            purpose: purpose(),
            cap: 1024
        }
    );
    Ok(result.body)
}

fn reserve(lab: &Lab, viewer: &Wallet, household: &str, fee: u64) -> Result<Signed<Funding>> {
    let terms = settlement::funding(
        lab,
        Address::of(household.as_bytes()),
        viewer.credential(),
        lab.attachment.role(household)?,
        fee,
        now()? + 1000,
    )?;
    lab.call(viewer, "payment", Pattern::Command, &terms, |s, c, f| {
        Payment::at(&lab.providers, s).reserve_under_limit(c, purpose(), f, now()?)
    })
}

#[given("Jo has paid 256 credits of a 1024 credit screening limit")]
fn first(w: &mut World) -> Result<()> {
    w.init(true)?;
    let lab = w.lab()?;
    let viewer = lab.wallet("jo")?;
    Payment::at(&lab.providers, &lab.wallet("payment")?).issue(viewer.id(), 10000)?;
    authorize(lab, &viewer, 1024)?;
    let funds = reserve(lab, &viewer, "archive", 256)?;
    let clearer = lab.wallet("clearer")?;
    for _ in 0..2 {
        settlement::post(lab, &clearer, &funds, 256)?;
    }
    let u = usage(lab, &viewer)?;
    assert_eq!((u.posted, u.unused), (256, 768));
    Ok(())
}

#[when("two players each request another 512 credits for different households")]
fn race(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let gate = std::sync::Barrier::new(2);
    let run = |name: &str| -> Result<_> {
        let lab = Lab::open(&lab.path)?;
        let viewer = lab.wallet("jo")?;
        gate.wait();
        reserve(&lab, &viewer, name, 512)
    };
    let pair = std::thread::scope(|scope| {
        let a = scope.spawn(|| run("archive-b"));
        let b = scope.spawn(|| run("reader"));
        [a.join().unwrap(), b.join().unwrap()]
    });
    let mut accepted = 0;
    for result in pair {
        match result {
            Ok(funds) => {
                accepted += 1;
                fs::write(w.temp.0.join("winner"), serde_json::to_vec(&funds)?)?;
            }
            Err(e) => ensure!(e.to_string().contains("spending limit reached"), "{e}"),
        }
    }
    assert_eq!(accepted, 1);
    Ok(())
}

#[then(
    "exactly one reservation survives and a hold and credential change leave only 256 available"
)]
fn rotate(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let viewer = lab.wallet("jo")?;
    let funds: Signed<Funding> = load(&w.temp.0.join("winner"))?;
    let dispute = lab.call(
        &viewer,
        "payment",
        Pattern::Command,
        &funds.body.order,
        |s, c, o| Payment::at(&lab.providers, s).hold(c, o),
    )?;
    let ruling = lab.wallet("arbiter")?.sign(Ruling {
        dispute,
        reservation: funds.reference()?,
        allow_posting: false,
    })?;
    fs::write(w.temp.0.join("ruling"), serde_json::to_vec(&ruling)?)?;
    let ids = lab.wallet("ids")?;
    let replacement = Wallet::for_id(viewer.id())?;
    trust_internet::identity::IdentityData::at(&lab.providers, ids.credential()).associate(
        &ids,
        Some(viewer.credential()),
        replacement.credential(),
    )?;
    fs::write(w.temp.0.join("new-jo"), serde_json::to_vec(&replacement)?)?;
    authorize(lab, &replacement, 1024)?;
    assert!(authorize(lab, &replacement, 2048).is_err());
    assert!(reserve(lab, &replacement, "runner", 512).is_err());
    let u = usage(lab, &replacement)?;
    assert_eq!(
        (u.posted, u.reserved, u.held, u.unused),
        (256, 512, 512, 256)
    );
    Ok(())
}

#[then("returning the held reservation twice restores the same 768 available credits")]
fn resolve(w: &mut World) -> Result<()> {
    let viewer: Wallet = load(&w.temp.0.join("new-jo"))?;
    let funds: Signed<Funding> = load(&w.temp.0.join("winner"))?;
    let ruling: Signed<Ruling> = load(&w.temp.0.join("ruling"))?;
    for _ in 0..2 {
        let lab = Lab::open(&w.lab()?.path)?;
        lab.call(
            &lab.wallet("arbiter")?,
            "payment",
            Pattern::Command,
            &ruling,
            |s, c, r| Payment::at(&lab.providers, s).resolve(c, funds.body.order, r),
        )?;
        let u = usage(&lab, &viewer)?;
        assert_eq!(
            (u.posted, u.reserved, u.held, u.refunded, u.unused),
            (256, 0, 0, 512, 768)
        );
        let balance = Payment::at(&lab.providers, &lab.wallet("payment")?).balance(viewer.id())?;
        assert_eq!((balance.available, balance.reserved), (9744, 0));
    }
    Ok(())
}
