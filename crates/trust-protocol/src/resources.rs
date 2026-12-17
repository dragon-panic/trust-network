//! Portable owner-signed records. The destination belongs to a submission only.
pub mod address;
mod data;
pub use data::{Data, FRAME_BYTES, Payload};
pub mod private;
pub mod schema;
pub mod transfer;
use crate::authorization::{Grant, Permission, Revoke, Scope};
use crate::resolution::{Lookup, Resolution};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use schema::Schema;
use serde::{Deserialize, Serialize};

pub const MAX_VALUE_BYTES: usize = 32 * 1024;

pub fn versioned(name: &str) -> bool {
    name.len() <= 128
        && name.rsplit_once('/').is_some_and(|(path, version)| {
            path.split('/').all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
            }) && !version.starts_with('0')
                && version.bytes().all(|b| b.is_ascii_digit())
                && version.parse::<u64>().is_ok()
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Collection {
    pub subject: Id,
    pub collection: Id,
}

impl Collection {
    pub fn item(self, key: Address) -> Item {
        Item {
            collection: self,
            key,
        }
    }
    pub fn scope(self) -> Result<Scope> {
        Ok(Scope::Reference(
            "IdsCollection".into(),
            Address::of(&serde_json::to_vec(&(
                "ids/collection/1",
                self.subject,
                self.collection,
            ))?),
        ))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub collection: Collection,
    pub key: Address,
}

impl Item {
    pub fn scope(self) -> Result<Scope> {
        Ok(Scope::Reference(
            "IdsItem".into(),
            Address::of(&serde_json::to_vec(&(
                "ids/item/1",
                self.collection.subject,
                self.collection.collection,
                self.key,
            ))?),
        ))
    }
}

/// A stable address follows future revisions of the expected schema.
/// An exact link also pins the digest of the original signed envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Link {
    Address { item: Item, schema: String },
    Revision(Exact),
}

impl Link {
    pub fn schema(&self) -> &str {
        match self {
            Self::Address { schema, .. } => schema,
            Self::Revision(pin) => &pin.schema,
        }
    }
    pub fn item(&self) -> Item {
        match self {
            Self::Address { item, .. } => *item,
            Self::Revision(pin) => pin.item,
        }
    }

    pub fn matches(&self, pin: &Exact) -> bool {
        match self {
            Self::Address { item, schema } => *item == pin.item && *schema == pin.schema,
            Self::Revision(expected) => expected == pin,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Relation {
    pub name: String,
    pub target: Link,
}

pub fn relation_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Content {
    Data(Payload),
    MerkleV1 {
        payload: Payload,
        root: Address,
        previous: Option<Address>,
    },
    Value(Vec<u8>),
    Linked {
        target: Link,
        value: Vec<u8>,
    },
    Document {
        definition: Option<Address>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        links: Vec<Relation>,
        value: Vec<u8>,
    },
    Digest(Address),
    Removed,
}

impl Content {
    pub fn links(&self) -> impl Iterator<Item = (&str, &Link)> {
        let related: &[Relation] = match self {
            Self::Document { links, .. } => links,
            _ => &[],
        };
        self.link()
            .into_iter()
            .map(|link| ("target", link))
            .chain(related.iter().map(|r| (r.name.as_str(), &r.target)))
    }

    /// Single fixed extension target. Named document links are independent.
    pub fn link(&self) -> Option<&Link> {
        match self {
            Self::Linked { target, .. } => Some(target),
            _ => None,
        }
    }

    /// Open an inline value when the selected schema specifies JSON.
    pub fn json(&self) -> Result<serde_json::Value> {
        let (Self::Value(bytes)
        | Self::Document { value: bytes, .. }
        | Self::Linked { value: bytes, .. }) = self
        else {
            anyhow::bail!("expected inline JSON")
        };
        Ok(serde_json::from_slice(bytes)?)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "data::Envelope", try_from = "data::Envelope")]
pub struct Record {
    pub item: Item,
    pub schema: String,
    pub revision: u64,
    pub content: Content,
}

impl Statement for Record {
    const SCHEMA: &'static str = "ids/record/2";
}

impl Record {
    /// Check the statement before asking a signer to authorize it.
    pub fn validate(&self, owner: Credential, item: Item, schema: &str) -> Result<()> {
        ensure!(
            item.collection.subject == owner.id && self.item == item,
            "wrong record address"
        );
        ensure!(
            self.schema == schema && versioned(schema),
            "wrong or invalid record schema"
        );
        ensure!(self.revision > 0, "expected a positive revision");
        if let Content::MerkleV1 { previous, .. } = self.content {
            ensure!(
                previous.is_some() == (self.revision > 1),
                "invalid previous edition"
            );
        }
        if let Content::Document { links, .. } = &self.content {
            ensure!(
                links.len() <= 8
                    && links.iter().enumerate().all(|(i, r)| relation_name(&r.name)
                        && !links[..i].iter().any(|prior| prior.name == r.name)),
                "invalid or duplicate relation"
            );
        }
        for (_, link) in self.content.links() {
            ensure!(
                match link {
                    Link::Address { schema, .. } => versioned(schema),
                    Link::Revision(pin) => pin.revision > 0 && versioned(&pin.schema),
                },
                "invalid link target"
            );
        }
        if let Content::Value(bytes)
        | Content::Document { value: bytes, .. }
        | Content::Linked { value: bytes, .. } = &self.content
        {
            ensure!(bytes.len() <= MAX_VALUE_BYTES, "record value too large");
        }
        Ok(())
    }

    /// Verify against the caller's selected address, schema and recognized owner.
    pub fn verify(
        record: &Signed<Self>,
        owner: Credential,
        item: Item,
        schema: &str,
    ) -> Result<Exact> {
        let body = &record.body;
        body.validate(owner, item, schema)?;
        record.verify(owner)?;
        Ok(Exact {
            item,
            schema: schema.into(),
            revision: body.revision,
            digest: record.reference()?,
        })
    }
}

/// Pins an entire signed record, including its signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exact {
    pub item: Item,
    pub schema: String,
    pub revision: u64,
    pub digest: Address,
}

impl Exact {
    pub fn verify(&self, record: &Signed<Record>, owner: Credential) -> Result<()> {
        ensure!(
            &Record::verify(record, owner, self.item, &self.schema)? == self,
            "wrong signed revision"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Submission {
    pub provider: Id,
    pub assignment_revision: u64,
    pub expected_revision: u64,
    pub record: Signed<Record>,
}

/// Derive a stable collection GUID from a shared application name. The subject
/// remains part of every address, including when two users choose the same name.
impl Collection {
    pub fn named(subject: Id, name: &str) -> Self {
        Self {
            subject,
            collection: Id::for_obligation(Address::of(name.as_bytes())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub collection: Collection,
    pub schemas: Vec<String>,
    #[serde(default)]
    pub metadata: Metadata,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Metadata {
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub documents: Vec<Signed<Schema>>,
}

impl Definition {
    pub fn digest(&self) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(self)?))
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.metadata.name.len() <= 128
                && self.metadata.description.len() <= 1024
                && !self
                    .metadata
                    .name
                    .chars()
                    .chain(self.metadata.description.chars())
                    .any(char::is_control),
            "invalid collection metadata"
        );
        ensure!(
            (1..=32).contains(&self.schemas.len())
                && self
                    .schemas
                    .iter()
                    .enumerate()
                    .all(|(i, s)| versioned(s) && !self.schemas[..i].contains(s)),
            "invalid collection schemas"
        );
        self.check_documents()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Acceptance {
    pub record: Address,
    pub resolution: Address,
}

impl Statement for Acceptance {
    const SCHEMA: &'static str = "ids/accepted/1";
}

/// Verification evidence travels with the record across provider changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stored {
    pub record: Signed<Record>,
    pub lookup: Lookup,
    pub resolution: Signed<Resolution>,
    pub receipt: Signed<Acceptance>,
}

impl Stored {
    pub fn verify(
        &self,
        network: Credential,
        provider: Credential,
        item: Item,
        schema: &str,
    ) -> Result<Exact> {
        ensure!(
            self.lookup.subject == item.collection.subject
                && self.lookup.collection == Some(item.collection.collection),
            "wrong acceptance address"
        );
        self.lookup.verify(&self.resolution, network)?;
        ensure!(
            self.resolution
                .body
                .assignment
                .as_ref()
                .is_some_and(|a| a.locator.ids == provider),
            "wrong accepting provider"
        );
        let exact = Record::verify(&self.record, self.resolution.body.credential, item, schema)?;
        self.receipt.verify(provider)?;
        ensure!(
            self.receipt.body.record == exact.digest
                && self.receipt.body.resolution == self.resolution.reference()?,
            "unrelated record acceptance"
        );
        Ok(exact)
    }
}

pub const MAX_PAGE: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub linked_to: Option<Item>,
    pub collection: Collection,
    pub schema: Option<String>,
    pub after: Option<Address>,
    pub limit: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub records: Vec<Stored>,
    pub next: Option<Address>,
}

/// An item grant never implies collection-wide authority.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    Item(Item),
    Collection(Collection),
    /// A filter within an authorized collection. The schema key is SHA-256
    /// of the extension schema's UTF-8 name.
    Filter {
        collection: Collection,
        linked_to: Option<Item>,
        schema_key: Address,
    },
}

impl Target {
    pub fn schema(collection: Collection, schema: &str) -> Self {
        Self::Filter {
            collection,
            linked_to: None,
            schema_key: Address::of(schema.as_bytes()),
        }
    }

    pub fn links(collection: Collection, linked_to: Item, schema: &str) -> Self {
        Self::Filter {
            collection,
            linked_to: Some(linked_to),
            schema_key: Address::of(schema.as_bytes()),
        }
    }

    pub fn matches(self, record: &Record) -> bool {
        if let Self::Filter {
            linked_to,
            schema_key,
            ..
        } = self
        {
            return self.contains(record.item)
                && linked_to
                    .is_none_or(|item| record.content.links().any(|(_, l)| l.item() == item))
                && Address::of(record.schema.as_bytes()) == schema_key;
        }
        self.contains(record.item)
    }

    pub fn collection(self) -> Collection {
        match self {
            Self::Item(item) => item.collection,
            Self::Collection(collection) | Self::Filter { collection, .. } => collection,
        }
    }

    pub fn contains(self, item: Item) -> bool {
        match self {
            Self::Item(expected) => expected == item,
            Self::Collection(collection) | Self::Filter { collection, .. } => {
                collection == item.collection
            }
        }
    }

    pub fn scope(self) -> Result<Scope> {
        match self {
            Self::Item(item) => item.scope(),
            Self::Collection(collection) => collection.scope(),
            Self::Filter { .. } => anyhow::bail!("a filter is not a grant scope"),
        }
    }

    pub fn read(self) -> Permission {
        Permission::Query(
            match self {
                Self::Item(_) => "Read",
                Self::Collection(_) | Self::Filter { .. } => "List",
            }
            .into(),
        )
    }

    pub fn submit(self) -> Permission {
        Permission::Command(
            match self {
                Self::Item(_) => "Submit",
                Self::Collection(_) | Self::Filter { .. } => "SubmitAny",
            }
            .into(),
        )
    }

    pub fn subscribe(self) -> Permission {
        Permission::Subscribe(
            match self {
                Self::Item(_) => "ItemChanged",
                Self::Collection(_) | Self::Filter { .. } => "CollectionChanged",
            }
            .into(),
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor(pub Address);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub cursor: Cursor,
    pub page: Option<Page>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    Created,
    Replaced,
    Left,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notice {
    pub item: Item,
    pub revision: u64,
    pub change: Change,
}

impl Notice {
    pub const SCHEMA: &'static str = "ids/change/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Changes {
    pub cursor: Cursor,
    pub notices: Vec<Notice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Request {
    Release(Box<crate::public::Change>),
    Public(Box<crate::public::Query>),
    Checkpoint(Collection, Option<crate::resolution::Locator>),
    History(Collection, u64, u64),
    Define(Definition),
    Describe(Collection),
    /// Bounded frames of a conditional Submit. The final Submit admits the item.
    Stage(Box<Submission>, u64, Vec<u8>),
    Submit(Box<Submission>),
    Part(Exact, u64),
    ExportData(Exact, u64),
    Read(Item),
    Schema(Item),
    List(Query),
    Grant(Target, Box<Signed<Grant>>),
    Withdraw(Collection, Signed<Revoke>),
    Snapshot(Target),
    Continue(Target, Cursor, Address),
    Poll(Target, Cursor),
}

impl Request {
    pub fn collection(&self) -> Collection {
        match self {
            Self::Release(change) => change.item.collection,
            Self::Public(query) => query.item.collection,
            Self::Checkpoint(c, _) | Self::History(c, ..) | Self::Describe(c) => *c,
            Self::Define(d) => d.collection,
            Self::Stage(s, ..) | Self::Submit(s) => s.record.body.item.collection,
            Self::Part(pin, _) | Self::ExportData(pin, _) => pin.item.collection,
            Self::Read(item) | Self::Schema(item) => item.collection,
            Self::List(query) => query.collection,
            Self::Grant(target, _)
            | Self::Snapshot(target)
            | Self::Continue(target, ..)
            | Self::Poll(target, _) => target.collection(),
            Self::Withdraw(collection, _) => *collection,
        }
    }

    pub fn pattern(&self) -> crate::Pattern {
        match self {
            Self::Release(_)
            | Self::Checkpoint(..)
            | Self::Define(_)
            | Self::Stage(..)
            | Self::Submit(_)
            | Self::Grant(..)
            | Self::Withdraw(..) => crate::Pattern::Command,
            Self::Snapshot(_) | Self::Continue(..) | Self::Poll(..) => crate::Pattern::Subscribe,
            Self::Public(_)
            | Self::Part(..)
            | Self::ExportData(..)
            | Self::Read(_)
            | Self::Schema(_)
            | Self::List(_)
            | Self::History(..)
            | Self::Describe(_) => crate::Pattern::Query,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Reply {
    PublicBusy(Signed<crate::public::Busy>),
    Public(Box<crate::public::Proof>),
    Checkpoint(Box<Signed<transfer::Checkpoint>>, Definition),
    History(Vec<Stored>),
    Defined,
    Description(Option<Definition>),
    Committed(Exact),
    Item {
        metadata: Box<Stored>,
        data: Data,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tracker_v1: Option<Box<crate::directory::TrackerHint>>,
    },
    Staged,
    Part {
        offset: u64,
        bytes: Vec<u8>,
    },
    Source(Data),
    Schema(Box<Signed<Schema>>),
    Page(Page),
    Granted(Address),
    Withdrawn(Signed<crate::authorization::RevocationReceipt>),
    Snapshot(Snapshot),
    Changes(Changes),
}

impl crate::Descriptor {
    pub fn item(subject: Id, profile: &str) -> Item {
        Collection {
            subject,
            collection: subject,
        }
        .item(Address::of(profile.as_bytes()))
    }

    pub fn submission(
        self,
        owner: &impl crypto::Signer,
        provider: Id,
        assignment_revision: u64,
        expected_revision: u64,
    ) -> Result<Submission> {
        let item = Self::item(owner.id(), &self.profile);
        let value = serde_json::to_vec(&owner.sign(self)?)?;
        let record = owner.sign(Record {
            item,
            schema: Self::SCHEMA.into(),
            revision: expected_revision
                .checked_add(1)
                .ok_or_else(|| anyhow::anyhow!("revision exhausted"))?,
            content: Content::Value(value),
        })?;
        Ok(Submission {
            provider,
            assignment_revision,
            expected_revision,
            record,
        })
    }

    pub fn open(
        record: &Signed<Record>,
        credential: Credential,
        profile: &str,
    ) -> Result<Signed<Self>> {
        Record::verify(
            record,
            credential,
            Self::item(credential.id, profile),
            Self::SCHEMA,
        )?;
        let Content::Value(bytes) = &record.body.content else {
            anyhow::bail!("expected a descriptor value")
        };
        let descriptor: Signed<Self> = serde_json::from_slice(bytes)?;
        descriptor.verify(credential)?;
        ensure!(
            descriptor.body.profile == profile,
            "wrong descriptor profile"
        );
        Ok(descriptor)
    }
}
