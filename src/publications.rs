//! Signed selections and local reading decisions. A reference carries no authority.
mod operations;
mod reader;
pub mod work;
use crate::{
    Address, Credential, Id, Result, Signed, Signer,
    resources::{
        Collection, Content, Exact, Item, Link, MAX_VALUE_BYTES, Payload, Record, Relation,
        address::ResourceAddress, relation_name,
    },
};
use anyhow::{Context, ensure};
pub use operations::*;
pub use reader::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const SCHEMA: &str = "tn/publication/1";
pub const REVIEW: &str = "tn/publication-review/1";
pub const HOME: &str = "tn-publications";
pub const MAX_DOCUMENT: usize = 8 * 1024 * 1024;

pub fn home(network: Id, subject: Id) -> ResourceAddress {
    let item = Collection::named(subject, HOME).item(Address::of(b"home"));
    ResourceAddress {
        network: Some(network),
        link: Link::Address {
            item,
            schema: SCHEMA.into(),
        },
    }
}

pub fn select(network: Id, uri: &str) -> Result<Link> {
    let address: ResourceAddress = uri.parse()?;
    ensure!(
        address.network.is_none_or(|n| n == network),
        "select the addressed network explicitly"
    );
    Ok(address.link)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Single,
    Set,
    OrderedList,
    Feed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub form: Form,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presentation: Option<String>,
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: String,
    pub references: Vec<Reference>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribution: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reference {
    pub name: String,
    pub address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<Signed<Record>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub network: Id,
    pub edition: Exact,
    pub text: String,
}

impl Review {
    /// Produce an independent endorsement using the agent's normal record policy.
    pub fn sign(&self, signer: &impl Signer) -> Result<Signed<Record>> {
        let value = serde_json::to_vec(self)?;
        let record = Record {
            item: Collection::named(signer.id(), "tn-reviews").item(Address::of(&value)),
            schema: REVIEW.into(),
            revision: 1,
            content: Content::Document {
                definition: None,
                links: vec![Relation {
                    name: "edition".into(),
                    target: Link::Revision(self.edition.clone()),
                }],
                value,
            },
        };
        record.validate(signer.credential(), record.item, REVIEW)?;
        signer.sign(record)
    }

    pub fn verify(
        signed: &Signed<Record>,
        reviewer: Credential,
        network: Id,
        target: &Link,
    ) -> Result<Self> {
        Record::verify(signed, reviewer, signed.body.item, REVIEW)?;
        let Content::Document {
            definition: None,
            links,
            value,
        } = &signed.body.content
        else {
            anyhow::bail!("expected a signed review")
        };
        let review: Self = serde_json::from_slice(value)?;
        ensure!(
            review.network == network
                && target.matches(&review.edition)
                && signed.body.revision == 1
                && signed.body.item
                    == Collection::named(reviewer.id, "tn-reviews").item(Address::of(value))
                && links
                    == &[Relation {
                        name: "edition".into(),
                        target: Link::Revision(review.edition.clone())
                    }],
            "review for another edition or network"
        );
        Ok(review)
    }
}

/// The exact body shown to an editor, plus its optional stream.
pub struct Draft {
    pub record: Record,
    pub stream: Option<Vec<u8>>,
}

impl Document {
    // The array preserves the publisher's chronology. Only sets ignore order.
    fn links(&self, network: Id) -> Result<Vec<Relation>> {
        ensure!(!self.title.trim().is_empty(), "missing publication title");
        ensure!(
            self.form != Form::Single || self.entries.len() == 1,
            "single needs one entry"
        );
        let mut ids = BTreeSet::new();
        let mut links = Vec::new();
        for entry in &self.entries {
            ensure!(
                relation_name(&entry.id) && ids.insert(&entry.id),
                "invalid or duplicate entry ID"
            );
            ensure!(!entry.references.is_empty(), "entry needs a reference");
            let mut names = BTreeSet::new();
            for reference in &entry.references {
                ensure!(
                    relation_name(&reference.name) && names.insert(&reference.name),
                    "invalid or duplicate reference name"
                );
                let target = select(network, &reference.address)?;
                if let Some(signed) = &reference.review {
                    // Integrity only. Attribution requires an independent credential.
                    Review::verify(signed, signed.issuer, network, &target)?;
                }
                links.push(Relation {
                    name: format!("r{}", links.len()),
                    target,
                });
            }
        }
        Ok(links)
    }

    pub fn prepare(&self, network: Id, item: Item, expected: u64) -> Result<Draft> {
        let value = serde_json::to_vec(self)?;
        ensure!(value.len() <= MAX_DOCUMENT, "publication too large");
        let links = self.links(network)?;
        let (content, stream) = if value.len() <= MAX_VALUE_BYTES && links.len() <= 8 {
            (
                Content::Document {
                    definition: None,
                    links,
                    value,
                },
                None,
            )
        } else {
            (Content::Data(Payload::of(&value)), Some(value))
        };
        Ok(Draft {
            record: Record {
                item,
                revision: expected.checked_add(1).context("revision overflow")?,
                schema: SCHEMA.into(),
                content,
            },
            stream,
        })
    }

    /// Use a recognized publisher credential. The callback is used only for streams.
    pub fn open(
        network: Id,
        target: &Link,
        publisher: Credential,
        signed: &Signed<Record>,
        fetch: impl FnOnce(Payload) -> Result<Vec<u8>>,
    ) -> Result<(Exact, Self)> {
        let pin = Record::verify(signed, publisher, target.item(), SCHEMA)?;
        ensure!(target.matches(&pin), "wrong publication edition");
        let content = &signed.body.content;
        let mut document: Self = match content {
            Content::Document {
                definition: None,
                value,
                ..
            } => serde_json::from_slice(value)?,
            Content::Data(payload) | Content::MerkleV1 { payload, .. } => {
                ensure!(
                    payload.length <= MAX_DOCUMENT as u64,
                    "publication too large"
                );
                let value = fetch(*payload)?;
                ensure!(Payload::of(&value) == *payload, "wrong publication bytes");
                serde_json::from_slice(&value)?
            }
            _ => anyhow::bail!("expected publication document"),
        };
        let expected = document.links(network)?;
        if let Content::Document { links, .. } = content {
            ensure!(links == &expected, "publication link index mismatch");
        }
        if document.form == Form::Set {
            document.entries.sort_by(|a, b| a.id.cmp(&b.id));
        }
        Ok((pin, document))
    }
}

#[cfg(test)]
mod tests;
