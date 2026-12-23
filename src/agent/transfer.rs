//! A transfer can be carried as an opaque file. Compare fingerprints
//! separately on the two agents' trusted consoles.
use super::{Agent, Reply, Request, private::Domain};
use crate::{Address, Credential, Id, Result, Signed, authorization::Grant};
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
    Select {
        recipient: Recipient,
        expected: Address,
        choices: Vec<Persona>,
    },
    Install {
        package: Package,
        expected: Address,
        pins: Vec<Credential>,
        existing: Vec<(String, Id)>,
    },
    Receive {
        seconds: u64,
    },
    Cancel {
        transaction: Id,
    },
    Share {
        passwords: bool,
        recipient: Recipient,
        expected: Address,
        domain: Domain,
        version: u32,
        grant: Box<Signed<Grant>>,
    },
    Accept {
        passwords: bool,
        package: Package,
        expected: Address,
        reader: crate::Credential,
        issuer: crate::Credential,
    },
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Shared {
    #[serde(default)]
    pub passwords: bool,
    pub domain: Domain,
    pub version: u32,
    pub reader: Id,
}

#[derive(Serialize, Deserialize)]
pub enum Outcome {
    Installed(Vec<Persona>),
    Request(Recipient),
    Cancelled,
    Sent(Package),
    Shared(Shared),
}
impl Agent {
    pub fn transfer(&self, op: Operation) -> Result<Outcome> {
        self.request(Request::Transfer(Box::new(op)), |reply| match reply {
            Reply::Transfer(out) => Ok(*out),
            _ => anyhow::bail!("expected transfer result"),
        })
    }
}

/// Display metadata for a selection. The receiving manager gets only the
/// approved subset and no reusable secret.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AccessKey {
    pub name: String,
    pub domain: Domain,
    pub version: u32,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Context {
    pub name: String,
    pub issuer: crate::Credential,
    pub preferences: serde_json::Value,
    pub access: Vec<AccessKey>,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Persona {
    pub name: String,
    pub subject: Id,
    pub keys: Vec<super::Key>,
    pub contexts: Vec<Context>,
}
