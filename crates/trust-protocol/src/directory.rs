//! Public signed records and pages for directory/1.
pub mod topic;
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use serde::{Deserialize, Serialize};

pub const PAGE: usize = 16;
pub const MAX_TTL: u64 = 86_400;
pub const MAX_VALUE: usize = 2048;
pub type Cursor = (Id, Id);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub network: Id,
    pub key: Address,
    pub publisher: Id,
    pub id: Id,
    pub revision: u64,
    pub issued: u64,
    pub expires: u64,
    /// None withdraws this record. An empty byte string is a valid publication.
    pub value: Option<Vec<u8>>,
}
impl Statement for Record {
    const SCHEMA: &'static str = "directory/record/1";
}
impl Record {
    pub fn cursor(&self) -> Cursor {
        (self.publisher, self.id)
    }
    pub fn live(&self, now: u64) -> bool {
        self.value.is_some() && self.issued <= now && now < self.expires
    }
    /// Internal replication also carries expired versions and withdrawals.
    pub fn verify(
        record: &Signed<Self>,
        network: Id,
        key: Address,
        publisher: Credential,
        now: u64,
    ) -> Result<()> {
        let r = &record.body;
        ensure!(
            r.network == network
                && r.key == key
                && r.publisher == publisher.id
                && r.revision > 0
                && r.issued <= now
                && r.expires > r.issued
                && r.expires - r.issued <= MAX_TTL
                && r.value.as_ref().is_none_or(|v| v.len() <= MAX_VALUE),
            "invalid directory record"
        );
        record.verify(publisher)
    }
}

#[derive(Serialize, Deserialize)]
pub enum Request {
    Publish(Box<Signed<Record>>),
    Withdraw(Box<Signed<Record>>),
    Lookup { key: Address, after: Option<Cursor> },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub key: Address,
    pub records: Vec<Signed<Record>>,
    pub next: Option<Cursor>,
    pub complete: bool,
}

#[derive(Serialize, Deserialize)]
pub enum Reply {
    Applied(Address),
    Resolved(Page),
}

/// The same fallback can host independent inventories for two preferred trackers.
pub fn tracker_key(primary: Id, availability: Address) -> Address {
    Address::of(
        &[
            b"tracker/key/1".as_slice(),
            primary.to_string().as_bytes(),
            availability.as_bytes(),
        ]
        .concat(),
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Busy {
    pub network: Id,
    /// None applies to the service, Some only to this scoped record key.
    pub key: Option<Address>,
    pub issued: u64,
    pub retry: u64,
}
impl Statement for Busy {
    const SCHEMA: &'static str = "tracker/busy/1";
}
impl Busy {
    pub fn check(
        signed: &Signed<Self>,
        issuer: Credential,
        network: Id,
        key: Option<Address>,
        now: u64,
    ) -> Result<()> {
        signed.verify(issuer)?;
        let b = &signed.body;
        ensure!(
            b.network == network
                && (b.key.is_none() || b.key == key)
                && b.issued <= now
                && now < b.retry
                && b.retry - b.issued <= 60,
            "unrelated or expired tracker notice"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackerHint {
    pub primary: Id,
    pub busy: Option<Signed<Busy>>,
}

#[derive(Serialize, Deserialize)]
pub enum TrackerRequest {
    Local(Request),
    Health,
}

#[derive(Serialize, Deserialize)]
pub enum TrackerReply {
    Local(Reply),
    Busy(Signed<Busy>),
    Healthy,
    Full,
}
