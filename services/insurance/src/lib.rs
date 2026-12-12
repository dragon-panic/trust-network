//! Check a loss against the policy’s reservation and assessor, then sign a capped indemnity.
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement, Wallet};
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Policy {
    pub reservation: Address,
    pub assessor: Credential,
    pub beneficiary: Id,
    pub cap: u64,
}
impl Statement for Policy {
    const SCHEMA: &'static str = "insurance/coverage/1";
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Loss {
    pub reservation: Address,
    pub credits: u64,
}
impl Statement for Loss {
    const SCHEMA: &'static str = "insurance/assessed-loss/1";
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Indemnity {
    pub policy: Address,
    pub assessment: Address,
    pub beneficiary: Id,
    pub credits: u64,
}
impl Statement for Indemnity {
    const SCHEMA: &'static str = "insurance/indemnity/1";
}

pub fn assess_loss(
    insurer: &Wallet,
    policy: &Signed<Policy>,
    loss: &Signed<Loss>,
) -> Result<Signed<Indemnity>> {
    policy.verify(insurer.credential())?;
    loss.verify(policy.body.assessor)?;
    ensure!(
        loss.body.reservation == policy.body.reservation,
        "loss outside coverage"
    );
    insurer.sign(Indemnity {
        policy: policy.reference()?,
        assessment: loss.reference()?,
        beneficiary: policy.body.beneficiary,
        credits: loss.body.credits.min(policy.body.cap),
    })
}
