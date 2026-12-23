//! Inline selections shared by the photo, audience and provider exit scenarios.
use anyhow::{Result, ensure};
use tn_app::{garden, releases};
use trust_network::{
    Credential, Id, Signed, Wallet,
    publications::{self, Document, Entry, Form, Reference},
    resources::{Item, Link, Record},
};

pub fn entry(
    network: Id,
    id: &str,
    target: Link,
    summary: &str,
    review: Option<Signed<Record>>,
) -> Entry {
    Entry {
        id: id.into(),
        references: vec![Reference {
            name: "release".into(),
            address: releases::address(network, target),
            review,
        }],
        title: None,
        summary: Some(summary.into()),
        tags: vec![],
        date: None,
        attribution: None,
    }
}

pub fn publish(
    network: Id,
    curator: &Wallet,
    item: Item,
    entries: Vec<Entry>,
) -> Result<Signed<Record>> {
    let draft = Document {
        title: "Editors".into(),
        form: Form::OrderedList,
        description: String::new(),
        presentation: None,
        entries,
    }
    .prepare(network, item, 0)?;
    ensure!(draft.stream.is_none(), "expected an inline selection");
    curator.sign(draft.record)
}

pub fn browse(
    network: Id,
    curator: Credential,
    item: Item,
    record: &Signed<Record>,
    recognized: impl Fn(Id) -> Option<Credential>,
) -> Result<Vec<garden::Path>> {
    let source = releases::latest(item, publications::SCHEMA);
    garden::browse(
        network,
        &source,
        curator,
        record,
        |_| anyhow::bail!("unexpected stream"),
        recognized,
    )
}
