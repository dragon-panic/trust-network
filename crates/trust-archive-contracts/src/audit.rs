//! An audit is the auditor's signed observation about a chosen sample.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use {
    crate::Inventory,
    crypto::{Address, Credential, Signed, Signer, Statement, random},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Observation {
    Matched,
    DifferentDigest,
    NoReply,
    Late,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sample {
    pub expected: Address,
    pub received: Option<Address>,
    pub bytes: u64,
    pub observed_at: u64,
    pub outcome: Observation,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Audit {
    pub inventory: Address,
    pub deadline: u64,
    pub samples: Vec<Sample>,
}
impl Statement for Audit {
    const SCHEMA: &'static str = "cas/audit-sample/1";
}

pub fn sample_inventory(
    auditor: &impl Signer,
    host: Credential,
    receipt: &Signed<Inventory>,
    count: usize,
    deadline: u64,
    mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    mut clock: impl FnMut() -> u64,
) -> Result<Signed<Audit>> {
    receipt.verify(host)?;
    ensure!(
        count > 0 && count <= receipt.body.inventory.blocks.len(),
        "invalid audit sample size"
    );
    let mut choices = Vec::new();
    for address in &receipt.body.inventory.blocks {
        choices.push((random::<16>()?, address.hash));
    }
    choices.sort_unstable();
    let mut samples = Vec::with_capacity(count);
    for (_, expected) in choices.into_iter().take(count) {
        let reply = fetch(expected);
        let observed_at = clock();
        let received = reply.as_ref().ok().map(|bytes| Address::of(bytes));
        let bytes = reply.as_ref().map_or(0, |bytes| bytes.len() as u64);
        let outcome = match received {
            None => Observation::NoReply,
            Some(_) if observed_at > deadline => Observation::Late,
            Some(digest) if digest != expected => Observation::DifferentDigest,
            Some(_) => Observation::Matched,
        };
        samples.push(Sample {
            expected,
            received,
            bytes,
            observed_at,
            outcome,
        });
    }
    auditor.sign(Audit {
        inventory: receipt.reference()?,
        deadline,
        samples,
    })
}
