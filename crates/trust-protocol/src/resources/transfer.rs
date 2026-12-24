//! An owner-requested, provider-attested prefix of one collection's history.
use super::{Collection, Content, Definition, Item, Stored};
use crate::resolution::{Assignment, Locator};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Archive links preserve a placement hint during a move even if all suppliers
/// are offline. Only a later complete read verifies that backing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Backing {
    Bytes(Vec<u8>),
    Archive { service: Id, root: layout::Share },
}
impl Backing {
    pub fn source(&self) -> super::Data {
        match self {
            Self::Bytes(_) => super::Data::ByteStream,
            Self::Archive { service, root } => super::Data::ArchiveLink {
                service: *service,
                root: root.clone(),
            },
        }
    }
}

pub const MAX_REVISIONS: usize = 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub network: Id,
    pub collection: Collection,
    pub definition: Address,
    pub source: Assignment,
    /// None is an ordinary backup. A named destination commits the source
    /// to closing the stream at this revision.
    pub destination: Option<Locator>,
    pub revision: u64,
    pub history: Address,
}
impl Statement for Checkpoint {
    const SCHEMA: &'static str = "ids/checkpoint/1";
}

impl Checkpoint {
    pub fn verify(
        signed: &Signed<Self>,
        network: Credential,
        collection: Collection,
        source: &Assignment,
    ) -> Result<()> {
        signed.verify(source.locator.ids)?;
        let body = &signed.body;
        ensure!(
            body.network == network.id
                && body.collection == collection
                && collection.collection != collection.subject
                && source.collection == collection.collection
                && body.source == *source
                && source.revision > 0
                && body.revision <= MAX_REVISIONS as u64,
            "wrong checkpoint scope"
        );
        if let Some(next) = &body.destination {
            ensure!(
                next.ids.id != source.locator.ids.id
                    && (1..=1024).contains(&next.access_point.len()),
                "invalid transfer destination"
            );
        }
        Ok(())
    }

    pub fn digest(history: &[Stored]) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(history)?))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub definition: Definition,
    pub checkpoint: Signed<Checkpoint>,
    pub records: Vec<Stored>,
    pub backings: Vec<Backing>,
}

/// Byte streams travel with the revision that committed them. For channels
/// only live attachments are portable. Derive the set from the complete
/// signed history so an exporter cannot omit a file or reintroduce it.
pub fn payloads(records: &[Stored]) -> Result<Vec<Option<super::Payload>>> {
    use crate::channel::{EVENT, Event, Kind};
    let mut live = BTreeMap::new();
    let mut result = Vec::with_capacity(records.len());
    for (index, stored) in records.iter().enumerate() {
        let record = &stored.record;
        if record.body.schema != EVENT {
            result.push(record.body.content.stream());
            continue;
        }
        let header = Event::decode(record)?.header;
        ensure!(
            header.sequence == index as u64 + 1
                && header.channel.network == stored.resolution.issuer,
            "wrong channel history"
        );
        match header.kind {
            Kind::Post { .. } => {
                live.insert(Event::pin(record)?, index);
            }
            Kind::Withdraw(pin) => {
                let Some(position) = live.remove(&pin) else {
                    anyhow::bail!("unknown withdrawal")
                };
                result[position] = None;
            }
        }
        result.push(header.attachment);
    }
    Ok(result)
}

impl Package {
    /// Compare a saved reference with the head at this verified cutoff.
    /// A prior signed value remains evidence after a signed removal.
    pub fn require_live(&self, pin: &super::Exact) -> Result<&Stored> {
        let Some(head) = self
            .records
            .iter()
            .rev()
            .find(|r| r.record.body.item == pin.item)
        else {
            anyhow::bail!("item outside export")
        };
        ensure!(head.record.body.content != Content::Removed, "item removed");
        pin.verify(&head.record, head.resolution.body.credential)?;
        Ok(head)
    }

