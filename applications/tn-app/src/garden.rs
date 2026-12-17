//! Local recommendations. A directory carries signed reviews and resource
//! links. Resolving a link, contacting a supplier and installing are separate.
use crate::kit;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use trust_network::{
    Address, Credential, Id, Signed, Signer, Statement,
    resources::{Content, Exact, Item, Link, Record, Relation},
};

pub const SCHEMA: &str = "trial/app-directory/1";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub edition: Exact,
    pub text: String,
}

impl Statement for Review {
    const SCHEMA: &'static str = "trial/app-review/1";
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub note: String,
    pub review: Signed<Review>,
}

pub fn publish(
    curator: &impl Signer,
    item: Item,
    revision: u64,
    entries: Vec<(Link, Entry)>,
) -> Result<Signed<Record>> {
    ensure!(
        item.collection.subject == curator.id() && (1..=8).contains(&entries.len()),
        "invalid directory"
    );
    let (links, notes): (Vec<_>, Vec<_>) = entries
        .into_iter()
        .enumerate()
        .map(|(i, (target, entry))| {
            (
                Relation {
                    name: format!("app-{i}"),
                    target,
                },
                entry,
            )
        })
        .unzip();
    let directory = curator.sign(Record {
        item,
        revision,
        schema: SCHEMA.into(),
        content: Content::Document {
            definition: None,
            links,
            value: serde_json::to_vec(&notes)?,
        },
    })?;
    Record::verify(&directory, directory.issuer, item, SCHEMA)?;
    Ok(directory)
}

#[derive(Serialize)]
pub struct Path {
    pub directory: Exact,
    pub target: Link,
    pub reviewer: Id,
    pub review: Address,
    pub entry: Entry,
}

impl Path {
    /// A stable recommendation can outlive the edition its reviewer tried.
    /// Return the exact selected edition and whether that review covers it.
    pub fn check(&self, publisher: Credential, release: &kit::PublicLink) -> Result<(Exact, bool)> {
        let selected = release.pin(publisher, self.target.item())?;
        ensure!(self.target.matches(&selected), "wrong recommended release");
        let reviewed = self.entry.review.body.edition == selected;
        Ok((selected, reviewed))
    }
}

pub fn browse(
    curator: Credential,
    item: Item,
    record: &Signed<Record>,
    recognized: impl Fn(Id) -> Option<Credential>,
) -> Result<Vec<Path>> {
    let directory = Record::verify(record, curator, item, SCHEMA)?;
    let Content::Document { links, value, .. } = &record.body.content else {
        anyhow::bail!("expected directory")
    };
    let notes: Vec<Entry> = serde_json::from_slice(value)?;
    ensure!(
        !links.is_empty() && links.len() == notes.len(),
        "missing annotations"
    );
    links
        .iter()
        .zip(notes)
        .map(|(link, entry)| {
            let reviewer = entry.review.issuer.id;
            entry
                .review
                .verify(recognized(reviewer).context("unknown reviewer")?)?;
            let target = link.target.clone();
            ensure!(
                target.schema() == kit::SCHEMA && target.matches(&entry.review.body.edition),
                "unrelated review"
            );
            Ok(Path {
                directory: directory.clone(),
                target,
                reviewer,
                review: entry.review.reference()?,
                entry,
            })
        })
        .collect()
}
