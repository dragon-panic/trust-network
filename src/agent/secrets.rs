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
    Create,
    Status,
    Unlock {
        idle: u64,
    },
    Lock,
    Passwd,
    Rotate,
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
    Status { locked: bool, version: u32 },
    Prepared(Box<Record>),
    Revealed,
}

impl Agent {
    pub fn secrets(&self, domain: Domain, op: Operation) -> Result<Outcome> {
        let Reply::Secrets(out) = self.request(Request::Secrets {
            domain,
            op: Box::new(op),
        })?
        else {
            anyhow::bail!("expected vault reply")
        };
        Ok(*out)
    }
}
