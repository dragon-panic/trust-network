//! Every conditional write is decided against the same history it extends.
mod access;
mod channel;
mod contributions;
mod data;
mod public;
pub use data::Placement;
mod transfer;
use access::{Access, Feed, Session};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Signed, Wallet};
use protocol::{
    Descriptor,
    authorization::{CircuitLimit, Grant, Revoke},
    resolution::Lookup,
    resources::{
        Acceptance, Collection, Content, Data, Definition, Item, MAX_PAGE, Page, Query, Record,
        Reply, Request, Stored, Submission, Target,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use store::{Aggregate, Stream};

use protocol::resources::transfer::{Checkpoint, Handoff, MAX_REVISIONS, validate_next};

#[derive(Serialize, Deserialize)]
enum Event {
    Contribution(Box<contributions::Commit>),
    Release(Box<public::Decision>),
    Suspended(Vec<Address>),
    Frozen(Box<Signed<Checkpoint>>),
    Imported {
        backing_sources: Address,
        evidence: Box<Handoff>,
        definition: Definition,
        records: Vec<Stored>,
    },
    Defined(Definition),
    Accepted(Box<Stored>),
    Granted {
        reference: Address,
        grant: Box<Signed<Grant>>,
    },
    Withdrawn(Signed<Revoke>),
}

#[derive(Default)]
struct State {
    log: Option<contributions::Log>,
    releases: BTreeMap<Address, Vec<public::Decision>>,
    definition: Option<Definition>,
    frozen: Option<Signed<Checkpoint>>,
    import: Option<Handoff>,
    import_receipts: BTreeMap<Address, (Address, Handoff)>,
    access: Access,
    history: Vec<Stored>,
    by_key: BTreeMap<Address, Vec<usize>>,
    by_target: BTreeMap<Item, BTreeSet<Address>>,
}

impl Aggregate for State {
    type Event = Event;
    fn validate_event(&self, event: &Event) -> Result<()> {
        if let Event::Contribution(commit) = event {
            ensure!(
                self.definition.is_none()
                    && self.history.is_empty()
                    && self.frozen.is_none()
                    && self.import.is_none(),
                "ordinary collection"
            );
            commit.validate(self.log.as_ref())?;
        } else {
            ensure!(self.log.is_none(), "contribution collection");
            if matches!(event, Event::Granted { .. } | Event::Release(_)) {
                ensure!(
                    !self
                        .definition
                        .as_ref()
                        .is_some_and(|d| d.schemas.iter().any(|s| s == protocol::channel::EVENT)),
                    "use channel policy"
                );
            }
        }
        Ok(())
    }

    fn apply(&mut self, event: &Event) {
        match event {
            Event::Contribution(commit) => {
                self.log.get_or_insert_with(Default::default).apply(commit)
            }
            Event::Release(decision) => {
                self.releases
                    .entry(decision.observation.body.item.key)
                    .or_default()
                    .push(*decision.clone());
            }
            Event::Suspended(refs) => {
                for reference in refs {
                    self.access.revoke(*reference);
                }
            }
            Event::Frozen(seal) => self.frozen = Some(*seal.clone()),
            Event::Imported {
                backing_sources,
                evidence,
                definition,
                records,
            } => {
                let mut receipts = std::mem::take(&mut self.import_receipts);
                receipts.insert(
                    evidence.import.body.checkpoint,
                    (*backing_sources, *evidence.clone()),
                );
                *self = Self {
                    import_receipts: receipts,
                    ..Self::default()
                };
                self.definition = Some(definition.clone());
                self.import = Some(*evidence.clone());
                for record in records {
                    self.append(record);
                }
            }
            Event::Defined(definition) => self.definition = Some(definition.clone()),
            Event::Granted { reference, grant } => self.access.accept(*reference, grant),
            Event::Withdrawn(claim) => self.access.revoke(claim.body.grant),
            Event::Accepted(stored) => self.append(stored),
        }
    }
}

impl State {
    fn append(&mut self, stored: &Stored) {
        let key = stored.record.body.item.key;
        if let Some(&idx) = self.by_key.get(&key).and_then(|v| v.last()) {
            for (_, link) in self.history[idx].record.body.content.links() {
                if let Some(keys) = self.by_target.get_mut(&link.item()) {
                    keys.remove(&key);
                }
            }
        }
        for (_, link) in stored.record.body.content.links() {
            self.by_target
                .entry(link.item())
                .or_default()
                .insert(stored.record.body.item.key);
        }
        self.by_key
            .entry(stored.record.body.item.key)
            .or_default()
            .push(self.history.len());
        self.history.push(stored.clone());
    }
}

fn page<'a>(mut matches: impl Iterator<Item = &'a Stored>, limit: usize) -> Page {
    let records: Vec<_> = matches.by_ref().take(limit).cloned().collect();
    let next = matches
        .next()
        .and_then(|_| records.last().map(|r| r.record.body.item.key));
    Page { records, next }
}

impl State {
    fn revision(&self, key: Address, revision: u64) -> Option<&Stored> {
        let index = usize::try_from(revision.checked_sub(1)?).ok()?;
        self.history.get(*self.by_key.get(&key)?.get(index)?)
    }

    fn current(&self, key: Address) -> Option<&Stored> {
        self.history.get(*self.by_key.get(&key)?.last()?)
    }

    fn list(&self, query: Query) -> Result<Page> {
        ensure!((1..=MAX_PAGE).contains(&query.limit), "invalid page limit");
        let keys: Box<dyn Iterator<Item = &Address> + '_> = match query.linked_to {
            Some(target) => Box::new(self.by_target.get(&target).into_iter().flatten()),
            None => Box::new(self.by_key.keys()),
        };
        let matches = keys
            .filter(|key| query.after.is_none_or(|after| **key > after))
            .filter_map(|key| self.current(*key))
            .filter(|entry| {
                let body = &entry.record.body;
                body.content != Content::Removed
                    && query
                        .schema
                        .as_ref()
                        .is_none_or(|schema| schema == &body.schema)
            });
        Ok(page(matches, query.limit))
    }
}

