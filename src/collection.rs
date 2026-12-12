//! Publishing selects a current edition. A root always identifies its original
//! content. Readers can resume a subscription from the last observed revision.
use crate::{
    circuit::{Caller, Pattern},
    crypto::{Address, Credential, Id, Signed, Statement},
    orders::Completion,
    store::{Aggregate, Stream},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edition {
    pub collection: Id,
    pub revision: u64,
    pub previous: Option<Address>,
    pub root: Address,
}
impl Statement for Edition {
    const SCHEMA: &'static str = "collection/release/1";
}
#[derive(Serialize, Deserialize)]
enum PublicationEvent {
    EditionPublished(Signed<Edition>),
    InspectionAttached { revision: u64, completion: Address },
}
#[derive(Default)]
struct Publication {
    editions: Vec<Signed<Edition>>,
}
impl Aggregate for Publication {
    type Event = PublicationEvent;
    fn apply(&mut self, event: &PublicationEvent) {
        if let PublicationEvent::EditionPublished(edition) = event {
            self.editions.push(edition.clone());
        }
    }
}
pub struct Collection {
    service: Credential,
    owner: Credential,
    id: Id,
    stream: Stream<Publication>,
}
impl Collection {
    pub fn at(root: &Path, service: Credential, owner: Credential, id: Id) -> Self {
        let path = root
            .join(service.id.to_string())
            .join("collections")
            .join(id.to_string());
        Self {
            service,
            owner,
            id,
            stream: Stream::new(path),
        }
    }
    pub fn publish(&self, caller: &Caller, edition: Signed<Edition>) -> Result<()> {
        ensure!(
            caller.for_service(self.service, Pattern::Command)? == self.owner,
            "publisher authority required"
        );
        edition.verify(self.owner)?;
        ensure!(edition.body.collection == self.id, "wrong collection");
        self.stream.decide(|s, _| {
            if s.editions.last() == Some(&edition) {
                return Ok((None, ()));
            }
            ensure!(
                edition.body.revision == s.editions.len() as u64 + 1
                    && edition.body.previous == s.editions.last().map(|e| e.body.root),
                "publication revision conflict"
            );
            Ok((Some(PublicationEvent::EditionPublished(edition)), ()))
        })
    }
    pub fn current(&self, caller: &Caller) -> Result<Option<Signed<Edition>>> {
        caller.for_service(self.service, Pattern::Query)?;
        Ok(self.stream.state()?.editions.pop())
    }
    /// Cursor-based delivery on an authorized subscription circuit. This
    /// collection publishes edition references to its connected subscribers.
    pub fn since(&self, caller: &Caller, revision: u64) -> Result<Vec<Signed<Edition>>> {
        caller.for_service(self.service, Pattern::Subscribe)?;
        let editions = self.stream.state()?.editions;
        ensure!(
            revision <= editions.len() as u64,
            "subscription cursor beyond head"
        );
        Ok(editions.into_iter().skip(revision as usize).collect())
    }
    pub fn attach(
        &self,
        caller: &Caller,
        expected: u64,
        runner: Credential,
        result: Signed<Completion>,
    ) -> Result<()> {
        ensure!(
            caller.for_service(self.service, Pattern::Command)? == self.owner,
            "publisher authority required"
        );
        result.verify(runner)?;
        self.stream.decide(|s, _| {
            let head = s.editions.last().context("unpublished collection")?;
            ensure!(
                expected == head.body.revision && result.body.input == head.body.root,
                "publication revision conflict"
            );
            Ok((
                Some(PublicationEvent::InspectionAttached {
                    revision: expected,
                    completion: result.reference()?,
                }),
                (),
            ))
        })
    }
}
