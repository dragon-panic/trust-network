//! One stream lock orders owner changes and appends. Logical positions do
//! not count retry evidence, physical files or transport attempts.
mod feed;
mod retention;
mod transfer;
use super::{Collections, Event};
use anyhow::{Context, Result, ensure};
#[cfg(test)]
use crypto::Wallet;
use crypto::{Address, Credential, Id, Signed};
use protocol::contributions::retention::{Retention, Summary};
use protocol::{
    authorization::{Grant, Permission},
    contributions::{
        Action, Batch, Change, Decision, Entry, MAX_PAGE, MAX_STREAMS, Page, Policy, Receipt,
        Reply, Request, Route, Terms,
    },
    profiles,
    resolution::{Lookup, Resolution},
    resources::Collection,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::PathBuf};

#[derive(Serialize, Deserialize)]
pub(super) enum Commit {
    Imported(Box<transfer::Installed>),
    Repacked(Box<Signed<Log>>),
    Expired {
        at: u64,
        range: protocol::contributions::retention::Range,
        index: u64,
    },
    Control {
        at: u64,
        instruction: Box<Signed<Change>>,
        decision: Signed<Decision>,
    },
    Accepted(Accepted),
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Accepted {
    route: Route,
    index: u64,
    grant: Address,
    sequence: u64,
    bytes: u64,
    accepted: u64,
    retry_through: u64,
    receipt: Signed<Receipt>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Writer {
    summary: bool,
    retired: u64,
    grant: Signed<Grant>,
    terms: Terms,
    closed: bool,
    bytes: u64,
    cutoff: u64,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub(super) struct Log {
    omitted: bool,
    import: Option<protocol::contributions::transfer::Handoff>,
    pending: Option<retention::Pending>,
    epoch: Option<Address>,
    terms: Option<Retention>,
    #[serde(with = "store::pairs")]
    summaries: BTreeMap<Address, Summary>,
    retired: Vec<Accepted>,
    route: Option<Route>,
    head: u64,
    revision: u64,
    policy: Option<Policy>,
    #[serde(with = "store::pairs")]
    decisions: BTreeMap<Id, Signed<Decision>>,
    #[serde(with = "store::pairs")]
    writers: BTreeMap<Address, Writer>,
    #[serde(with = "store::pairs")]
    readers: BTreeMap<Address, feed::Reader>,
    entries: Vec<Accepted>,
    frozen: Option<Signed<Change>>,
}

fn successor(index: u64) -> Result<u64> {
    index.checked_add(1).context("collection index exhausted")
}

impl Commit {
    pub(super) fn validate(&self, log: Option<&Log>) -> Result<()> {
        let empty = Log::default();
        let current = log.unwrap_or(&empty);
        ensure!(current.frozen.is_none(), "collection frozen");
        match self {
            Self::Repacked(base) => {
                ensure!(log.is_none(), "unexpected journal checkpoint");
                base.verify(base.body.route.context("missing route")?.provider)?;
                base.body.validate_retention()?;
            }
            Self::Expired { at, range, index } => ensure!(
                current.expiring(*at)? == Some(*range) && *index == successor(current.head)?,
                "invalid age retirement"
            ),
            Self::Imported(installed) => installed.validate(log)?,
            Self::Control {
                at,
                instruction,
                decision,
            } => {
                let change = &instruction.body;
                ensure!(
                    !current.decisions.contains_key(&change.id)
                        && decision.issuer == change.route.provider
                        && decision.body.request == instruction.reference()?,
                    "invalid control evidence"
                );
                let (head, revision) = current.change_position(change, *at)?;
                ensure!(
                    decision.body.index == head && decision.body.policy_revision == revision,
                    "invalid collection order"
                );
            }
            Self::Accepted(a) => {
                current.admit(a.grant, a.receipt.body.batch, a.bytes, usize::MAX)?;
                let writer = current.writers.get(&a.grant).context("unknown writer")?;
                ensure!(
                    Some(a.route) == current.route
                        && a.index == successor(current.head)?
                        && current
                            .route
                            .is_some_and(|r| r.provider == a.receipt.issuer)
                        && !writer.closed
                        && a.sequence == successor(writer.cutoff)?
                        && writer
                            .bytes
                            .checked_add(a.bytes)
                            .is_some_and(|v| v <= writer.terms.bytes)
                        && a.retry_through
                            == a.accepted
                                .checked_add(current.policy()?.retry_seconds)
                                .context("invalid retry window")?,
                    "invalid contribution order"
                );
            }
        }
        Ok(())
    }
}

impl Log {
    fn policy(&self) -> Result<&Policy> {
        self.policy
            .as_ref()
            .context("unknown contribution collection")
    }

    fn change_position(&self, change: &Change, now: u64) -> Result<(u64, u64)> {
        let mut revision = self.revision;
        let mut advance = true;
        if !matches!(change.action, Action::Define(_)) {
            ensure!(self.route == Some(change.route), "wrong log placement");
        }
        match &change.action {
            Action::Retention { expected, terms } => {
                ensure!(
                    self.revision == *expected && self.pending.is_none(),
                    "stale or pending retention policy"
                );
                terms.validate(self.policy()?)?;
                ensure!(terms.bytes >= self.bytes(), "retire existing bytes first");
                advance = self.terms != Some(*terms);
                if advance {
                    revision = successor(revision)?;
                }
            }
            Action::Prepare { grant, summary, .. } => self.check_prepare(*grant, summary, now)?,
            Action::Retire { range, replacement } => {
                self.check_retire(*range, *replacement, now)?
            }
            Action::CancelReplacement(batch) => ensure!(
                self.pending
                    .as_ref()
                    .is_some_and(|p| p.batch == *batch && p.accepted.is_none()),
                "missing or accepted replacement"
            ),
            Action::Define(policy) => {
                ensure!(self.route.is_none(), "collection already defined");
                policy.validate()?;
                revision = 1;
            }
            Action::Grant { grant, terms } => {
                ensure!(self.writers.len() < MAX_STREAMS, "stream limit");
                ensure!(
                    !self.writers.values().any(|w| w.terms.stream == terms.stream
                        || w.grant.body.issuance == grant.body.issuance),
                    "stream or issuance already used"
                );
            }
            Action::Share { grant, stream } => {
                ensure!(
                    self.readers.len() < MAX_STREAMS
                        && !self
                            .readers
                            .values()
                            .any(|r| r.grant.body.issuance == grant.body.issuance),
                    "reader issuance unavailable"
                );
                ensure!(
                    stream.is_none_or(|s| self.writers.values().any(|w| w.terms.stream == s)),
                    "unknown stream filter"
                );
            }
            Action::Unshare(reference) => {
                advance = !self
                    .readers
                    .get(reference)
                    .context("unknown reader")?
                    .closed
            }
            Action::Withdraw(reference) => {
                advance = !self
                    .writers
                    .get(reference)
                    .context("unknown writer")?
                    .closed;
            }
            Action::Policy { expected, policy } => {
                policy.validate()?;
                let previous = self.policy()?;
                ensure!(self.pending.is_none(), "pending replacement");
                if let Some(t) = self.terms {
                    t.validate(policy)?;
                }
                ensure!(self.revision == *expected, "stale policy revision");
                ensure!(
                    policy.schema == previous.schema
                        && policy.capacity >= self.entries.len() as u64,
                    "incompatible contribution policy"
                );
                advance = policy != previous;
                if advance {
                    revision = successor(revision)?;
                }
            }
            Action::Freeze {
                expected,
                destination,
            } => {
                ensure!(self.pending.is_none(), "replacement pending");
                ensure!(*expected == self.head, "stale collection index");
                if let Some(locator) = destination {
                    ensure!(
                        locator.ids.id != change.route.provider.id
                            && (1..=1024).contains(&locator.access_point.len()),
                        "invalid destination"
                    );
                }
            }
        }
        Ok((
            if advance {
                successor(self.head)?
            } else {
                self.head
            },
            revision,
        ))
    }

    pub(super) fn apply(&mut self, commit: &Commit) {
        match commit {
            Commit::Repacked(base) => *self = base.body.clone(),
            Commit::Expired { range, index, .. } => {
                self.retire(*range);
                self.head = *index;
            }
            Commit::Imported(installed) => *self = installed.log(),
            Commit::Control {
                at: _,
                instruction,
                decision,
            } => {
                let change = &instruction.body;
                self.head = decision.body.index;
                self.revision = decision.body.policy_revision;
                self.decisions.insert(change.id, decision.clone());
                match &change.action {
                    Action::Retention { terms, .. } => self.terms = Some(*terms),
                    Action::Prepare {
                        grant,
                        batch,
                        summary,
                    } => {
                        self.writers.get_mut(grant).unwrap().summary = true;
                        self.pending = Some(retention::Pending {
                            grant: *grant,
                            batch: *batch,
                            summary: summary.clone(),
                            accepted: None,
                        });
                    }
                    Action::Retire { range, .. } => self.retire(*range),
                    Action::CancelReplacement(_) => self.pending = None,
                    Action::Define(policy) | Action::Policy { policy, .. } => {
                        self.route = Some(change.route);
                        self.policy = Some(policy.clone());
                    }
                    Action::Grant { grant, terms } => {
                        self.writers.insert(
                            grant.reference().expect("serializable grant"),
                            Writer {
                                retired: 0,
                                summary: false,
                                grant: *grant.clone(),
                                terms: *terms,
                                closed: false,
                                bytes: 0,
                                cutoff: 0,
                            },
                        );
                    }
                    Action::Withdraw(reference) => {
                        self.writers
                            .get_mut(reference)
                            .expect("validated writer")
                            .closed = true
                    }
                    Action::Share { grant, stream } => {
                        self.readers.insert(
                            grant.reference().expect("serializable grant"),
                            feed::Reader {
                                grant: *grant.clone(),
                                stream: *stream,
                                closed: false,
                            },
                        );
                    }
                    Action::Unshare(reference) => {
                        self.readers
                            .get_mut(reference)
                            .expect("validated reader")
                            .closed = true
                    }
                    Action::Freeze { .. } => self.frozen = Some(*instruction.clone()),
                }
            }
            Commit::Accepted(a) => {
                self.head = a.index;
                let writer = self.writers.get_mut(&a.grant).expect("validated writer");
                writer.bytes += a.bytes;
                writer.cutoff = a.sequence;
                if writer.summary {
                    self.pending.as_mut().expect("checked summary").accepted = Some(a.clone());
                } else {
                    self.entries.push(a.clone());
                }
            }
        }
    }

    fn change(
        &self,
        ids: &Collections<'_>,
        owner: Credential,
        proposal: Box<Signed<Change>>,
        now: u64,
    ) -> Result<(Option<Event>, Reply)> {
        proposal.verify(owner)?;
        let reference = proposal.reference()?;
        let change = &proposal.body;
        if let Some(decision) = self.decisions.get(&change.id) {
            ensure!(
                decision.body.request == reference,
                "control identity conflict"
            );
            return Ok((None, Reply::Changed(decision.clone())));
        }
        if let Action::Freeze { expected, .. } = change.action {
            ensure!(expected == self.head, "stale collection index");
        }
        ensure!(self.frozen.is_none(), "collection frozen");
        if let Action::Share { grant, .. } = &change.action {
            feed::validate(grant, owner, ids.network, change.route, now)?;
        }
        if let Action::Grant { .. } = change.action {
            let (grant, _) = change.validate_grant(owner, ids.network)?;
            ensure!(grant.body.through >= now, "expired writer grant");
        }
        let (index, policy_revision) = self.change_position(change, now)?;
        let decision = ids.provider.sign(Decision {
            request: reference,
            index,
            policy_revision,
        })?;
        let commit = Commit::Control {
            at: now,
            instruction: proposal,
            decision: decision.clone(),
        };
        Ok((
            Some(Event::Contribution(Box::new(commit))),
            Reply::Changed(decision),
        ))
    }

    fn append(
        &self,
        ids: &Collections<'_>,
        caller: Credential,
        owner: Credential,
        batch: Signed<Batch>,
        now: u64,
    ) -> Result<(Option<Event>, Reply)> {
        let b = &batch.body;
        ensure!(
            self.route == Some(b.route) && self.frozen.is_none(),
            "wrong or frozen log"
        );
        let writer = self
            .writers
            .get(&b.grant)
            .context("writer not authorized")?;
        ensure!(
            !writer.closed
                && writer.grant.body.network == ids.network
                && writer.terms.stream == b.stream
                && writer
                    .grant
                    .body
                    .covers(caller.id, &Permission::Command("Append".into()), now),
            "writer not authorized"
        );
        batch.verify(owner)?;
        let digest = batch.reference()?;
        if b.sequence <= writer.cutoff {
            let entry = self
                .evidence()
                .find(|a| a.grant == b.grant && a.sequence == b.sequence && now <= a.retry_through)
                .context("sequence retired, acceptance unresolved")?;
            ensure!(entry.receipt.body.batch == digest, "sequence conflict");
            return Ok((None, Reply::Appended(entry.receipt.clone())));
        }
        ensure!(b.sequence == successor(writer.cutoff)?, "sequence gap");
        let policy = self.policy()?;
        let bytes = b.validate(owner, policy)?;
        self.admit(b.grant, digest, bytes, ids.revision_limit)?;
        ensure!(
            bytes <= writer.terms.bytes - writer.bytes,
            "writer byte limit"
        );
        let recent = self
            .evidence()
            .filter(|a| a.grant == b.grant && now.saturating_sub(a.accepted) < 60)
            .count();
        ensure!(
            recent < writer.terms.per_minute as usize,
            "writer rate limit"
        );
        let index = successor(self.head)?;
        let receipt = ids.provider.sign(Receipt { batch: digest })?;
        let accepted = Accepted {
            route: b.route,
            index,
            grant: b.grant,
            sequence: b.sequence,
            bytes,
            accepted: now,
            retry_through: now
                .checked_add(policy.retry_seconds)
                .context("retry window overflow")?,
            receipt: receipt.clone(),
        };
        // Staging is idempotent and invisible until its journal event is durable.
        let path = ids.batch_path(b.route.collection, digest);
        fs::create_dir_all(path.parent().unwrap())?;
        let encoded = serde_json::to_vec(&batch)?;
        if writer.summary {
            store::stage_replacement(&path, &encoded)?;
        } else {
            store::install_or_compare(&path, &encoded)?;
        }
        Ok((
            Some(Event::Contribution(Box::new(Commit::Accepted(accepted)))),
            Reply::Appended(receipt),
        ))
    }

    fn history(
        &self,
        ids: &Collections<'_>,
        request: &Request,
        after: u64,
        limit: u16,
    ) -> Result<Reply> {
        ensure!(
            self.route == Some(request.route())
                && after <= self.head
                && (1..=MAX_PAGE).contains(&limit),
            "invalid history request"
        );
        let entries = self
            .entries
            .iter()
            .filter(|entry| entry.index > after)
            .take(usize::from(limit))
            .map(|entry| ids.load_entry(request.collection(), entry))
            .collect::<Result<_>>()?;
        let page = Page {
            epoch: self.epoch,
            omitted: self.omitted,
            preview: self.preview(types::now()?)?,
            summaries: self
                .summaries
                .iter()
                .map(|(d, s)| (*d, s.clone()))
                .collect(),
            request: request.digest()?,
            head: self.head,
            policy: self.policy()?.clone(),
            policy_revision: self.revision,
            entries,
        };
        Ok(Reply::History(Box::new(ids.provider.sign(page)?)))
    }

    pub(super) fn grants(&self) -> impl Iterator<Item = &Signed<Grant>> {
        self.writers
            .values()
            .filter(|w| !w.closed)
            .map(|w| &w.grant)
            .chain(
                self.readers
                    .values()
                    .filter(|r| !r.closed)
                    .map(|r| &r.grant),
            )
            .filter(|_| self.frozen.is_none())
    }

    pub(super) fn audit(
        &self,
        ids: &Collections<'_>,
        collection: Collection,
    ) -> Result<Vec<PathBuf>> {
        let route = self.route.context("uninitialized contribution log")?;
        ensure!(
            route.collection == collection
                && route.provider == ids.provider.credential()
                && route.network == ids.network.id,
            "wrong log"
        );
        let mut files = Vec::new();
        for entry in self.active() {
            let checked = ids.load_entry(collection, entry)?;
            ensure!(
                checked.batch.body.route.retained_at(route),
                "wrong batch route"
            );
            checked.batch.verify(checked.batch.issuer)?;
            checked
                .batch
                .body
                .validate(checked.batch.issuer, self.policy()?)?;
            files.push(ids.batch_path(collection, entry.receipt.body.batch));
        }
        Ok(files)
    }
}

impl Collections<'_> {
    fn batch_path(&self, collection: Collection, digest: Address) -> PathBuf {
        self.root
            .join(self.provider.id().to_string())
            .join("contributions")
            .join(self.network.storage_key().to_string())
            .join(collection.subject.to_string())
            .join(collection.collection.to_string())
            .join(digest.to_string())
    }

    fn load_entry(&self, collection: Collection, entry: &Accepted) -> Result<Entry> {
        let digest = entry.receipt.body.batch;
        let batch: Signed<Batch> = store::load(&self.batch_path(collection, digest))?;
        entry.receipt.verify(entry.route.provider)?;
        ensure!(
            batch.reference()? == digest
                && batch.body.route == entry.route
                && batch.body.route.collection == collection
                && batch.body.sequence == entry.sequence
                && batch.body.grant == entry.grant,
            "inconsistent batch data"
        );
        Ok(Entry {
            accepted_at: entry.accepted,
            index: entry.index,
            batch,
            receipt: entry.receipt.clone(),
        })
    }

    /// An approval to deliver a batch is independent of the required
    /// signatures of the collection owner. Only the owner can see indexes.
    pub fn handle_contribution(
        &self,
        caller: Credential,
        request: Request,
        resolve: impl FnOnce(&Lookup) -> Result<Signed<Resolution>>,
    ) -> Result<Reply> {
        let route = request.route();
        let collection = route.collection;
        ensure!(
            collection.subject != collection.collection
                && route.network == self.network.id
                && route.provider == self.provider.credential(),
            "wrong contribution destination"
        );
        let limit = self
            .limit
            .context("restricted contribution circuit required")?;
        ensure!(
            limit.supported(profiles::CONTRIBUTIONS)
                && limit
                    .capabilities
                    .contains(&(request.permission(), collection.scope()?)),
            "outside circuit limit"
        );
        let lookup = Lookup::new(collection.subject, Some(collection.collection))?;
        let resolution = resolve(&lookup)?;
        lookup.verify(&resolution, self.network)?;
        let placement = resolution
            .body
            .assignment
            .as_ref()
            .context("missing assignment")?;
        ensure!(
            placement.locator.ids == route.provider && placement.revision == route.assignment,
            "stale contribution placement"
        );
        let owner = resolution.body.credential;
        if matches!(request, Request::Change(_) | Request::History { .. }) {
            ensure!(caller == owner, "log owner required");
        }
        let stream = self.stream(collection);
        match request {
            Request::Read { .. } | Request::Notices { .. } => stream
                .state()?
                .log
                .context("unknown log")?
                .feed(self, caller, owner, &request, types::now()?),
            Request::History { after, limit, .. } => stream
                .state()?
                .log
                .context("unknown log")?
                .history(self, &request, after, limit),
            Request::Change(proposal) => stream.decide(|state, _| {
                if let Action::Retire {
                    replacement: Some(digest),
                    ..
                } = proposal.body.action
                    && let Some(log) = &state.log
                    && !log.decisions.contains_key(&proposal.body.id)
                {
                    let accepted = log
                        .pending
                        .as_ref()
                        .and_then(|p| p.accepted.as_ref())
                        .context("unconfirmed summary")?;
                    ensure!(accepted.receipt.body.batch == digest, "wrong summary");
                    self.load_entry(collection, accepted)?;
                }
                ensure!(
                    state.definition.is_none() && state.import.is_none(),
                    "ordinary collection"
                );
                let empty = Log::default();
                state
                    .log
                    .as_ref()
                    .unwrap_or(&empty)
                    .change(self, owner, proposal, types::now()?)
            }),
            Request::Append(batch) => stream.decide(|state, _| {
                state
                    .log
                    .as_ref()
                    .context("unknown contribution collection")?
                    .append(self, caller, owner, *batch, types::now()?)
            }),
        }
    }
}

#[cfg(test)]
mod tests;
