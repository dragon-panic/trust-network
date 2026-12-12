//! Public ciphertext retention receipts and delivery allowances.
use crypto::{Address, Id, Statement};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    pub owner: Id,
    pub root: Address,
    pub blocks: BTreeSet<Address>,
    pub bytes: u64,
    pub through: u64,
}
impl Statement for Inventory {
    const SCHEMA: &'static str = "cas/retention/1";
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Purpose {
    Retrieval,
    Audit,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryGrant {
    #[serde(default)]
    pub reference: Option<Id>,
    pub root: Address,
    pub reader: Id,
    pub purpose: Purpose,
    pub through: u64,
    pub byte_limit: u64,
}
