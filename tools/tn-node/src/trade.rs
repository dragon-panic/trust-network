//! Closed cooperative-credit services with independent homes and signing keys.
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id};
use market::paid::{AccountRequest, Accounts, Claim, Settlement};
use payment::Payment;
use protocol::Pattern;
use runtime::{Network, endpoint};
use serde::{Deserialize, Serialize};
use std::path::Path;
use transport::pipe::Pipe;

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trade {
    pub pins: Accounts,
    pub sale_price: u64,
    pub max_price: u64,
    pub budget: u64,
    pub expires: u64,
}

impl Trade {
    pub fn load(home: &Path, path: &Path) -> Result<Self> {
        let policy: Self = store::load(path)?;
        ensure!(
            policy.pins.custodian.id != policy.pins.clearer.id && policy.max_price <= policy.budget,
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
        matches!(q.block.bytes, 4096 | 262144)
            && q.terms.price <= self.max_price
            && now < self.expires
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
        Ok(move |lab: &Network, pipe: Pipe| {
            endpoint::serve(
                lab,
                pipe.try_clone()?,
                pipe,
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

pub fn clearing(home: &Path, attachment: &Path, custodian: Id) -> Result<()> {
    super::standalone::run(home, attachment, "clearer", "clearing/1", "claims", |lab| {
        let custodian = lab.authority()?.locate(custodian, "payment/1")?.credential;
        store::install_or_compare(&home.join("custodian"), &serde_json::to_vec(&custodian)?)?;
        Ok(move |lab: &Network, pipe: Pipe| {
            endpoint::serve(
                lab,
                pipe.try_clone()?,
                pipe,
                &[("clearer", "clearing/1")],
                |_, host, caller, claim: Claim| {
                    let pins = Accounts {
                        clearer: host.credential(),
                        custodian,
                    };
                    ensure!(
                        caller.for_service(host.credential(), Pattern::Command)?
                            == claim.dispatch.issuer,
                        "seller must file its own dispatch"
                    );
                    let instruction = host.sign(claim.instruction(pins)?)?;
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
                    result.check(pins, &claim)?;
                    Ok(result)
                },
            )
        })
    })
}
