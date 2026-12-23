//! A funded period permits one ciphertext sample. Only the named observer can attest
//! to its contents, and only the clearer can instruct the custodian to pay.
use super::{
    Provider, Stored,
    custody::{Agreement, UploadReceipt, inventory},
    service::{Request, with_provider},
    settlement::{self, Prepayment},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use {
    circuit::Pattern,
    crypto::{Address, Id, Signed, Statement, Wallet, random},
    payment::{Funding, Payment, Posting, Ruling},
    service_host::Network,
    store::{Aggregate, Stream},
    types::now,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Challenge {
    pub agreement: Address,
    pub period: u64,
    pub issued: u64,
    pub nonce: [u8; 32],
}
impl Statement for Challenge {
    const SCHEMA: &'static str = "swarm/retention-challenge/1";
}
pub type SignedChallenge = Signed<Challenge>;
impl Challenge {
    pub(super) fn item(&self, a: &Agreement) -> Result<Stored> {
        ensure!(!a.inventory.is_empty(), "empty audit inventory");
        let hash = Address::of(&serde_json::to_vec(self)?);
        let slot = u64::from_be_bytes(hash.as_bytes()[..8].try_into()?);
        Ok(a.inventory[(slot % a.inventory.len() as u64) as usize])
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observation {
    pub challenge: Address,
    pub address: Address,
    pub served: u64,
    pub present: bool,
}
impl Statement for Observation {
    const SCHEMA: &'static str = "swarm/retention-sample/1";
}
#[derive(Serialize, Deserialize)]
pub struct Sample {
    pub attestation: Signed<Observation>,
    pub bytes: Option<Vec<u8>>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    Passed,
    Failed,
    Inconclusive,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub receipt: Address,
    pub challenge: SignedChallenge,
    pub observation: Option<Signed<Observation>>,
    pub verdict: Verdict,
}
impl Statement for Finding {
    const SCHEMA: &'static str = "swarm/retention-finding/1";
}
#[derive(Serialize, Deserialize)]
enum AuditEvent {
    Challenged(SignedChallenge),
    Assessed(Box<Signed<Finding>>),
}
#[derive(Default)]
struct Audit {
    challenge: Option<SignedChallenge>,
    finding: Option<Signed<Finding>>,
}
impl Aggregate for Audit {
    type Event = AuditEvent;
    fn apply(&mut self, e: &AuditEvent) {
        match e {
            AuditEvent::Challenged(c) => self.challenge = Some(c.clone()),
            AuditEvent::Assessed(f) => self.finding = Some((**f).clone()),
        }
    }
}
pub struct Term {
    pub offer: Signed<Provider>,
    pub agreement: Signed<Agreement>,
    pub receipt: Signed<UploadReceipt>,
}
impl Term {
    pub fn validate(&self) -> Result<()> {
        self.offer.verify(self.offer.issuer)?;
        self.agreement.verify(self.agreement.issuer)?;
        self.receipt.verify(self.offer.issuer)?;
        let (digest, bytes) = inventory(&self.agreement.body.inventory)?;
        let r = &self.receipt.body;
        ensure!(
            self.agreement.body.offer == self.offer.reference()?
                && r.agreement == self.agreement.reference()?
                && r.prepayment.is_some()
                && r.inventory == digest
                && r.stored_bytes == bytes
                && r.block_count == self.agreement.body.inventory.len() as u64,
            "mismatched funded inventory"
        );
        Ok(())
    }
    fn observation(&self, c: &SignedChallenge, o: &Signed<Observation>, end: u64) -> Result<()> {
        o.verify(self.offer.issuer)?;
        ensure!(
            o.body.challenge == c.reference()?
                && o.body.address == c.body.item(&self.agreement.body)?.address
                && c.body.issued <= o.body.served
                && o.body.served < end,
            "wrong sample or audit window"
        );
        Ok(())
    }
    fn validate_finding(&self, lab: &Network, f: &Signed<Finding>) -> Result<()> {
        self.validate()?;
        let observer = lab.attachment.role("observer")?;
        f.verify(observer)?;
        let c = &f.body.challenge;
        c.verify(observer)?;
        let (start, end) =
            settlement::interval(&self.offer.body, &self.agreement.body, c.body.period)?;
        ensure!(
            f.body.receipt == self.receipt.reference()?
                && c.body.agreement == self.agreement.reference()?
                && start <= c.body.issued,
            "finding outside custody agreement"
        );
        match (&f.body.observation, &f.body.verdict) {
            (Some(o), v) => {
                self.observation(c, o, end)?;
                ensure!(
                    matches!(
                        (o.body.present, v),
                        (true, Verdict::Passed) | (false, Verdict::Failed)
                    ),
                    "inconsistent finding"
                );
            }
            (None, Verdict::Inconclusive) => {}
            _ => anyhow::bail!("missing sample attestation"),
        }
        Ok(())
    }
    pub fn audit(&self, lab: &Network, period: u64) -> Result<Signed<Finding>> {
        self.validate()?;
        let observer = lab.wallet("observer")?;
        let reference = self.agreement.reference()?;
        let (start, end) = settlement::interval(&self.offer.body, &self.agreement.body, period)?;
        let stream: Stream<Audit> = Stream::new(
            lab.providers
                .join(observer.id().to_string())
                .join("retention-audits")
                .join(reference.to_string())
                .join(period.to_string()),
        );
        let c = stream.decide(|s, _| {
            if let Some(c) = &s.challenge {
                return Ok((None, c.clone()));
            }
            let issued = now()?;
            ensure!(start <= issued, "period has not started");
            let c = observer.sign(Challenge {
                agreement: reference,
                period,
                issued,
                nonce: random()?,
            })?;
            Ok((Some(AuditEvent::Challenged(c.clone())), c))
        })?;
        stream.decide(|s, _| {
            if let Some(f) = &s.finding {
                return Ok((None, f.clone()));
            }
            let sample = if now()? < end {
                with_provider(lab, &observer, &self.offer, |ch| {
                    ch.call::<_, Sample>(Pattern::Command, &Request::Audit(c.clone()))
                })
                .ok()
            } else {
                None
            };
            let (observation, verdict) = if let Some(s) = sample {
                let item = c.body.item(&self.agreement.body)?;
                match (
                    self.observation(&c, &s.attestation, end).is_ok(),
                    s.attestation.body.present,
                    s.bytes,
                ) {
                    (true, true, Some(bytes))
                        if bytes.len() == item.bytes as usize
                            && Address::of(&bytes) == item.address =>
                    {
                        (Some(s.attestation), Verdict::Passed)
                    }
                    (true, false, None) => (Some(s.attestation), Verdict::Failed),
                    _ => (None, Verdict::Inconclusive),
                }
            } else {
                (None, Verdict::Inconclusive)
            };
            let f = observer.sign(Finding {
                receipt: self.receipt.reference()?,
                challenge: c,
                observation,
                verdict,
            })?;
            Ok((Some(AuditEvent::Assessed(Box::new(f.clone()))), f))
        })
    }
    fn funded(&self, lab: &Network, clearer: &Wallet, period: u64) -> Result<Signed<Funding>> {
        let count = settlement::periods(&self.offer, &self.agreement)?;
        let expected = (0..count)
            .map(|i| settlement::installment(lab, &self.offer, &self.agreement, i))
            .collect::<Result<Vec<_>>>()?;
        let funds: Prepayment = crate::decisions::Decision::Funding(expected).call(lab, clearer)?;
        funds.verify(lab, &self.offer, &self.agreement)?;
        ensure!(
            Some(funds.reference()?) == self.receipt.body.prepayment,
            "receipt refers to different funding"
        );
        Ok(funds
            .installments
            .get(usize::try_from(period)?)
            .context("unknown installment")?
            .clone())
    }
    pub fn settle(&self, lab: &Network, f: &Signed<Finding>) -> Result<Disposition> {
        self.validate_finding(lab, f)?;
        let period = f.body.challenge.body.period;
        let (_, end) = settlement::interval(&self.offer.body, &self.agreement.body, period)?;
        ensure!(now()? >= end, "period still open");
        let clearer = lab.wallet("clearer")?;
        let funds = self.funded(lab, &clearer, period)?;
        let stream: Stream<Decision> = Stream::new(
            lab.providers
                .join(clearer.id().to_string())
                .join("retention-decisions")
                .join(funds.body.offer.to_string()),
        );
        let evidence = f.reference()?;
        stream.decide(|s, _| {
            if let Some(prior) = s.evidence {
                ensure!(prior == evidence, "conflicting installment evidence");
                return Ok((None, ()));
            }
            Ok((Some(DecisionEvent::Filed(evidence)), ()))
        })?;
        if f.body.verdict == Verdict::Passed {
            return Ok(Disposition::Posted(settlement::post(
                lab,
                &clearer,
                &funds,
                funds.body.limit,
            )?));
        }
        stream.decide(|s, _| {
            if let Some(h) = &s.hold {
                return Ok((None, Disposition::Held(h.clone())));
            }
            // One hold per filed finding, even if payment committed before we crashed.
            let dispute = crate::decisions::Decision::Hold(
                Id::for_obligation(evidence),
                Box::new(funds.body.clone()),
            )
            .call(lab, &clearer)?;
            let h = clearer.sign(Hold {
                reservation: funds.reference()?,
                order: funds.body.order,
                dispute,
                evidence,
            })?;
            Ok((Some(DecisionEvent::Held(h.clone())), Disposition::Held(h)))
        })
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hold {
    pub reservation: Address,
    pub order: orders::OrderId,
    pub dispute: Id,
    pub evidence: Address,
}
impl Statement for Hold {
    const SCHEMA: &'static str = "swarm/retention-hold/1";
}
#[derive(Serialize, Deserialize)]
enum DecisionEvent {
    Filed(Address),
    Held(Signed<Hold>),
}
#[derive(Default)]
struct Decision {
    evidence: Option<Address>,
    hold: Option<Signed<Hold>>,
}
impl Aggregate for Decision {
    type Event = DecisionEvent;
    fn apply(&mut self, e: &DecisionEvent) {
        match e {
            DecisionEvent::Filed(r) => self.evidence = Some(*r),
            DecisionEvent::Held(h) => self.hold = Some(h.clone()),
        }
    }
}
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Disposition {
    Posted(Signed<Posting>),
    Held(Signed<Hold>),
    Refunded(Signed<Ruling>),
}
pub fn resolve(lab: &Network, hold: &Signed<Hold>, allow: bool) -> Result<Disposition> {
    let clearer = lab.wallet("clearer")?;
    hold.verify(clearer.credential())?;
    let arbiter = lab.wallet("arbiter")?;
    let ruling = arbitration::decide(&arbiter, hold.body.dispute, hold.body.reservation, allow)?;
    let funds = lab.call(
        &arbiter,
        "payment",
        Pattern::Command,
        &ruling,
        |service, c, r| {
            let payment = Payment::at(&lab.providers, service);
            let funds = payment.reservation(hold.body.order)?.funding;
            ensure!(
                funds.reference()? == hold.body.reservation,
                "wrong held obligation"
            );
            c.for_service(service.credential(), Pattern::Command)?;
            if !r.body.allow_posting {
                payment.resolve(c, hold.body.order, r)?;
            }
            Ok(funds)
        },
    )?;
    if allow {
        Ok(Disposition::Posted(settlement::transfer(
            lab,
            &clearer,
            &funds,
            funds.body.limit,
            Some(ruling),
        )?))
    } else {
        Ok(Disposition::Refunded(ruling))
    }
}