fn journals(root: &Path, provider: Credential, network: Credential) -> std::path::PathBuf {
    root.join(provider.id.to_string())
        .join("collections")
        .join(network.storage_key().to_string())
}

fn collection_stream(
    root: &Path,
    provider: Credential,
    network: Credential,
    collection: Collection,
) -> Stream<State> {
    Stream::new(
        journals(root, provider, network)
            .join(collection.subject.to_string())
            .join(collection.collection.to_string()),
    )
}

pub(crate) fn public_record(
    root: &Path,
    provider: Credential,
    network: Credential,
    item: Item,
) -> Result<Option<Stored>> {
    let state = collection_stream(root, provider, network, item.collection).state()?;
    Ok(state.current(item.key).cloned())
}

pub struct Collections<'a> {
    root: &'a Path,
    provider: &'a Wallet,
    network: Credential,
    limit: Option<&'a CircuitLimit>,
    revision_limit: usize,
    placement: Option<&'a Placement<'a>>,
}

impl<'a> Collections<'a> {
    pub fn new(root: &'a Path, provider: &'a Wallet, network: Credential) -> Self {
        Self {
            root,
            provider,
            network,
            limit: None,
            revision_limit: MAX_REVISIONS,
            placement: None,
        }
    }

    pub fn with_placement(mut self, placement: &'a Placement<'a>) -> Self {
        self.placement = Some(placement);
        self
    }

    /// Apply this circuit's accepted limit to every request handled here.
    pub fn with_limit(mut self, limit: &'a CircuitLimit) -> Self {
        self.limit = Some(limit);
        self
    }

    /// A provider can offer a smaller per-collection quota.
    pub fn with_revision_limit(mut self, limit: usize) -> Self {
        self.revision_limit = limit.min(MAX_REVISIONS);
        self
    }

    fn stream(&self, collection: Collection) -> Stream<State> {
        collection_stream(
            self.root,
            self.provider.credential(),
            self.network,
            collection,
        )
    }

