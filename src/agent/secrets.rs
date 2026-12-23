//! An agent request never carries a password or a vault passphrase.
//! A confirmed reveal goes exclusively to the agent's controlling terminal.
use super::{Agent, Reply, Request, private::Domain};
use crate::{
    Address, Result,
    resources::{Record, Stored},
};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub enum Operation {
    Backup {
        checkpoint: Option<Address>,
    },
    Restore {
        backup: Box<Backup>,
        fingerprint: Address,
    },
    Copy {
        stored: Box<Stored>,
        backup: Option<Address>,
    },
    EndRestore,
    Create,
    Status,
    Unlock {
        idle: u64,
    },
    Lock,
    Passwd,
    /// Identify one transition in this vault, including retries after restart.
    Rotate {
        expected: u32,
    },
    List,
    Store {
        item: Address,
        previous: Option<Box<Stored>>,
        generate: Option<u16>,
    },
    Remove(Box<Stored>),
    Reveal(Box<Stored>),
}
#[derive(Serialize, Deserialize)]
pub enum Outcome {
    Backup(Box<Backup>),
    Status { locked: bool, version: u32 },
    Rotated { version: u32 },
    Prepared(Box<Record>),
    Revealed,
}

impl Agent {
    pub fn secrets(&self, domain: Domain, op: Operation) -> Result<Outcome> {
        self.request(
            Request::Secrets {
                domain,
                op: Box::new(op),
            },
            |reply| match reply {
                Reply::Secrets(out) => Ok(*out),
                _ => anyhow::bail!("expected vault reply"),
            },
        )
    }
}

/// Authenticated keyring. A checkpoint binds a bulk archive to its signed history.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Backup {
    pub format: String,
    pub domain: Domain,
    pub checkpoint: Option<Address>,
    pub salt: [u8; 16],
    pub sealed: Vec<u8>,
}
impl Backup {
    pub fn fingerprint(&self) -> Result<Address> {
        super::transfer::fingerprint(self)
    }
}
