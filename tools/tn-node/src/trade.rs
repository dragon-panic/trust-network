//! Closed cooperative-credit services with independent homes and signing keys.
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id};
use market::paid::{AccountRequest, Accounts, Claim, Settlement};
use payment::Payment;
use protocol::Pattern;
use runtime::{Network, endpoint};
use serde::{Deserialize, Serialize};
use std::path::Path;
use transport::endpoint::Stream;

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trade {
    pub pins: Accounts,
    pub sale_price: u64,
    #[serde(default)]
    pub seed_price: u64,
    #[serde(default)]
    pub max_term: u64,
    pub max_price: u64,
    pub budget: u64,
    pub expires: u64,
}

impl Trade {
    pub fn load(home: &Path, path: &Path) -> Result<Self> {
        let policy: Self = store::load(path)?;
        ensure!(
            policy.pins.custodian.id != policy.pins.clearer.id
                && policy.max_price <= policy.budget
                && (policy.seed_price == 0 || policy.max_term > 300),
            "invalid trading policy"
        );
        // Pin the ledger and lifetime cap. Earnings do not reset either.
        store::install_or_compare(
            &home.join("trading-account"),
            &serde_json::to_vec(&(policy.pins, policy.budget))?,
        )?;
        Ok(policy)
    }
    pub fn accepts(&self, q: &market::DeliveryQuote, now: u64) -> bool {
        q.block.paid_size() && q.terms.price <= self.max_price && now < self.expires
    }
    pub fn purpose() -> Address {
        Address::of(b"archive/acquisition/1")
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Opening {
    clearer: Credential,
    credits: Vec<(Id, u64)>,
}

pub fn ledger(home: &Path, attachment: &Path, opening: &Path) -> Result<()> {
    super::standalone::run(home, attachment, "payment", "payment/1", "credits", |lab| {
        let initial: Opening = store::load(opening)?;
        let host = lab.wallet("payment")?;
        ensure!(
            initial.clearer.id != host.id()
                && initial.credits.iter().enumerate().all(|(i, (id, n))| *n > 0
                    && initial.credits[..i].iter().all(|(other, _)| other != id)),
            "invalid opening accounts"
        );
        store::install_or_compare(&home.join("opening"), &serde_json::to_vec(&initial)?)?;
        let payment = Payment::at(&lab.providers, &host);
        payment.admit(initial.clearer)?;
        for (id, credits) in initial.credits {
            match payment.participant(id)?.body.issued {
                0 => payment.issue(id, credits)?,
                n => ensure!(n == credits, "inconsistent opening credits"),
            }
        }
        Ok(move |lab: &Network, stream: Stream| {
            let (input, output) = stream.split();
            endpoint::serve(
                lab,
                input,
                output,
                &[("payment", "payment/1")],
                |_, host, caller, req| {
                    let ledger = Payment::at(&lab.providers, host);
                    let now = types::now()?;
                    Ok(match req {
                        AccountRequest::Limit(l) => {
                            serde_json::to_value(ledger.authorize_limit(caller, l)?)?
                        }
                        AccountRequest::Allocate(p, t) => {
                            serde_json::to_value(ledger.reserve_under_limit(caller, p, *t, now)?)?
                        }
                        AccountRequest::Statement(p) => {
                            serde_json::to_value(ledger.statement(caller, p)?)?
                        }
                        AccountRequest::Post(i) => {
                            ensure!(
                                caller.for_service(host.credential(), Pattern::Command)?
                                    == initial.clearer,
                                "wrong clearer"
                            );
                            serde_json::to_value(ledger.post(caller, *i, now)?)?
                        }
                        AccountRequest::Release(id) => {
                            ledger.refund_expired(caller, id, now)?;
                            serde_json::Value::Null
                        }
                    })
                },
            )
        })
    })
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Evidence {
    Block(Claim),
    Graph(market::graph::Claim),
}

pub fn clearing(home: &Path, attachment: &Path, custodian: Id) -> Result<()> {
    super::standalone::run(home, attachment, "clearer", "clearing/1", "claims", |lab| {
        let custodian = lab.authority()?.locate(custodian, "payment/1")?.credential;
        store::install_or_compare(&home.join("custodian"), &serde_json::to_vec(&custodian)?)?;
        Ok(move |lab: &Network, stream: Stream| {
            let (input, output) = stream.split();
            endpoint::serve(
                lab,
                input,
                output,
                &[("clearer", "clearing/1")],
                |_, host, caller, claim: Evidence| {
                    let pins = Accounts {
                        clearer: host.credential(),
                        custodian,
                    };
                    let (seller, instruction) = match &claim {
                        Evidence::Block(c) => (c.dispatch.issuer, c.instruction(pins)?),
                        Evidence::Graph(c) => (c.receipt.issuer, c.instruction(pins)?),
                    };
                    ensure!(
                        caller.for_service(host.credential(), Pattern::Command)? == seller,
                        "seller must file its own evidence"
                    );
                    let instruction = host.sign(instruction)?;
                    let posting = lab
                        .authority()?
                        .channel(host, custodian, "payment/1")?
                        .call(
                            Pattern::Command,
                            &AccountRequest::Post(Box::new(instruction.clone())),
                        )?;
                    let result = Settlement {
                        instruction,
                        posting,
                    };
                    match &claim {
                        Evidence::Block(c) => result.check(pins, c)?,
                        Evidence::Graph(c) => c.check(pins, &result)?,
                    }
                    Ok(result)
                },
            )
        })
    })
}