    /// Check completeness and every revision, including removals and records
    /// accepted by an earlier assigned provider.
    pub fn verify(
        &self,
        network: Credential,
        collection: Collection,
        source: &Assignment,
    ) -> Result<()> {
        Checkpoint::verify(&self.checkpoint, network, collection, source)?;
        let proof = &self.checkpoint.body;
        self.definition.validate()?;
        ensure!(
            self.definition.collection == collection
                && self.definition.digest()? == proof.definition,
            "wrong collection definition"
        );
        ensure!(
            self.records.len() as u64 == proof.revision
                && Checkpoint::digest(&self.records)? == proof.history,
            "incomplete or reordered collection history"
        );
        let mut heads = BTreeMap::new();
        let mut backings = self.backings.iter();
        for (stored, payload) in self.records.iter().zip(payloads(&self.records)?) {
            let body = &stored.record.body;
            let item = collection.item(body.item.key);
            stored.verify_at(network, source, item, &body.schema)?;
            self.definition.check_record(body)?;
            validate_next(heads.insert(item, stored), stored)?;
            if let Some(p) = payload {
                let Some(backing) = backings.next() else {
                    anyhow::bail!("missing payload backing")
                };
                ensure!(
                    (body.schema != crate::channel::EVENT && body.content.manifest().is_none())
                        || matches!(backing, Backing::Bytes(_)),
                    "opaque backing for pinned manifest"
                );
                if let Backing::Bytes(bytes) = backing {
                    ensure!(super::Payload::of(bytes) == p, "wrong exported payload");
                }
            }
        }
        ensure!(backings.next().is_none(), "unrelated payload backing");
        Ok(())
    }
}

/// Both a live append and replay of an exported prefix obey the same rules.
pub fn validate_next(head: Option<&Stored>, stored: &Stored) -> Result<()> {
    let body = &stored.record.body;
    if let Some(head) = head {
        let prior = &head.record.body;
        if let Content::MerkleV1 { previous, .. } = body.content {
            ensure!(
                previous == Some(head.record.reference()?),
                "wrong previous edition"
            );
        }
        ensure!(
            prior.item == body.item && prior.revision.checked_add(1) == Some(body.revision),
            "revision conflict"
        );
        ensure!(prior.content != Content::Removed, "item removed");
        ensure!(
            body.content == Content::Removed || prior.content.link() == body.content.link(),
            "link substitution"
        );
        ensure!(prior.schema == body.schema, "schema substitution");
    } else {
        ensure!(
            body.revision == 1 && body.content != Content::Removed,
            "expected initial value"
        );
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    PendingReconciliation,
    ReadyForSwitch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Import {
    pub checkpoint: Address,
    pub verified_revision: u64,
    pub status: Status,
}
impl Statement for Import {
    const SCHEMA: &'static str = "ids/import/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Handoff {
    pub checkpoint: Signed<Checkpoint>,
    pub import: Signed<Import>,
}

impl Handoff {
    pub fn destination(&self, network: Credential, source: &Assignment) -> Result<&Locator> {
        let body = &self.checkpoint.body;
        Checkpoint::verify(&self.checkpoint, network, body.collection, source)?;
        let Some(destination) = &body.destination else {
            anyhow::bail!("backup has no proven final revision")
        };
        self.import.verify(destination.ids)?;
        ensure!(
            self.import.body.checkpoint == self.checkpoint.reference()?
                && self.import.body.verified_revision == body.revision
                && self.import.body.status == Status::ReadyForSwitch,
            "unconfirmed import"
        );
        Ok(destination)
    }
}

impl Stored {
    /// Only a network-signed earlier assignment can explain a different host.
    pub fn verify_at(
        &self,
        network: Credential,
        current: &Assignment,
        item: Item,
        schema: &str,
    ) -> Result<super::Exact> {
        let Some(accepted) = &self.resolution.body.assignment else {
            anyhow::bail!("missing accepting assignment")
        };
        ensure!(
            current.collection == item.collection.collection
                && (accepted == current || accepted.revision < current.revision),
            "unrelated acceptance"
        );
        self.verify(network, accepted.locator.ids, item, schema)
    }
}