    pub fn handle(
        &self,
        caller: Credential,
        request: Request,
        resolve: impl FnOnce(&Lookup) -> Result<crypto::Signed<protocol::resolution::Resolution>>,
    ) -> Result<Reply> {
        if let Some(limit) = self.limit {
            Self::check_limit(limit, &request)?;
        }
        let collection = request.collection();
        let lookup = Lookup::new(collection.subject, Some(collection.collection))?;
        let resolution = resolve(&lookup)?;
        lookup.verify(&resolution, self.network)?;
        let answer = &resolution.body;
        let placement = answer.assignment.as_ref().context("missing assignment")?;
        ensure!(
            placement.locator.ids == self.provider.credential(),
            "wrong IDS destination"
        );
        let owner = answer.credential;
        let session = Session {
            caller,
            owner,
            limit: self.limit,
        };
        let owner_only = || -> Result<()> {
            ensure!(caller == owner, "unrecognized signer or caller");
            Ok(())
        };
        let public = collection.subject == collection.collection;
        if public {
            owner_only()?;
        }
        let stream = self.stream(collection);
        let feed = |state, target| {
            Feed::open(
                state,
                self.network,
                self.provider,
                placement.revision,
                session,
                target,
            )
        };
        match request {
            Request::Release(change) => {
                owner_only()?;
                self.release(*change, placement)
            }
            Request::Public(query) => self.observe(*query, placement),
            Request::Checkpoint(_, destination) => {
                owner_only()?;
                ensure!(!public, "reserved descriptor collection");
                stream.decide(|state, _| {
                    state.checkpoint(self.provider, self.network, placement, destination)
                })
            }
            Request::History(_, offset, through) => {
                owner_only()?;
                ensure!(!public, "reserved descriptor collection");
                stream.state()?.history_page(offset, through)
            }
            Request::Grant(target, grant) => {
                owner_only()?;
                stream.decide(|state, _| {
                    state.active()?;
                    ensure!(state.definition.is_some(), "unknown collection");
                    state
                        .access
                        .grant(self.network, self.provider.id(), owner, target, grant)
                })
            }
            Request::Withdraw(_, claim) => {
                owner_only()?;
                claim.verify(owner)?;
                let reference = claim.body.grant;
                stream.decide(|state, _| {
                    state.active()?;
                    state.access.withdraw(claim)
                })?;
                Ok(Reply::Withdrawn(
                    protocol::authorization::RevocationReceipt::sign(
                        self.provider,
                        "ids/2",
                        reference,
                    )?,
                ))
            }
            Request::Snapshot(target) => feed(&stream.state()?, target)?.snapshot(None),
            Request::Continue(target, cursor, after) => {
                feed(&stream.state()?, target)?.snapshot(Some((cursor, after)))
            }
            Request::Poll(target, cursor) => feed(&stream.state()?, target)?.poll(cursor),
            Request::Describe(_) => {
                let state = stream.state()?;
                state.active()?;
                state.access.read(session, Target::Collection(collection))?;
                Ok(Reply::Description(state.definition))
            }
            Request::Define(definition) => {
                owner_only()?;
                ensure!(!public, "reserved descriptor collection");
                definition.validate()?;
                ensure!(
                    !definition
                        .schemas
                        .iter()
                        .any(|s| s == protocol::channel::EVENT),
                    "reserved channel collection"
                );
                stream.decide(|state, _| {
                    state.active()?;
                    if let Some(current) = &state.definition {
                        ensure!(*current == definition, "collection definition conflict");
                        return Ok((None, Reply::Defined));
                    }
                    Ok((Some(Event::Defined(definition)), Reply::Defined))
                })
            }
            Request::Stage(submission, offset, bytes) => {
                let s = *submission;
                ensure!(
                    !public
                        && s.provider == self.provider.id()
                        && s.assignment_revision == placement.revision,
                    "stale or wrong destination"
                );
                let body = &s.record.body;
                ensure!(
                    s.expected_revision.checked_add(1) == Some(body.revision),
                    "revision conflict"
                );
                let pin = Record::verify(&s.record, owner, body.item, &body.schema)?;
                let Some(payload) = body.content.stream() else {
                    anyhow::bail!("expected stream")
                };
                let state = stream.state()?;
                state.active()?;
                state.access.submit(session, pin.item)?;
                state
                    .definition
                    .as_ref()
                    .context("unknown collection")?
                    .check_record(body)?;
                if let Some(previous) = state.revision(pin.item.key, pin.revision) {
                    ensure!(previous.record == s.record, "revision conflict");
                } else {
                    ensure!(
                        state
                            .current(pin.item.key)
                            .map_or(0, |v| v.record.body.revision)
                            == s.expected_revision,
                        "revision conflict"
                    );
                    self.stage(&pin, payload, caller, offset, &bytes)?;
                }
                Ok(Reply::Staged)
            }
            Request::Submit(submission) => {
                let Submission {
                    provider,
                    assignment_revision,
                    expected_revision,
                    record,
                } = *submission;
                ensure!(
                    provider == self.provider.id() && assignment_revision == placement.revision,
                    "stale or wrong destination"
                );
                let body = &record.body;
                ensure!(
                    expected_revision.checked_add(1) == Some(body.revision),
                    "revision conflict"
                );
                ensure!(
                    body.schema != protocol::channel::EVENT,
                    "use channel contribution"
                );
                let exact = Record::verify(&record, answer.credential, body.item, &body.schema)?;
                if public {
                    let Content::Value(bytes) = &body.content else {
                        anyhow::bail!("expected descriptor")
                    };
                    let descriptor: crypto::Signed<Descriptor> = serde_json::from_slice(bytes)?;
                    Descriptor::open(&record, answer.credential, &descriptor.body.profile)?;
                }
                let receipt = self.provider.sign(Acceptance {
                    record: exact.digest,
                    resolution: resolution.reference()?,
                })?;
                let stored = Stored {
                    record,
                    lookup,
                    resolution,
                    receipt,
                };
                stream.decide(|state, _| {
                    state.active()?;
                    state.access.submit(session, exact.item)?;
                    if public {
                        // Peers can discover a route, but only its original network
                        // can authorize further publications at this provider.
                        if let Some(first) = state.history.first() {
                            ensure!(
                                first.resolution.issuer == self.network,
                                "wrong publishing network"
                            );
                        }
                    } else {
                        let definition = state.definition.as_ref().context("unknown collection")?;
                        definition.check_record(&stored.record.body)?;
                    }
                    let key = exact.item.key;
                    if let Some(previous) = state.revision(key, exact.revision) {
                        ensure!(previous.record == stored.record, "revision conflict");
                        return Ok((None, Reply::Committed(exact)));
                    }
                    validate_next(state.current(key), &stored)?;
                    ensure!(state.history.len() < self.revision_limit, "collection full");
                    if let Some(payload) = stored.record.body.content.stream() {
                        self.complete(
                            &exact,
                            payload,
                            caller,
                            stored.record.body.content.manifest().is_none(),
                        )?;
                    }
                    Ok((
                        Some(Event::Accepted(Box::new(stored))),
                        Reply::Committed(exact),
                    ))
                })
            }
            Request::Part(ref pin, offset) | Request::ExportData(ref pin, offset) => {
                let state = stream.state()?;
                let export = matches!(request, Request::ExportData(..));
                let stored = if export {
                    owner_only()?;
                    state.revision(pin.item.key, pin.revision)
                } else {
                    state.active()?;
                    state.access.read(session, Target::Item(pin.item))?;
                    state.current(pin.item.key)
                }
                .context("item unavailable")?;
                pin.verify(&stored.record, stored.resolution.body.credential)?;
                let payload = if export && pin.schema == protocol::channel::EVENT {
                    let event = protocol::channel::Event::decode(&stored.record)?;
                    let position = usize::try_from(event.header.sequence - 1)?;
                    protocol::resources::transfer::payloads(&state.history)?
                        .get(position)
                        .copied()
                        .flatten()
                        .context("attachment unavailable")?
                } else {
                    stored
                        .record
                        .body
                        .content
                        .stream()
                        .context("expected stream")?
                };
                if export && offset == u64::MAX {
                    return Ok(Reply::Source(
                        if stored.record.body.content.manifest().is_some() {
                            Data::ByteStream
                        } else {
                            self.source(pin)?
                        },
                    ));
                }
                self.part(pin, payload, offset)
            }
            Request::Read(item) | Request::Schema(item) => {
                let state = stream.state()?;
                state.active()?;
                state.access.read(session, Target::Item(item))?;
                let record = state.current(item.key).context("item unavailable")?;
                ensure!(
                    record.record.body.content != Content::Removed,
                    "item unavailable"
                );
                if matches!(request, Request::Schema(_)) {
                    let doc = state
                        .definition
                        .as_ref()
                        .and_then(|d| d.document(&record.record.body.schema))
                        .context("no portable schema")?;
                    return Ok(Reply::Schema(Box::new(doc.clone())));
                }
                let data = if matches!(record.record.body.content, Content::Data(_)) {
                    let pin = Record::verify(
                        &record.record,
                        record.resolution.body.credential,
                        item,
                        &record.record.body.schema,
                    )?;
                    self.source(&pin)?
                } else {
                    Data::ByteStream
                };
                Ok(Reply::Item {
                    metadata: Box::new(record.clone()),
                    tracker_v1: None,
                    data,
                })
            }
            Request::List(query) => {
                let state = stream.state()?;
                state.active()?;
                state.access.read(session, Target::Collection(collection))?;
                ensure!(public || state.definition.is_some(), "unknown collection");
                Ok(Reply::Page(state.list(query)?))
            }
        }
    }
}

