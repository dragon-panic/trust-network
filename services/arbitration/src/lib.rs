//! A disposition is signed by the arbiter specified in a reservation.
use crypto::{Address, Id, Statement};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ruling {
    pub dispute: Id,
    pub reservation: Address,
    pub allow_posting: bool,
}
impl Statement for Ruling {
    const SCHEMA: &'static str = "arbitration/disposition/1";
}

/// Bind the arbiter's disposition to the particular hold and funding receipt.
/// The payment stream checks the named arbiter and enforces finality.
pub fn decide(
    arbiter: &crypto::Wallet,
    dispute: Id,
    reservation: Address,
    allow_posting: bool,
) -> anyhow::Result<crypto::Signed<Ruling>> {
    arbiter.sign(Ruling {
        dispute,
        reservation,
        allow_posting,
    })
}
