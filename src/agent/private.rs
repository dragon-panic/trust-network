//! Agent operations for independent collection keys.
use super::{Agent, Reply, Request};
use crate::{
    Address, Credential,
    resources::{Collection, Record, Stored},
};
use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Domain {
    pub issuer: Credential,
    pub collection: Collection,
}

#[derive(Serialize, Deserialize)]
pub enum Access {
    Copy {
        stored: Box<Stored>,
    },
    Initialize,
    Rotate {
        current: u32,
    },
    Seal {
        key: Address,
        expected: u64,
        schema: String,
        value: Vec<u8>,
    },
    Read {
        stored: Box<Stored>,
        schema: String,
    },
}

#[derive(Serialize, Deserialize)]
pub enum Output {
    Version(u32),
    Prepared(Box<Record>),
    Opened(Vec<u8>),
}

impl Agent {
    /// Uses a verified manager and fresh local consent. The key stays in the agent.
    pub fn private(&self, domain: Domain, operation: Access) -> Result<Output> {
        self.request(
            Request::Private { domain, operation },
            |reply| match reply {
                Reply::Private(out) => Ok(out),
                _ => anyhow::bail!("unexpected private collection reply"),
            },
        )
    }
}

impl super::Persona {
    /// Request one value operation under the selected subject and collection
    /// policy. Rotation and copying remain manager operations.
    pub fn private(&self, domain: Domain, operation: Access) -> Result<Output> {
        self.private_observed(&self.trace, domain, operation)
    }

    /// Attribute this private value operation to its initiating action.
    pub fn private_observed(
        &self,
        trace: &crate::activity::Trace,
        domain: Domain,
        operation: Access,
    ) -> Result<Output> {
        self.request_with(
            trace,
            Request::PrivateAs {
                handle: self.handle,
                domain,
                operation,
            },
            |reply| match reply {
                Reply::Private(out) => Ok(out),
                _ => anyhow::bail!("unexpected private collection reply"),
            },
        )
    }
}