impl Collections<'_> {
    /// Check every accepted revision at the operator's offline cutoff.
    /// A resumed provider retires all old grants before accepting requests.
    pub fn audit_offline(
        &self,
        collection: Collection,
        restoring: bool,
    ) -> Result<Vec<std::path::PathBuf>> {
        let mut files = Vec::new();
        let stream = self.stream(collection);
        let state = stream.state()?;
        if let Some(log) = &state.log {
            ensure!(!restoring, "contribution restore requires reconciliation");
            return log.audit(self, collection);
        }
        if let Some(d) = &state.definition {
            ensure!(d.collection == collection, "wrong definition");
        }
        let mut heads = BTreeMap::new();
        for (stored, payload) in state
            .history
            .iter()
            .zip(protocol::resources::transfer::payloads(&state.history)?)
        {
            let r = &stored.record.body;
            ensure!(r.item.collection == collection, "wrong item history");
            let pin = stored.verify(self.network, stored.receipt.issuer, r.item, &r.schema)?;
            if let Some(payload) = payload {
                files.push(self.local_payload(&pin, payload).with_context(|| {
                    format!("cannot back up missing IDS payload {}", pin.digest)
                })?);
            }
            validate_next(heads.insert(r.item.key, stored), stored)?;
        }
        if let Some(f) = state.frozen {
            Checkpoint::verify(&f, self.network, collection, &f.body.source)?;
            ensure!(
                f.body.history == Checkpoint::digest(&state.history)?,
                "inconsistent sealed history"
            );
        }
        if restoring {
            stream.decide(|s, _| {
                let refs = s.access.live_references();
                Ok(((!refs.is_empty()).then_some(Event::Suspended(refs)), ()))
            })?;
        }
        Ok(files)
    }
}

