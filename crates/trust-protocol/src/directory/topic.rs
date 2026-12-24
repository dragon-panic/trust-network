//! Private, local discovery at one Directory. Neither a marker nor a
//! Directory signature authorizes a read from its source.
use super::{PAGE, Record};
use crate::Pattern;
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use serde::{Deserialize, Serialize};

pub const WINDOW: usize = 64;
pub const MAX_ACTORS: usize = 1024;

fn digest(value: &impl Serialize) -> Result<Address> {
    Ok(Address::of(&serde_json::to_vec(value)?))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Topic {
    pub network: Credential,
    pub owner: Id,
    /// Independently random. Rotate by distributing a fresh topic privately.
    pub name: Address,
}

impl Topic {
    pub fn key(self) -> Result<Address> {
        digest(&("directory/topic/1", self))
    }

    fn binding(self, channel: Address) -> Result<Address> {
        digest(&("directory/channel/1", self.key()?, channel))
    }

    /// Announce one opaque source position. None withdraws this source's hint.
    pub fn record(
        self,
        publisher: Id,
        channel: Address,
        marker: Option<Address>,
        revision: u64,
        issued: u64,
        expires: u64,
    ) -> Result<Record> {
        let binding = self.binding(channel)?;
        Ok(Record {
            network: self.network.id,
            key: self.key()?,
            publisher,
            id: publisher,
            revision,
            issued,
            expires,
            value: marker.map(|m| [*binding.as_bytes(), *m.as_bytes()].concat()),
        })
    }

    pub fn verify_record(
        self,
        record: &Signed<Record>,
        publisher: Credential,
        now: u64,
    ) -> Result<()> {
        Record::verify(record, self.network.id, self.key()?, publisher, now)?;
        ensure!(
            record.body.id == publisher.id
                && record.body.value.as_ref().is_none_or(|v| v.len() == 64),
            "invalid topic marker"
        );
        Ok(())
    }

    /// Extract a marker only from a verified record for the selected channel.
    pub fn marker(self, channel: Address, record: &Record) -> Result<Option<Address>> {
        ensure!(record.key == self.key()?, "wrong topic");
        let Some(bytes) = &record.value else {
            return Ok(None);
        };
        ensure!(
            bytes.len() == 64 && &bytes[..32] == self.binding(channel)?.as_bytes(),
            "unrelated channel marker"
        );
        Ok(Some(Address::from_bytes(bytes[32..].try_into()?)))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Access {
    pub topic: Topic,
    pub provider: Credential,
    pub actor: Id,
    pub revision: u64,
    pub announce: bool,
    pub observe: bool,
    pub through: u64,
}

impl Statement for Access {
    const SCHEMA: &'static str = "directory/topic-access/1";
}

impl Access {
    pub fn verify(
        signed: &Signed<Self>,
        network: Credential,
        provider: Credential,
        owner: Credential,
    ) -> Result<()> {
        let a = &signed.body;
        ensure!(
            a.topic.network == network
                && a.topic.owner == owner.id
                && a.provider == provider
                && a.revision > 0
                && (a.announce || a.observe) == (a.through > 0),
            "invalid topic access"
        );
        signed.verify(owner)
    }
}

/// A snapshot continuation carries the last publisher and the original cutoff.
pub type Continuation = (Id, Address);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Lookup(Option<Continuation>),
    Watch(Address),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Read {
    pub topic: Topic,
    pub challenge: Id,
    pub mode: Mode,
}

impl Read {
    pub fn new(topic: Topic, mode: Mode) -> Result<Self> {
        Ok(Self {
            topic,
            challenge: Id::new()?,
            mode,
        })
    }

    pub fn reference(self) -> Result<Address> {
        digest(&("directory/topic-read/1", self))
    }

    /// Resolve each source through the selected network. Verify the complete
    /// page before exposing any hint or letting the caller save its cursor.
    pub fn verify(
        self,
        signed: &Signed<Page>,
        provider: Credential,
        observer: Credential,
        channel: Address,
        now: u64,
        mut resolve: impl FnMut(Id) -> Result<Credential>,
    ) -> Result<()> {
        signed.verify(provider)?;
        let p = &signed.body;
        ensure!(
            p.request == self.reference()?
                && p.observer == observer
                && p.records.len() <= PAGE
                && (!p.more || p.records.len() == PAGE),
            "unrelated or oversized topic page"
        );
        let Some(cursor) = p.cursor else {
            ensure!(p.records.is_empty() && !p.more, "invalid topic gap");
            return Ok(());
        };
        let mut previous = match self.mode {
            Mode::Lookup(Some((after, through))) => {
                ensure!(cursor == through, "changed topic snapshot");
                Some(after)
            }
            Mode::Lookup(None) => None,
            Mode::Watch(after) => {
                ensure!(
                    (cursor == after) == p.records.is_empty(),
                    "invalid watch progress"
                );
                None
            }
        };
        let mut checked = std::collections::BTreeMap::new();
        for record in &p.records {
            let b = &record.body;
            let publisher = resolve(b.publisher)?;
            self.topic.verify_record(record, publisher, now)?;
            self.topic.marker(channel, b)?;
            ensure!(now < b.expires, "expired topic marker");
            if matches!(self.mode, Mode::Lookup(_)) {
                ensure!(
                    b.value.is_some() && previous.is_none_or(|id| id < b.publisher),
                    "unordered topic lookup"
                );
                previous = Some(b.publisher);
            } else {
                ensure!(
                    checked
                        .insert(b.publisher, b.revision)
                        .is_none_or(|r| r < b.revision),
                    "non-increasing source marker"
                );
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub request: Address,
    pub observer: Credential,
    /// None is an explicit coverage gap. Recover using a new authorized lookup.
    pub cursor: Option<Address>,
    pub more: bool,
    pub records: Vec<Signed<Record>>,
}

impl Statement for Page {
    const SCHEMA: &'static str = "directory/topic-page/1";
}

impl Page {
    pub fn continuation(&self) -> Result<Option<Continuation>> {
        let cursor = self.cursor.context("topic gap, restart lookup")?;
        if !self.more {
            return Ok(None);
        }
        Ok(Some((
            self.records
                .last()
                .context("empty continuation")?
                .body
                .publisher,
            cursor,
        )))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Request {
    SetTopicAccess(Box<Signed<Access>>),
    Announce(Topic, Box<Signed<Record>>),
    TopicReadV1(Read),
}

impl Request {
    pub fn pattern(&self) -> Pattern {
        match self {
            Self::TopicReadV1(Read {
                mode: Mode::Lookup(_),
                ..
            }) => Pattern::Query,
            Self::TopicReadV1(_) => Pattern::Subscribe,
            Self::SetTopicAccess(_) | Self::Announce(..) => Pattern::Command,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Reply {
    Applied(Address),
    Observed(Box<Signed<Page>>),
}

#[test]
fn independent_topic_contracts_verify_separate_signers_and_the_exact_request() -> Result<()> {
    #[derive(Deserialize)]
    struct Vector {
        owner: Credential,
        publisher: Credential,
        provider: Credential,
        observer: Credential,
        channel: Address,
        marker: Address,
        access: Signed<Access>,
        request: Read,
        page: Signed<Page>,
    }
    let v: Vector = serde_json::from_slice(include_bytes!("../../../../interop/topic.json"))?;
    let t = v.request.topic;
    Access::verify(&v.access, t.network, v.provider, v.owner)?;
    assert!(Access::verify(&v.access, t.network, v.publisher, v.owner).is_err());
    let verify = |read: Read, channel, source| {
        read.verify(&v.page, v.provider, v.observer, channel, 100, |_| {
            Ok(source)
        })
    };
    verify(v.request, v.channel, v.publisher)?;
    assert_eq!(
        v.page.body.records[0].body,
        t.record(v.publisher.id, v.channel, Some(v.marker), 1, 100, 200)?
    );
    assert!(verify(v.request, v.channel, v.provider).is_err());
    assert!(verify(v.request, Address::of(b"another channel"), v.publisher).is_err());
    assert!(verify(Read::new(t, v.request.mode)?, v.channel, v.publisher).is_err());
    Ok(())
}
