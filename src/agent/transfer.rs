//! A transfer can be carried as an opaque file. Compare fingerprints
//! separately on the two agents' trusted consoles.
use super::{Agent, Reply, Request, private::Domain};
use crate::{Address, Id, Result, Signed, authorization::Grant};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Recipient {
    pub format: String,
    pub transaction: Id,
    pub public: [u8; 32],
    pub expires: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub recipient: Recipient,
    pub wrapped: Vec<u8>,
    pub sealed: Vec<u8>,
}

pub fn fingerprint(value: &impl Serialize) -> Result<Address> {
    Ok(Address::of(&serde_json::to_vec(value)?))
}

#[derive(Serialize, Deserialize)]
pub enum Operation {
    Receive {
        seconds: u64,
    },
    Cancel {
        transaction: Id,
    },
    Share {
        recipient: Recipient,
        expected: Address,
        domain: Domain,
        version: u32,
        grant: Box<Signed<Grant>>,
    },
    Accept {
        package: Package,
        expected: Address,
        reader: crate::Credential,
        issuer: crate::Credential,
    },
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Shared {
    pub domain: Domain,
    pub version: u32,
    pub reader: Id,
}

#[derive(Serialize, Deserialize)]
pub enum Outcome {
    Request(Recipient),
    Cancelled,
    Sent(Package),
    Shared(Shared),
}
impl Agent {
    pub fn transfer(&self, op: Operation) -> Result<Outcome> {
        let Reply::Transfer(out) = self.request(Request::Transfer(Box::new(op)))? else {
            anyhow::bail!("expected transfer result")
        };
        Ok(*out)
    }
}
