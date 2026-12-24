//! Read-only projections of observations a trusted caller can already see.
//! No signer, service, clock, persistent state or automatic refresh.
use super::*;
use anyhow::{Result, ensure};
use std::collections::{BTreeMap, BTreeSet};

/// Optional provenance recorded by the synchronizer. A copy is sensitive
/// local input, never evidence of its own authenticity or an access grant.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ReviewCopy {
    pub snapshot: Snapshot,
    pub network: Id,
    pub subject: Id,
    pub through: Address,
    pub unavailable: Vec<Id>,
    /// Scoped session ID and contributing device.
    pub devices: Vec<(Id, Id)>,
}

impl ReviewCopy {
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Copy {
            snapshot: serde_json::Value,
            network: Id,
            subject: Id,
            through: Address,
            unavailable: Vec<Id>,
            devices: Vec<(Id, Id)>,
        }
        let copy: Copy = serde_json::from_slice(bytes)?;
        Ok(Self {
            snapshot: Snapshot::decode(&serde_json::to_vec(&copy.snapshot)?)?,
            network: copy.network,
            subject: copy.subject,
            through: copy.through,
            unavailable: copy.unavailable,
            devices: copy.devices,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Filter {
    pub network: Id,
    pub subject: Id,
    pub from: Option<u64>,
    pub until: Option<u64>,
    pub source: Option<Source>,
    pub guest: Option<Guest>,
    pub operation: Option<Operation>,
    pub decision: Option<Authority>,
    pub provider: Option<Id>,
    pub resource: Option<Scope>,
    pub trace: bool,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct Summary {
    pub coverage: Coverage,
    pub totals: Totals,
    pub decisions: BTreeMap<Authority, usize>,
    pub first_seen: Vec<Finding>,
    pub disclosures: Vec<Finding>,
    pub accepted: Vec<Finding>,
    pub charges: Vec<Finding>,
    pub terms: Vec<Finding>,
    pub continuing_subscriptions: Vec<Finding>,
    pub unresolved: Vec<Finding>,
    pub expired: Vec<Finding>,
    pub changes: Option<Vec<(Finding, Finding)>>,
    pub events: Vec<Event>,
}

#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct Coverage {
    pub first_observed: Option<u64>,
    pub last_observed: Option<u64>,
    pub sources: BTreeSet<Source>,
    pub gaps: u64,
    pub truncated: u64,
    pub earlier: &'static str,
    pub continuing_subscriptions: &'static str,
    pub terms: &'static str,
    pub through: Option<String>,
    pub unavailable: Option<Vec<String>>,
    /// One-based positions of unreadable or incomplete inputs, never paths.
    pub unavailable_reports: Vec<usize>,
    pub devices: BTreeMap<String, String>,
}

/// An evidence link names a specific event in the original local report.
/// Times are labels, never deduplication keys.
#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct Finding {
    pub time: u64,
    pub source: Source,
    pub session: String,
    pub action: u64,
    pub sequence: u64,
    pub guest: Option<Guest>,
    pub operation: Operation,
    pub recipient: String,
    pub scope: Scope,
    pub detail: Detail,
}

fn provider(recipient: Recipient) -> Option<Id> {
    use Recipient::*;
    match recipient {
        Irs(id) | Ids(id) | Group(id) | Channel(id) | Contributions(id) | Directory(id)
        | Archive(id) | Collection(id) | SimulatedDesk(id) => Some(id),
        Agent | Local | Guest(_) | Output => None,
    }
}

fn finding(e: &Event) -> Finding {
    let recipient = match provider(e.recipient) {
        Some(id) => format!("{} {id}", e.profile().unwrap_or("SimulatedDesk")),
        None => format!("{:?}", e.recipient),
    };
    Finding {
        time: e.time,
        source: e.source,
        session: e.session.to_string(),
        action: e.action,
        sequence: e.sequence,
        guest: e.guest,
        operation: e.operation,
        recipient,
        scope: e.scope,
        detail: e.detail,
    }
}

impl Filter {
    pub fn new(network: Id, subject: Id) -> Self {
        Self {
            network,
            subject,
            from: None,
            until: None,
            source: None,
            guest: None,
            operation: None,
            decision: None,
            provider: None,
            resource: None,
            trace: false,
        }
    }

    fn matches(&self, e: &Event) -> bool {
        self.source.is_none_or(|s| e.source == s)
            && self.guest.is_none_or(|g| e.guest == Some(g))
            && self.operation.is_none_or(|op| e.operation == op)
            && self
                .decision
                .is_none_or(|state| e.authority() == Some(state))
            && self
                .provider
                .is_none_or(|id| provider(e.recipient) == Some(id))
            && self.resource.is_none_or(|scope| e.scope == scope)
    }

    pub fn summarize_copy(&self, copy: &ReviewCopy) -> Result<Summary> {
        ensure!(
            (self.network, self.subject) == (copy.network, copy.subject),
            "different activity context"
        );
        let mut devices = BTreeMap::new();
        for &(session, device) in &copy.devices {
            ensure!(
                devices
                    .insert(session, device)
                    .is_none_or(|old| old == device),
                "conflicting session owner"
            );
        }
        let mut summary = self.summarize_with_devices(&copy.snapshot, Some(&devices))?;
        let coverage = &mut summary.coverage;
        coverage.through = Some(copy.through.to_string());
        coverage.unavailable = Some(copy.unavailable.iter().map(Id::to_string).collect());
        if !copy.unavailable.is_empty() {
            summary.changes = None;
        }
        for (session, device) in devices {
            coverage
                .devices
                .insert(session.to_string(), device.to_string());
        }
        Ok(summary)
    }

    /// Apply identity and half-open time boundaries before expanding any
    /// matching action. A guest filter can never pull in another principal.
    pub fn summarize(&self, snapshot: &Snapshot) -> Result<Summary> {
        self.summarize_with_devices(snapshot, None)
    }

    fn summarize_with_devices(
        &self,
        snapshot: &Snapshot,
        devices: Option<&BTreeMap<Id, Id>>,
    ) -> Result<Summary> {
        let from = self.from.unwrap_or(0);
        ensure!(
            self.until.is_none_or(|until| from < until),
            "empty time range"
        );
        let mut review = Review::default();
        review.import(snapshot)?;
        // Identify holes within a session before filtering out another
        // principal or time range. A bounded report labels its own prefix.
        let mut gaps = snapshot.gaps;
        let mut last = BTreeMap::new();
        for e in review.events() {
            if let Some(previous) = last.insert((e.source, e.session), e.sequence) {
                gaps = gaps.saturating_add(e.sequence - previous - 1);
            }
        }
        let mut prior = Snapshot::default();
        let mut current = Snapshot::default();
        for e in review.events().filter(|e| {
            e.network == Some(self.network)
                && e.subject == Some(self.subject)
                && self.until.is_none_or(|until| e.time < until)
        }) {
            if e.time < from {
                prior.events.push(e.clone());
            } else {
                current.events.push(e.clone());
            }
        }
        let mut interval = Review::default();
        interval.import(&current)?;
        let selected = interval.related(|e| self.matches(e));
        let mut rows: Vec<_> = selected.events().collect();
        rows.sort_by_key(|e| e.time);
        let sources: BTreeSet<_> = rows.iter().map(|e| e.source).collect();
        let mut previous = Review::default();
        previous.import(&prior)?;
        let previous = previous.related(|e| self.matches(e));
        let prior: Vec<_> = previous.events().collect();
        let reporters = |events: &[&Event]| {
            events
                .iter()
                .map(|e| (e.source, devices.and_then(|d| d.get(&e.session))))
                .collect::<BTreeSet<_>>()
        };
        let compare = !prior.is_empty()
            && !rows.is_empty()
            && gaps == 0
            && snapshot.truncated == 0
            && devices.is_none_or(|d| {
                prior
                    .iter()
                    .chain(&rows)
                    .all(|e| d.contains_key(&e.session))
            })
            && reporters(&rows) == reporters(&prior);
        let mut result = Summary {
            coverage: Coverage {
                first_observed: rows.first().map(|e| e.time),
                last_observed: rows.last().map(|e| e.time),
                sources,
                gaps,
                truncated: snapshot.truncated,
                earlier: if prior.is_empty() {
                    "Unavailable"
                } else {
                    "Observations available"
                },
                continuing_subscriptions: "Unobserved",
                terms: "Unobserved",
                through: None,
                unavailable: None,
                unavailable_reports: Vec::new(),
                devices: BTreeMap::new(),
            },
            totals: selected.totals(|_| true),
            decisions: selected.authority(|_| true),
            first_seen: Vec::new(),
            disclosures: Vec::new(),
            accepted: Vec::new(),
            charges: Vec::new(),
            terms: Vec::new(),
            continuing_subscriptions: Vec::new(),
            unresolved: Vec::new(),
            expired: Vec::new(),
            changes: compare.then(|| changes(&prior, &rows, devices)),
            events: if self.trace {
                selected.events().cloned().collect()
            } else {
                Vec::new()
            },
        };
        let mut recipients: BTreeSet<_> = prior
            .iter()
            .filter(|e| matches!(e.detail, Detail::Sent { .. }))
            .map(|e| e.recipient)
            .collect();
        let mut categories = BTreeSet::new();
        let mut orders = BTreeSet::new();
        let mut revisions = BTreeSet::new();
        for &e in &rows {
            if matches!(e.detail, Detail::Sent { .. }) && recipients.insert(e.recipient) {
                result.first_seen.push(finding(e));
            }
            match e.detail {
                Detail::Sent {
                    direction: Direction::Out,
                    category,
                }
                | Detail::Access {
                    direction: Direction::Out,
                    category,
                } if categories.insert((e.source, e.guest, e.recipient, category)) => {
                    result.disclosures.push(finding(e));
                }
                Detail::Accepted { revision, digest }
                    if e.operation == Operation::Submit
                        && matches!(e.recipient, Recipient::Ids(_))
                        && revisions.insert((revision, digest)) =>
                {
                    result.accepted.push(finding(e))
                }
                Detail::Charge { .. } if desk_order(e) && orders.insert((e.recipient, e.scope)) => {
                    result.charges.push(finding(e))
                }
                Detail::OrderTerms { .. } if desk_order(e) => {
                    result.coverage.terms = "Signed simulated desk instructions";
                    result.terms.push(finding(e));
                }
                Detail::Authority(Authority::Expired) => result.expired.push(finding(e)),
                _ => {}
            }
        }
        // Each subscription has its own attempt, even after a restart on
        // the same target. Only the host can report whether it was running.
        // Read in session sequence so clock adjustments cannot undo a stop.
        let mut live = BTreeMap::new();
        for e in selected.events() {
            if let Detail::Subscription { running } = e.detail
                && let Some(attempt) = e.attempt
                && matches!(e.recipient, Recipient::Ids(_))
                && matches!(
                    e.operation,
                    Operation::ItemChanged | Operation::CollectionChanged
                )
            {
                result.coverage.continuing_subscriptions = "Last observed local state";
                let key = (e.source, e.session, e.action, attempt);
                if running {
                    live.insert(key, e);
                } else {
                    live.remove(&key);
                }
            }
        }
        result.continuing_subscriptions = live.into_values().map(finding).collect();
        result.unresolved = unresolved(&selected);
        Ok(result)
    }
}

fn desk_order(e: &Event) -> bool {
    matches!(e.recipient, Recipient::SimulatedDesk(_)) && matches!(e.scope, Scope::Order(_))
}

// Order by source sequence, not wall time. An inspection can settle an exact
// proposal without providing evidence of a second acceptance.
fn unresolved(review: &Review) -> Vec<Finding> {
    let mut open = BTreeMap::new();
    let mut proposals = BTreeMap::new();
    let mut confirmed = BTreeSet::new();
    let mut submissions = BTreeSet::new();
    let mut receipts = BTreeSet::new();
    for e in review.events() {
        let key = (e.source, e.session, e.action, e.attempt);
        match e.detail {
            Detail::Sent { .. } | Detail::Outcome(Outcome::Unknown | Outcome::Pending)
                if e.attempt.is_some() =>
            {
                open.insert(key, e);
            }
            Detail::Proposed { revision, digest } if e.operation == Operation::Submit => {
                proposals.insert(key, (e.scope, revision, digest));
                submissions.insert((e.source, e.session, e.action, e.scope));
            }
            Detail::Accepted { revision, digest } | Detail::Inspected { revision, digest }
                if matches!(e.recipient, Recipient::Ids(_)) =>
            {
                confirmed.insert((e.scope, revision, digest));
                open.remove(&key);
            }
            Detail::Charge { .. } if desk_order(e) => {
                receipts.insert((e.recipient, e.scope));
                open.remove(&key);
            }
            Detail::Outcome(_) => {
                open.remove(&key);
            }
            _ => {}
        }
    }
    open.into_iter()
        .filter(|(key, e)| {
            if receipts.contains(&(e.recipient, e.scope)) {
                return false;
            }
            // A staging journal and the matching submission describe one save.
            if e.operation == Operation::Journal
                && submissions.contains(&(e.source, e.session, e.action, e.scope))
            {
                return false;
            }
            !proposals.get(key).is_some_and(|p| confirmed.contains(p))
        })
        .map(|(_, e)| finding(e))
        .collect()
}

// Compare only observed decisions or evidence at the same boundary. Absent
// rows, changed coverage and different releases imply no policy transition.
fn changes(
    old: &[&Event],
    new: &[&Event],
    devices: Option<&BTreeMap<Id, Id>>,
) -> Vec<(Finding, Finding)> {
    #[derive(PartialOrd, Ord, PartialEq, Eq)]
    enum Boundary {
        Permission(Scope, Rule),
        Trust(Scope, Claim),
        // The desk sets prices per operation. Each new order has its own
        // instruction ID, which still identifies the evidence in each finding.
        OrderTerms,
    }
    let latest = |events: &[&Event]| {
        let mut versions = BTreeMap::new();
        for &e in events {
            let kind = match e.detail {
                Detail::Permission { rule, .. } => {
                    let boundary = match rule {
                        Rule::Once
                        | Rule::SessionAllow
                        | Rule::RememberedAllow
                        | Rule::BlockOperation
                        | Rule::BlockProvider
                        | Rule::BlockRelease => Rule::HostPolicy,
                        other => other,
                    };
                    Boundary::Permission(e.scope, boundary)
                }
                Detail::Trust { claim, .. } => Boundary::Trust(e.scope, claim),
                Detail::OrderTerms { .. } if desk_order(e) => Boundary::OrderTerms,
                _ => continue,
            };
            let key = (
                devices.and_then(|d| d.get(&e.session)),
                e.source,
                e.guest,
                e.release,
                e.recipient,
                e.operation,
                kind,
            );
            let (prior, ambiguous) = versions.entry(key).or_insert_with(|| (e.clone(), false));
            if e.time > prior.time {
                *prior = e.clone();
                *ambiguous = false;
            } else if e.time == prior.time {
                if e.session == prior.session && e.sequence > prior.sequence {
                    *prior = e.clone();
                } else if e.session != prior.session {
                    // A random session ID cannot order simultaneous decisions.
                    *ambiguous = true;
                }
            }
        }
        versions
    };
    let before = latest(old);
    latest(new)
        .iter()
        .filter_map(|(key, (e, ambiguous))| {
            let (previous, was_ambiguous) = before.get(key)?;
            if *ambiguous || *was_ambiguous || e.detail == previous.detail {
                return None;
            }
            // A generic host decision lacks information about duration or
            // the reason for a block. Only its allow/refuse result is comparable.
            if let (
                Detail::Permission {
                    rule: a,
                    allowed: first,
                },
                Detail::Permission {
                    rule: b,
                    allowed: last,
                },
            ) = (previous.detail, e.detail)
                && (a == Rule::HostPolicy || b == Rule::HostPolicy)
                && first == last
            {
                return None;
            }
            Some((finding(previous), finding(e)))
        })
        .collect()
}

#[cfg(test)]
mod tests;
