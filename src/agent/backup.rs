//! One software key per package. Unlock material stays on the trusted terminal.
use super::{Agent, Key, Reply, Request};
use crate::{Address, Credential, Id, Result};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub format: String,
    pub id: Id,
    pub credential: Credential,
    pub salt: [u8; 16],
    pub sealed: Vec<u8>,
}
impl Package {
    pub fn fingerprint(&self) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(&self.credential)?))
    }
}
#[derive(Serialize, Deserialize)]
pub enum Operation {
    Seal {
        key: Key,
        destination: String,
    },
    Open {
        package: Package,
        expected: Address,
        install: bool,
    },
}
#[derive(Serialize, Deserialize)]
pub enum Outcome {
    Sealed(Package),
    Verified(Key),
}
impl Agent {
    pub fn backup(&self, op: Operation) -> Result<Outcome> {
        self.request(Request::Backup(Box::new(op)), |reply| match reply {
            Reply::Backup(out) => Ok(*out),
            _ => anyhow::bail!("expected backup response"),
        })
    }
}
