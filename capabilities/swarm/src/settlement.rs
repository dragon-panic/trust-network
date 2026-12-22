//! A reservation belongs to one payer, payout credential and evidenced obligation.
use super::{Provider, custody::Agreement};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use {
    crate::decisions::Decision,
    crypto::{Address, Credential, Id, Signed, Wallet},
    orders::OrderId,
    payment::{Funding, Instruction, Posting, Unit},
    service_host::Network,
};

pub const CLAIM_WINDOW: u64 = 86400;
pub fn funding(
    lab: &Network,
    obligation: Address,
    payer: Credential,
    payee: Credential,
    limit: u64,
    through: u64,
) -> Result<Funding> {
    Ok(Funding {
        order: OrderId {
            production: payer.id,
            reference: Id::for_obligation(obligation),
        },
        offer: obligation,
        payer,
        payee,
        clearer: lab.attachment.role("clearer")?,
        arbiter: lab.attachment.role("arbiter")?,
        custodian: lab.attachment.role("payment")?,
        unit: Unit::CooperativeCredit,
        limit,
        through,
    })
}
pub fn reserve(
    lab: &Network,
    payer: &impl crypto::Signer,
    terms: &Funding,
) -> Result<Signed<Funding>> {
    let receipt: Signed<Funding> = Decision::Reserve(Box::new(terms.clone())).call(lab, payer)?;
    receipt.verify(terms.custodian)?;
    ensure!(receipt.body == *terms, "custodian returned different terms");
    Ok(receipt)
}
pub fn post(
    lab: &Network,
    clearer: &Wallet,
    funds: &Signed<Funding>,
    amount: u64,
) -> Result<Signed<Posting>> {
    transfer(lab, clearer, funds, amount, None)
}
pub(super) fn transfer(
    lab: &Network,
    clearer: &Wallet,
    funds: &Signed<Funding>,
    amount: u64,
    ruling: Option<Signed<payment::Ruling>>,
) -> Result<Signed<Posting>> {
    funds.verify(lab.attachment.role("payment")?)?;
    ensure!(
        funds.body.clearer == clearer.credential() && amount <= funds.body.limit,
        "instruction outside reservation"
    );
    let instruction = clearer.sign(Instruction {
        order: funds.body.order,
        reservation: funds.reference()?,
        payee: funds.body.payee.id,
        unit: funds.body.unit,
        amount,
    })?;
    let posted: Signed<Posting> =
        Decision::Post(Box::new((instruction.clone(), ruling))).call(lab, clearer)?;
    posted.verify(funds.issuer)?;
    ensure!(
        posted.body.instruction == instruction.reference()?
            && posted.body.paid == amount
            && posted.body.payee == funds.body.payee.id,
        "unexpected posting"
    );
    Ok(posted)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prepayment {
    pub installments: Vec<Signed<Funding>>,
}
impl Prepayment {
    pub fn reference(&self) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(&(
            "swarm/prepayment/1",
            self,
        ))?))
    }
    pub fn verify(
        &self,
        lab: &Network,
        provider: &Signed<Provider>,
        agreement: &Signed<Agreement>,
    ) -> Result<()> {
        let periods = periods(provider, agreement)?;
        ensure!(
            self.installments.len() == periods as usize,
            "wrong number of funded periods"
        );
        for (i, f) in self.installments.iter().enumerate() {
            f.verify(lab.attachment.role("payment")?)?;
            ensure!(
                f.body == installment(lab, provider, agreement, i as u64)?,
                "wrong installment funding"
            );
        }
        Ok(())
    }
}
pub fn periods(provider: &Signed<Provider>, agreement: &Signed<Agreement>) -> Result<u64> {
    provider.verify(provider.issuer)?;
    agreement.verify(agreement.issuer)?;
    let a = &agreement.body;
    let duration = a
        .end
        .checked_sub(a.start)
        .context("invalid retention interval")?;
    let step = provider.body.period_seconds;
    ensure!(
        a.offer == provider.reference()?
            && step > 0
            && duration.is_multiple_of(step)
            && (1..=128).contains(&(duration / step)),
        "invalid offer or installment schedule"
    );
    Ok(duration / step)
}
pub fn interval(provider: &Provider, a: &Agreement, period: u64) -> Result<(u64, u64)> {
    let step = provider.period_seconds;
    let start = step
        .checked_mul(period)
        .and_then(|d| a.start.checked_add(d))
        .context("period overflow")?;
    let end = start.checked_add(step).context("period end overflow")?;
    ensure!(start < end && end <= a.end, "period outside agreement");
    Ok((start, end))
}
pub fn installment(
    lab: &Network,
    provider: &Signed<Provider>,
    agreement: &Signed<Agreement>,
    period: u64,
) -> Result<Funding> {
    let (_, end) = interval(&provider.body, &agreement.body, period)?;
    let obligation = Address::of(&serde_json::to_vec(&(
        "swarm/retention-installment/1",
        agreement.reference()?,
        period,
        lab.attachment.role("observer")?,
    ))?);
    funding(
        lab,
        obligation,
        agreement.issuer,
        provider.body.payout,
        provider.body.installment,
        end.checked_add(CLAIM_WINDOW)
            .context("settlement window overflow")?,
    )
}
pub fn prepay(
    lab: &Network,
    payer: &impl crypto::Signer,
    provider: &Signed<Provider>,
    agreement: &Signed<Agreement>,
) -> Result<Prepayment> {
    agreement.verify(payer.credential())?;
    let periods = periods(provider, agreement)?;
    let terms = (0..periods)
        .map(|i| installment(lab, provider, agreement, i))
        .collect::<Result<Vec<_>>>()?;
    let installments = Decision::Prepay(terms).call(lab, payer)?;
    let payment = Prepayment { installments };
    payment.verify(lab, provider, agreement)?;
    Ok(payment)
}
