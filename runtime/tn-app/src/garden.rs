//! Discover releases in an ordinary publication. Opening the selection
//! resolves no targets and grants no permission to install or run code.
use crate::{kit, releases};
use anyhow::{Context, Result, ensure};
use std::sync::Arc;
use trust_network::{
    Address, Credential, Id, Signed,
    publications::{Document, Review, select},
    resources::{Exact, Link, Payload, Record},
};

#[derive(Debug)]
pub struct Endorsement {
    pub reviewer: Id,
    pub digest: Address,
    pub edition: Exact,
    pub text: String,
}

#[derive(Debug)]
pub struct Path {
    pub network: Id,
    pub directory: Exact,
    pub entry: String,
    pub reference: String,
    pub summary: Option<Arc<str>>,
    pub target: Link,
    pub review: Option<Endorsement>,
}

impl Path {
    /// Compare an independently verified selection with the recommendation.
    /// A stable address can outlive the edition its reviewer tried.
    pub fn covers(&self, network: Id, selected: &Exact) -> Result<bool> {
        ensure!(
            network == self.network && self.target.matches(selected),
            "wrong recommended release"
        );
        Ok(self.review.as_ref().is_some_and(|r| &r.edition == selected))
    }

    pub fn check(&self, publisher: Credential, release: &kit::PublicLink) -> Result<(Exact, bool)> {
        let selected = release.pin(publisher, self.target.item())?;
        let reviewed = self.covers(self.network, &selected)?;
        Ok((selected, reviewed))
    }
}

/// Use the curator's and reviewers' independently recognized credentials.
/// The fetch callback supplies only the publication itself for streamed sets.
pub fn browse(
    network: Id,
    source: &Link,
    curator: Credential,
    record: &Signed<Record>,
    fetch: impl FnOnce(Payload) -> Result<Vec<u8>>,
    recognized: impl Fn(Id) -> Option<Credential>,
) -> Result<Vec<Path>> {
    let (directory, document) = Document::open(network, source, curator, record, fetch)?;
    let mut paths = Vec::new();
    for entry in document.entries {
        // A streamed entry can have many references sharing one long summary.
        let summary: Option<Arc<str>> = entry.summary.map(Arc::from);
        for reference in entry.references {
            let target = select(network, &reference.address)?;
            if !matches!(target.schema(), kit::SCHEMA | releases::SCHEMA) {
                continue;
            }
            let review = if let Some(signed) = reference.review {
                let reviewer = signed.issuer.id;
                let credential = recognized(reviewer).context("unknown reviewer")?;
                let review = Review::verify(&signed, credential, network, &target)?;
                Some(Endorsement {
                    reviewer,
                    digest: signed.reference()?,
                    edition: review.edition,
                    text: review.text,
                })
            } else {
                None
            };
            paths.push(Path {
                network,
                directory: directory.clone(),
                entry: entry.id.clone(),
                reference: reference.name,
                summary: summary.clone(),
                target,
                review,
            });
        }
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_network::{
        Wallet,
        publications::{self, Entry, Form, Reference},
        resources::Collection,
    };

    #[test]
    fn a_streamed_feed_opens_only_the_selection() -> Result<()> {
        let network = Id::new()?;
        let curator = Wallet::new()?;
        let source = publications::home(network, curator.id()).link;
        let target = Link::Address {
            item: Collection::named(Id::new()?, "applications").item(Address::of(b"editor")),
            schema: releases::SCHEMA.into(),
        };
        let address = releases::address(network, target.clone());
        let draft = Document {
            title: "Tools".into(),
            description: String::new(),
            form: Form::Feed,
            presentation: None,
            entries: vec![Entry {
                id: "editors".into(),
                title: None,
                summary: Some("Travel tools".into()),
                tags: vec![],
                date: None,
                attribution: None,
                references: (0..9)
                    .map(|n| Reference {
                        name: format!("mirror-{n}"),
                        address: address.clone(),
                        review: None,
                    })
                    .collect(),
            }],
        }
        .prepare(network, source.item(), 0)?;
        let bytes = draft.stream.unwrap();
        let selection = curator.sign(draft.record)?;
        let read = |stream| {
            browse(
                network,
                &source,
                curator.credential(),
                &selection,
                |_| Ok(stream),
                |_| panic!("an unreviewed listing needs no reviewer"),
            )
        };
        assert!(read(Vec::new()).is_err());
        let paths = read(bytes)?;
        assert_eq!(paths.len(), 9);
        assert!(
            paths
                .iter()
                .all(|p| p.target == target && p.review.is_none())
        );
        assert_eq!(paths[8].reference, "mirror-8");
        Ok(())
    }
}
