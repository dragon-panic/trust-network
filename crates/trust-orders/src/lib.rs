//! Signed terms, delegation and evidence for a function order. The runner records acceptance.
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct OrderId {
    pub production: Id,
    pub reference: Id,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Price {
    Fixed(u64),
    PerKiB(u64),
}
impl Price {
    pub fn amount(self, units: u64) -> Result<u64> {
        match self {
            Self::Fixed(n) => Ok(n),
            Self::PerKiB(rate) => rate.checked_mul(units).context("fee overflow"),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Terms {
    pub order: OrderId,
    pub collection: Id,
    pub input: Address,
    pub function: String,
    pub owner: Credential,
    pub collector: Credential,
    pub clearer: Credential,
    pub custodian: Credential,
    pub arbiter: Credential,
    pub price: Price,
    pub max_kib: u64,
    pub retry_until: u64,
    pub pickup_until: u64,
}
impl Statement for Terms {
    const SCHEMA: &'static str = "function/offer/1";
}
impl Terms {
    pub fn cap(&self) -> Result<u64> {
        self.price.amount(self.max_kib)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.owner.id == self.order.production && self.function == "file-inspection/1",
            "unsupported order or function"
        );
        ensure!(
            self.retry_until <= self.pickup_until && self.max_kib > 0,
            "invalid offer limits"
        );
        self.cap()?;
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub runner: Id,
    pub delegate: Credential,
    pub collection: Id,
    pub input: Option<Address>,
    pub max_fee: u64,
    pub total_budget: u64,
    pub through: u64,
}
impl Statement for Grant {
    const SCHEMA: &'static str = "function/purchase-grant/1";
}
impl Grant {
    pub fn covers(&self, runner: Id, delegate: Credential, terms: &Terms, at: u64) -> Result<()> {
        ensure!(
            self.runner == runner
                && self.delegate == delegate
                && self.collection == terms.collection
                && self.input.is_none_or(|input| input == terms.input)
                && self.max_fee >= terms.cap()?
                && at <= self.through,
            "purchase outside delegated scope"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Acceptance {
    pub offer: Address,
}
impl Statement for Acceptance {
    const SCHEMA: &'static str = "function/acceptance/1";
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Accepted {
    pub order: OrderId,
    pub offer: Address,
    pub acceptance: Address,
    pub grant: Address,
    pub entry: u64,
    pub recorded_at: u64,
}
impl Statement for Accepted {
    const SCHEMA: &'static str = "function/order-record/1";
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revocation {
    pub grant: Address,
    pub entry: u64,
}
impl Statement for Revocation {
    const SCHEMA: &'static str = "function/revocation/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderRecord {
    pub offer: Signed<Terms>,
    pub grant: Signed<Grant>,
    pub acceptance: Signed<Acceptance>,
    pub recorded: Signed<Accepted>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoricalAuthority {
    Established,
    Undetermined,
}

/// Verify the delegate’s scope at the time recorded by the runner.
/// Without a signed acceptance record, valid signatures alone leave authority undetermined.
pub fn historical_authority(
    offer: &Signed<Terms>,
    grant: &Signed<Grant>,
    acceptance: &Signed<Acceptance>,
    record: Option<&Signed<Accepted>>,
    runner: Credential,
    owner: Credential,
) -> Result<HistoricalAuthority> {
    offer.verify(runner)?;
    offer.body.validate()?;
    ensure!(offer.body.owner == owner, "wrong production authority");
    grant.verify(owner)?;
    acceptance.verify(grant.body.delegate)?;
    ensure!(
        acceptance.body.offer == offer.reference()?,
        "acceptance identifies different terms"
    );
    let Some(record) = record else {
        return Ok(HistoricalAuthority::Undetermined);
    };
    record.verify(runner)?;
    let r = &record.body;
    ensure!(
        r.entry > 0
            && r.order == offer.body.order
            && r.offer == offer.reference()?
            && r.acceptance == acceptance.reference()?
            && r.grant == grant.reference()?,
        "order evidence mismatch"
    );
    ensure!(
        r.recorded_at <= offer.body.retry_until,
        "order accepted outside term"
    );
    grant
        .body
        .covers(runner.id, acceptance.issuer, &offer.body, r.recorded_at)?;
    Ok(HistoricalAuthority::Established)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inspection {
    pub bytes: u64,
    pub digest: Address,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Completion {
    pub order: OrderId,
    pub terms: Address,
    pub input: Address,
    pub output: Inspection,
    pub eligible_kib: u64,
}
impl Statement for Completion {
    const SCHEMA: &'static str = "function/completion/1";
}
