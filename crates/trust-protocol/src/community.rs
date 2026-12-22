//! A club designates one roster authority and one key desk. A roster edit
//! and the right to publish a new issue are distinct from access to an issue.
use crate::{
    Pattern,
    resources::{Collection, Content, Exact, Link, Record, Stored},
};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed};
use serde::{Deserialize, Serialize};

pub const SCHEMA: &str = "personal/share/1";
pub const SHARES: &str = "personal/shares/1";
pub const CHANGE: &str = "community/seat/1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Club {
    pub network: Credential,
    pub authority: Credential,
    pub desk: Credential,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    pub club: Club,
    pub person: Credential,
    pub reader: bool,
    pub editor: bool,
    /// Inclusive Unix seconds. Removing both roles uses zero.
    pub through: u64,
}

impl Seat {
    /// A scoped owner record lets the ordinary signing agent show the exact
    /// authority change. Other applications with a circuit cannot make one.
    pub fn record(&self, revision: u64) -> Result<Record> {
        let key = Address::of(&serde_json::to_vec(&(CHANGE, self.club, self.person.id))?);
        Ok(Record {
            item: Collection::named(self.club.authority.id, "tn-roster").item(key),
            revision,
            schema: CHANGE.into(),
            content: Content::Value(serde_json::to_vec(self)?),
        })
    }

    pub fn verify(signed: &Signed<Record>, club: Club) -> Result<Self> {
        let body = &signed.body;
        Record::verify(signed, club.authority, body.item, CHANGE)?;
        let Content::Value(value) = &body.content else {
            anyhow::bail!("expected a roster decision")
        };
        let seat: Seat = serde_json::from_slice(value)?;
        ensure!(
            seat.club == club && seat.record(body.revision)? == *body,
            "wrong club or seat"
        );
        Ok(seat)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum History {
    IncludeEarlier,
    SinceJoining,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub club: Club,
    pub provider: Credential,
    pub assignment: u64,
    pub history: History,
    pub through: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Issue {
    pub pin: Exact,
    pub policy: Policy,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Key(pub [u8; 32]);
impl Drop for Key {
    fn drop(&mut self) {
        crypto::wipe(&mut self.0);
    }
}

// A normal share starts with a bounded big-endian header length. The reserved
// prefix cannot occur there. Sign the audience and a commitment to the key
// as part of the same record as the encrypted program.
const PREFIX: &[u8] = &[255; 4];
pub fn envelope(policy: &Policy, key: &[u8; 32], sealed: &[u8]) -> Result<Vec<u8>> {
    let digest = Address::of(&serde_json::to_vec(&(
        "community/issue/1",
        policy,
        Address::of(key),
    ))?);
    Ok([PREFIX, digest.as_bytes(), sealed].concat())
}

pub fn payload(bytes: &[u8]) -> Result<&[u8]> {
    if bytes.starts_with(PREFIX) {
        bytes.get(36..).context("missing protected program")
    } else {
        Ok(bytes)
    }
}

impl Issue {
    pub fn verify(&self, stored: &Stored, key: &Key) -> Result<()> {
        let policy = &self.policy;
        let pin = stored.verify(policy.club.network, policy.provider, self.pin.item, SCHEMA)?;
        ensure!(
            pin == self.pin
                && pin.item.collection == Collection::named(pin.item.collection.subject, SHARES)
                && stored
                    .resolution
                    .body
                    .assignment
                    .as_ref()
                    .context("missing placement")?
                    .revision
                    == policy.assignment,
            "wrong program or assignment"
        );
        let Content::Value(bytes) = &stored.record.body.content else {
            anyhow::bail!("expected private program")
        };
        ensure!(
            envelope(policy, &key.0, payload(bytes)?)? == *bytes,
            "wrong policy or key"
        );
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
pub enum Request {
    Status(Option<Id>),
    Set(Box<Signed<Record>>),
    Publish(Box<Issue>, Key),
    Inspect(Link),
    Open(Box<Issue>),
}

impl Request {
    pub fn pattern(&self) -> Pattern {
        match self {
            Self::Set(_) | Self::Publish(..) => Pattern::Command,
            _ => Pattern::Query,
        }
    }
}

#[derive(Serialize, Deserialize)]
pub struct Status {
    pub club: Club,
    pub seat: Option<Signed<Record>>,
}

#[derive(Serialize, Deserialize)]
pub enum Reply {
    Status(Box<Status>),
    Published(Exact),
    Issue(Box<Issue>),
    Access(Box<Stored>, Key),
}
