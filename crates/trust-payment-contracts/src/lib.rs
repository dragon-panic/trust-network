//! A reservation names the parties and limit. The clearer signs an instruction and
//! the custodian signs a posting that accounts for both paid and released funds.
use anyhow::Result;
use crypto::{Address, Credential, Id, Signed, Statement};
use orders::{OrderId, Terms};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
    CooperativeCredit,
    StorageCredit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Funding {
    pub order: OrderId,
    pub offer: Address,
    pub payer: Credential,
    pub payee: Credential,
    pub clearer: Credential,
    pub arbiter: Credential,
    pub custodian: Credential,
    pub unit: Unit,
    pub limit: u64,
    pub through: u64,
}
impl Statement for Funding {
    const SCHEMA: &'static str = "payment/reservation/1";
}
impl Funding {
    pub fn for_offer(offer: &Signed<Terms>) -> Result<Self> {
        let terms = &offer.body;
        Ok(Self {
            order: terms.order,
            offer: offer.reference()?,
            payer: terms.owner,
            payee: offer.issuer,
            clearer: terms.clearer,
            arbiter: terms.arbiter,
            custodian: terms.custodian,
            unit: Unit::CooperativeCredit,
            limit: terms.cap()?,
            through: terms.pickup_until,
        })
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instruction {
    pub order: OrderId,
    pub reservation: Address,
    pub payee: Id,
    pub unit: Unit,
    pub amount: u64,
}
impl Statement for Instruction {
    const SCHEMA: &'static str = "clearing/post-instruction/1";
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Posting {
    pub instruction: Address,
    pub order: OrderId,
    pub payee: Id,
    pub unit: Unit,
    pub paid: u64,
    pub released: u64,
}
impl Statement for Posting {
    const SCHEMA: &'static str = "payment/posting/1";
}
