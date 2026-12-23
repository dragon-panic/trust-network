//! Group observations by UTC day. Keep enough private matching information
//! to recognize repeated reports and late answers after discarding the events.
use super::*;
use crate::activity::{Category, Direction, Outcome};

fn midnight(time: u64) -> u64 {
    time - time % 86_400
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Totals {
    pub actions: u64,
    pub sent: u64,
    pub accepted: u64,
    pub simulated_credits: u128,
    pub unresolved: u64,
}

impl Totals {
    fn add(&mut self, other: &Self) {
        self.actions += other.actions;
        self.sent += other.sent;
        self.accepted += other.accepted;
        self.simulated_credits += other.simulated_credits;
        self.unresolved += other.unresolved;
    }
}

/// One observation day, reporting device, destination and resource. A
/// disclosure is a reported handoff, never proof of playback or deletion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Row {
    /// Both dates are midnight UTC, in Unix seconds.
    pub observed: u64,
    pub received: u64,
    pub device: Id,
    pub scope: Scope,
    pub recipient: Recipient,
    pub disclosed: BTreeSet<Category>,
    pub totals: Totals,
    /// The signed batch or replacement responsible for this row.
    pub batch: Address,
    pub summarized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Coverage {
    Missing,
    Detail,
    Totals,
    Mixed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Day {
    pub coverage: Coverage,
    /// Gaps can lack an observation date. Do not claim a complete day.
    pub incomplete: bool,
    pub totals: Totals,
    pub rows: Vec<Row>,
}

impl Day {
    pub(super) fn from_rows<'a>(
        time: u64,
        rows: impl Iterator<Item = &'a Row>,
        incomplete: bool,
    ) -> Self {
        let mut totals = Totals::default();
        let mut summary = false;
        let mut detail = false;
        let mut selected = Vec::new();
        for row in rows.filter(|r| r.observed == midnight(time)) {
            summary |= row.summarized;
            detail |= !row.summarized;
            totals.add(&row.totals);
            selected.push(row.clone());
        }
        let coverage = match (summary, detail) {
            (false, false) => Coverage::Missing,
            (true, false) => Coverage::Totals,
            (false, true) => Coverage::Detail,
            (true, true) => Coverage::Mixed,
        };
        Self {
            coverage,
            incomplete: incomplete || coverage == Coverage::Missing,
            totals,
            rows: selected,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Value {
    pub summary: Summary,
    days: BTreeMap<u64, Totals>,
    gaps: u64,
    truncated: u64,
    groups: Vec<Group>,
}

// Scope each session once, including the event source. Store no full event,
// event time, guest, release, action link, proposal bytes or raw session ID.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Label {
    observed: u64,
    received: u64,
    device: Id,
    recipient: Recipient,
    scope: Scope,
    session: Id,
}

#[derive(Clone, Serialize, Deserialize)]
struct Group(Label, Vec<Mark>);

// Sequence and content commitment detect duplicates and conflicting reports.
// The last two fields correlate an attempt with its eventual evidence.
#[derive(Clone, Serialize, Deserialize)]
struct Mark(u64, Id, Option<u64>, Effect);

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Effect {
    Action,
    Dispatch(Option<Category>),
    Disclose(Category),
    Proposal(Address),
    Accepted(Address),
    Inspected(Address),
    Charged(u64),
    Pending,
    Closed,
    Other,
}

impl Mark {
    fn new(e: &Event) -> Result<Self> {
        let evidence = |revision: u64, digest: Address| -> Result<Address> {
            Ok(Address::of(&serde_json::to_vec(&(revision, digest))?))
        };
        let ids = matches!(e.recipient, Recipient::Ids(_));
        let effect = match e.detail {
            Detail::Action => Effect::Action,
            Detail::Sent {
                direction,
                category,
            } => Effect::Dispatch((direction == Direction::Out).then_some(category)),
            Detail::Access {
                direction: Direction::Out,
                category,
            } => Effect::Disclose(category),
            Detail::Proposed { revision, digest } if ids && e.operation == Operation::Submit => {
                Effect::Proposal(evidence(revision, digest)?)
            }
            Detail::Accepted { revision, digest } if ids && e.operation == Operation::Submit => {
                Effect::Accepted(evidence(revision, digest)?)
            }
            Detail::Inspected { revision, digest } if ids => {
                Effect::Inspected(evidence(revision, digest)?)
            }
            Detail::Charge { credits }
                if matches!(e.recipient, Recipient::SimulatedDesk(_))
                    && matches!(e.scope, Scope::Order(_)) =>
            {
                Effect::Charged(credits)
            }
            Detail::Outcome(Outcome::Unknown | Outcome::Pending) => Effect::Pending,
            Detail::Outcome(_) => Effect::Closed,
            _ => Effect::Other,
        };
        Ok(Self(
            e.sequence,
            Id::for_obligation(Address::of(&serde_json::to_vec(e)?)),
            e.attempt,
            effect,
        ))
    }
}

#[derive(Default)]
pub(super) struct Builder {
    pub evidence: Vec<Provenance>,
    pub events: Vec<Event>,
    pub gaps: u64,
    pub truncated: u64,
    seen: BTreeMap<(Id, u64), Id>,
    groups: Vec<(Address, bool, Group)>,
}

impl Builder {
    fn insert(&mut self, session: Id, mark: &Mark) -> Result<bool> {
        let previous = self.seen.insert((session, mark.0), mark.1);
        ensure!(
            previous.is_none_or(|p| p == mark.1),
            "conflicting retained activity"
        );
        Ok(previous.is_none())
    }

    pub(super) fn detail(&mut self, snapshot: Snapshot, device: Id, entry: &Entry) -> Result<()> {
        let mut groups = BTreeMap::<Label, Vec<Mark>>::new();
        for e in snapshot.events {
            let session =
                Id::for_obligation(Address::of(&serde_json::to_vec(&(e.source, e.session))?));
            let mark = Mark::new(&e)?;
            if self.insert(session, &mark)? {
                groups
                    .entry(Label {
                        observed: midnight(e.time),
                        received: midnight(entry.accepted_at),
                        device,
                        recipient: e.recipient,
                        scope: e.scope,
                        session,
                    })
                    .or_default()
                    .push(mark);
                self.events.push(e);
            }
        }
        self.gaps = self.gaps.saturating_add(snapshot.gaps);
        self.truncated = self.truncated.saturating_add(snapshot.truncated);
        for (label, marks) in groups {
            self.groups
                .push((entry.receipt.body.batch, false, Group(label, marks)));
        }
        Ok(())
    }

    pub(super) fn summary(&mut self, value: Value, entry: &Entry) -> Result<()> {
        // Check the producer's arithmetic in isolation before merging it
        // with other summaries and reports that arrived past the cutoff.
        let mut prior = Self::default();
        for Group(label, marks) in value.groups {
            ensure!(
                !marks.is_empty()
                    && midnight(label.observed) == label.observed
                    && midnight(label.received) == label.received,
                "invalid daily group"
            );
            for mark in &marks {
                ensure!(
                    mark.0 > 0 && prior.insert(label.session, mark)?,
                    "repeated summary marker"
                );
            }
            prior
                .groups
                .push((entry.receipt.body.batch, true, Group(label, marks)));
        }
        ensure!(prior.days()? == value.days, "inconsistent daily totals");
        for (batch, _, Group(label, marks)) in prior.groups {
            let mut unique = Vec::new();
            for mark in marks {
                if self.insert(label.session, &mark)? {
                    unique.push(mark);
                }
            }
            if !unique.is_empty() {
                self.groups.push((batch, true, Group(label, unique)));
            }
        }
        self.gaps = self.gaps.saturating_add(value.gaps);
        self.truncated = self.truncated.saturating_add(value.truncated);
        Ok(())
    }

    pub(super) fn value(self, summary: Summary) -> Result<Value> {
        Ok(Value {
            summary,
            days: self.days()?,
            gaps: self.gaps,
            truncated: self.truncated,
            groups: self.groups.into_iter().map(|(_, _, g)| g).collect(),
        })
    }

    fn days(&self) -> Result<BTreeMap<u64, Totals>> {
        let mut days = BTreeMap::<u64, Totals>::new();
        for row in self.rows()? {
            days.entry(row.observed).or_default().add(&row.totals);
        }
        Ok(days)
    }

    pub(super) fn gaps(&self) -> u64 {
        let mut last = BTreeMap::new();
        let mut gaps = self.gaps;
        for &(session, seq) in self.seen.keys() {
            if let Some(prior) = last.insert(session, seq) {
                gaps = gaps.saturating_add(seq - prior - 1);
            }
        }
        gaps
    }

    pub(super) fn rows(&self) -> Result<Vec<Row>> {
        let mut rows = Vec::new();
        let mut accepted = BTreeSet::new();
        let mut orders = BTreeMap::new();
        let mut proposed = BTreeMap::new();
        let mut confirmed = BTreeSet::new();
        let mut open = BTreeMap::new();
        let mut closed = BTreeSet::new();
        for (batch, summarized, Group(label, marks)) in &self.groups {
            let mut row = Row {
                observed: label.observed,
                received: label.received,
                device: label.device,
                recipient: label.recipient,
                scope: label.scope,
                disclosed: BTreeSet::new(),
                totals: Totals::default(),
                batch: *batch,
                summarized: *summarized,
            };
            for &Mark(_, _, attempt, effect) in marks {
                let key = (label.session, attempt);
                match effect {
                    Effect::Action => row.totals.actions += 1,
                    Effect::Dispatch(category) => {
                        row.totals.sent += 1;
                        row.disclosed.extend(category);
                        open.insert(key, rows.len());
                    }
                    Effect::Disclose(category) => {
                        row.disclosed.insert(category);
                    }
                    Effect::Proposal(id) => {
                        proposed.insert(key, (label.scope, id));
                    }
                    Effect::Accepted(id) | Effect::Inspected(id) => {
                        if matches!(effect, Effect::Accepted(_)) && accepted.insert(id) {
                            row.totals.accepted += 1;
                        }
                        confirmed.insert((label.scope, id));
                        closed.insert(key);
                    }
                    Effect::Charged(credits) => {
                        if let Some(prior) = orders.insert((label.recipient, label.scope), credits)
                        {
                            ensure!(prior == credits, "inconsistent order amount");
                        } else {
                            row.totals.simulated_credits += u128::from(credits);
                        }
                        closed.insert(key);
                    }
                    Effect::Pending => {
                        open.entry(key).or_insert(rows.len());
                    }
                    Effect::Closed => {
                        closed.insert(key);
                    }
                    Effect::Other => {}
                }
            }
            rows.push(row);
        }
        for (key, i) in open {
            if key.1.is_some()
                && !closed.contains(&key)
                && !proposed.get(&key).is_some_and(|id| confirmed.contains(id))
            {
                rows[i].totals.unresolved += 1;
            }
        }
        Ok(rows)
    }
}