/// Private operator review, one collection snapshot at a time. No remote
/// inventory or other providers' decisions are implied by this local list.
pub fn direct_grants(
    root: &Path,
    provider: Credential,
    network: Credential,
    subject: crypto::Id,
) -> Result<Vec<(Collection, Signed<Grant>)>> {
    fn children(path: &Path) -> Result<Vec<crypto::Id>> {
        let mut ids = Vec::new();
        for entry in path.read_dir()? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                ids.push(
                    entry
                        .file_name()
                        .to_str()
                        .context("invalid journal path")?
                        .parse()?,
                );
            }
        }
        ids.sort();
        Ok(ids)
    }
    let now = types::now()?;
    let parent = journals(root, provider, network);
    let mut live = Vec::new();
    if !parent.try_exists()? {
        return Ok(live);
    }
    for owner in children(&parent)? {
        for id in children(&parent.join(owner.to_string()))? {
            if id == owner {
                continue;
            }
            let collection = Collection {
                subject: owner,
                collection: id,
            };
            let state = collection_stream(root, provider, network, collection).state()?;
            if state.frozen.is_some() {
                continue;
            }
            for grant in state
                .access
                .grants()
                .chain(state.log.iter().flat_map(contributions::Log::grants))
            {
                let g = &grant.body;
                if g.network == network
                    && g.service == provider.id
                    && g.subject == subject.into()
                    && g.through >= now
                {
                    live.push((collection, grant.clone()));
                }
            }
        }
    }
    Ok(live)
}
