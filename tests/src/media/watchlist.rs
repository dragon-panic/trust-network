//! An entry identifies a signed edition independently of any playback agreement.
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Signed, Statement};
use serde::{Deserialize, Serialize};
use webm::{Edition, indexed};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub edition_schema: String,
    pub edition: Address,
    pub note: Option<String>,
}

impl Entry {
    pub const SCHEMA: &'static str = "media/watchlist-entry/1";

    pub fn new<T: Statement>(
        edition: &Signed<T>,
        publisher: Credential,
        note: Option<String>,
    ) -> Result<Self> {
        edition.verify(publisher)?;
        let entry = Self {
            edition_schema: T::SCHEMA.into(),
            edition: edition.reference()?,
            note,
        };
        entry.validate()?;
        Ok(entry)
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            matches!(
                self.edition_schema.as_str(),
                Edition::SCHEMA | indexed::Edition::SCHEMA
            ),
            "unsupported edition schema"
        );
        ensure!(
            self.note.as_ref().is_none_or(|note| note.len() <= 4096),
            "note too long"
        );
        Ok(())
    }
}

use crypto::{Id, Wallet};
use protocol::resources::{Collection, Content, Record, Stored};

pub const COLLECTION: &str = "media/watchlist/1";

pub fn collection(subject: Id) -> Collection {
    Collection::named(subject, COLLECTION)
}

impl Entry {
    pub fn sign(&self, owner: &Wallet, expected: u64) -> Result<Signed<Record>> {
        self.validate()?;
        revision(
            owner,
            self.edition,
            expected,
            Content::Value(serde_json::to_vec(self)?),
        )
    }

    /// Decode a record returned by a verifying resource client.
    pub fn decode(stored: &Stored) -> Result<Self> {
        let record = &stored.record.body;
        ensure!(record.schema == Self::SCHEMA, "wrong watchlist schema");
        let Content::Value(bytes) = &record.content else {
            anyhow::bail!("missing watchlist value")
        };
        let entry: Self = serde_json::from_slice(bytes)?;
        entry.validate()?;
        ensure!(entry.edition == record.item.key, "wrong edition key");
        Ok(entry)
    }
}

pub fn remove(owner: &Wallet, edition: Address, expected: u64) -> Result<Signed<Record>> {
    revision(owner, edition, expected, Content::Removed)
}

fn revision(
    owner: &Wallet,
    edition: Address,
    expected: u64,
    content: Content,
) -> Result<Signed<Record>> {
    owner.sign(Record {
        item: collection(owner.id()).item(edition),
        schema: Entry::SCHEMA.into(),
        revision: expected
            .checked_add(1)
            .ok_or_else(|| anyhow::anyhow!("revision exhausted"))?,
        content,
    })
}

/// List the live editions whose media are outside a verified export.
pub fn external_editions(package: &protocol::resources::transfer::Package) -> Result<Vec<Address>> {
    let mut entries = std::collections::BTreeSet::new();
    for stored in &package.records {
        let body = &stored.record.body;
        if body.schema != Entry::SCHEMA {
            continue;
        }
        if body.content == Content::Removed {
            entries.remove(&body.item.key);
        } else {
            entries.insert(Entry::decode(stored)?.edition);
        }
    }
    Ok(entries.into_iter().collect())
}
