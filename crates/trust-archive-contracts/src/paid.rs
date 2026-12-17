//! Custody approval types shared by household and Archive delivery.
use super::market::{Block, DeliveryQuote, Dispatch, Supply, Terms};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement, Wallet};
use funding::{Funding, Instruction, Posting, Unit};
use orders::OrderId;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provider {
    pub endpoint: PathBuf,
    pub payout: Credential,
    pub capacity: u64,
    pub period_seconds: u64,
    /// Whole lab credits per accepted inventory and period.
    pub installment: u64,
    /// Whole lab credits per started KiB on a verified delivery.
    pub credits_per_kib: u64,
}
impl Statement for Provider {
    const SCHEMA: &'static str = "swarm/provider-offer/1";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stored {
    pub address: Address,
    pub bytes: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quote(pub Signed<DeliveryQuote>);
impl Quote {
    pub fn issue(
        host: &Wallet,
        profile: &Signed<Provider>,
        item: Stored,
        expires: u64,
    ) -> Result<Self> {
        let price = (u64::from(item.bytes).div_ceil(1024))
            .checked_mul(profile.body.credits_per_kib)
            .context("delivery fee overflow")?;
        Ok(Self(host.sign(DeliveryQuote {
            supply: Supply::Stock,
            block: Block {
                hash: item.address,
                bytes: item.bytes,
            },
            terms: Terms {
                offer: profile.reference()?,
                payout: profile.body.payout,
                price,
                expires,
            },
        })?))
    }
    pub fn item(&self) -> Stored {
        Stored {
            address: self.0.body.block.hash,
            bytes: self.0.body.block.bytes,
        }
    }
    pub fn expires(&self) -> u64 {
        self.0.body.terms.expires
    }
    pub fn price(&self, profile: &Signed<Provider>) -> Result<u64> {
        self.0.verify(profile.issuer)?;
        let t = &self.0.body.terms;
        let bytes = self.0.body.block.bytes;
        ensure!(
            self.0.body.supply == Supply::Stock
                && t.offer == profile.reference()?
                && t.payout == profile.body.payout
                && matches!(bytes, 4096 | 262144)
                && u64::from(bytes)
                    .div_ceil(1024)
                    .checked_mul(profile.body.credits_per_kib)
                    == Some(t.price),
            "invalid provider quote"
        );
        Ok(t.price)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub session: Id,
    pub ceiling: u64,
    pub quote: Quote,
}
impl Statement for Order {
    const SCHEMA: &'static str = "swarm/block-order/2";
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ack {
    pub dispatch: Address,
    pub item: Stored,
}
impl Statement for Ack {
    const SCHEMA: &'static str = "swarm/block-verified/1";
}

/// Both endpoints are pinned independently of the supplier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accounts {
    pub custodian: Credential,
    pub clearer: Credential,
}

impl Accounts {
    pub fn terms(self, request: &Signed<Order>) -> Result<Funding> {
        request.verify(request.issuer)?;
        let q = &request.body.quote.0;
        q.verify(q.issuer)?;
        let t = &q.body.terms;
        ensure!(
            self.clearer.id != self.custodian.id
                && q.issuer.id != request.issuer.id
                && t.payout == q.issuer
                && q.body.block.paid_size()
                && (1..=request.body.ceiling).contains(&t.price),
            "invalid paid delivery terms"
        );
        let offer = request.reference()?;
        Ok(Funding {
            order: OrderId {
                production: request.issuer.id,
                reference: Id::for_obligation(offer),
            },
            offer,
            payer: request.issuer,
            payee: t.payout,
            clearer: self.clearer,
            arbiter: self.clearer,
            custodian: self.custodian,
            unit: Unit::CooperativeCredit,
            limit: t.price,
            through: t
                .expires
                .checked_add(300)
                .context("claim window overflow")?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Funded {
    pub request: Signed<Order>,
    pub funds: Signed<Funding>,
}
impl Funded {
    pub fn check(&self, pins: Accounts, buyer: Credential, seller: Credential) -> Result<Id> {
        self.funds.verify(pins.custodian)?;
        ensure!(
            self.request.issuer == buyer
                && self.request.body.quote.0.issuer == seller
                && self.funds.body == pins.terms(&self.request)?,
            "wrong delivery reservation"
        );
        Ok(Id::for_obligation(self.funds.reference()?))
    }
    pub fn verify_dispatch(&self, pins: Accounts, d: &Signed<Dispatch>) -> Result<()> {
        let q = &self.request.body.quote.0;
        let order = self.check(pins, self.request.issuer, q.issuer)?;
        d.verify(q.issuer)?;
        ensure!(
            d.body.order == order
                && d.body.buyer == self.request.issuer.id
                && d.body.block == q.body.block
                && d.body.quote == q.reference()?
                && d.body.served < q.body.terms.expires,
            "unmatched paid dispatch"
        );
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    pub funded: Funded,
    pub dispatch: Signed<Dispatch>,
    pub ack: Signed<Ack>,
}
impl Claim {
    pub fn instruction(&self, pins: Accounts) -> Result<Instruction> {
        self.funded.verify_dispatch(pins, &self.dispatch)?;
        self.ack.verify(self.funded.request.issuer)?;
        ensure!(
            self.ack.body.dispatch == self.dispatch.reference()?
                && self.ack.body.item == self.funded.request.body.quote.item(),
            "unmatched delivery receipt"
        );
        let funds = &self.funded.funds;
        Ok(Instruction {
            order: funds.body.order,
            reservation: funds.reference()?,
            payee: funds.body.payee.id,
            unit: funds.body.unit,
            amount: funds.body.limit,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settlement {
    pub instruction: Signed<Instruction>,
    pub posting: Signed<Posting>,
}
impl Settlement {
    pub fn check(&self, pins: Accounts, claim: &Claim) -> Result<()> {
        self.check_instruction(pins, claim.instruction(pins)?)
    }
    pub(crate) fn check_instruction(&self, pins: Accounts, i: Instruction) -> Result<()> {
        self.instruction.verify(pins.clearer)?;
        self.posting.verify(pins.custodian)?;
        let p = &self.posting.body;
        ensure!(
            i == self.instruction.body
                && p.instruction == self.instruction.reference()?
                && p.order == i.order
                && p.payee == i.payee
                && p.unit == i.unit
                && p.paid == i.amount
                && p.released == 0,
            "unmatched posting"
        );
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
pub enum AccountRequest {
    Limit(funding::Limit),
    Allocate(Address, Box<Funding>),
    Statement(Address),
    Post(Box<Signed<Instruction>>),
    Release(OrderId),
}
