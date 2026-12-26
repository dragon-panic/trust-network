//! Ephemeral details live and expire with the initiating event. They never
//! enter the serialized activity report or any evidence sent to a provider.
use super::*;
use protocol::resolution::{Assignment, Resolution};
use std::time::{Duration, Instant};

/// Local projection of an IRS-verified collection placement. Never retain
/// an access point, credential, assignment body or reusable reference here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssignmentInfo {
    pub owner: Id,
    pub collection: Id,
    pub provider: Id,
    pub revision: u64,
}

impl AssignmentInfo {
    fn new(owner: Id, assignment: &Assignment) -> Self {
        Self {
            owner,
            collection: assignment.collection,
            provider: assignment.locator.ids.id,
            revision: assignment.revision,
        }
    }
}

/// Only after the challenge, network signature and each registration check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolutionInfo {
    pub subject: Id,
    pub credential_revision: u64,
    /// Versioned profiles and registration revisions, without route data.
    pub offerings: Vec<(String, u64)>,
}

/// The host-bound release that was delegated this read. No task handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelegatedRead {
    pub initiator: Address,
    pub delegate: Address,
    pub through: u64,
}

/// A checked result at the simulated parts desk. Never keep a receipt,
/// a hold ID or the original signed instruction in the inspector.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeskResult {
    Stock,
    Reserved,
    Cancelled,
    Purchased,
    Expired,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeskReceipt {
    pub result: DeskResult,
    pub price: u64,
    pub ceiling: u64,
    pub charged: u64,
    pub through: u64,
}

/// One action or attempt. Durations are monotonic offsets from its own start.
/// A missing measurement is unknown. Sizes include each circuit frame's
/// four-byte length prefix and exclude lower-layer overhead.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AttemptInfo {
    pub desk_receipt: Option<DeskReceipt>,
    pub page: Option<u64>,
    /// The release and page that received a local invocation or return.
    /// No resource handle or contents are retained.
    pub recipient_page: Option<(Address, u64)>,
    pub delegation: Option<DelegatedRead>,
    pub assignment: Option<AssignmentInfo>,
    pub resolution: Option<ResolutionInfo>,
    /// Last 16 local text handoffs, indexed by observation sequence.
    pub delivered_text: VecDeque<(u64, usize)>,
    /// A poll alone never counts as a successful notice delivery.
    pub delivered_notices: u64,
    /// Last 16 notices handed to the local subscriber, without cursors.
    pub recent_notices: VecDeque<(Scope, u64, Duration)>,
    /// Issuer of the signed introduction for this circuit.
    pub actor: Option<Id>,
    pub elapsed: Duration,
    /// The local caller still holds the operation open.
    pub pending: bool,
    pub sent_bytes: Option<usize>,
    pub received_bytes: Option<usize>,
    pub sent_after: Option<Duration>,
    pub received_after: Option<Duration>,
    /// Reply checked against the request, including any required evidence.
    pub verified_after: Option<Duration>,
    /// Schema and issuer of a checked record, including a proposed write.
    pub schema: Option<String>,
    pub signer: Option<Id>,
    /// Issuer of a checked IDS receipt, which may predate a provider switch.
    pub acceptor: Option<Id>,
}

pub(super) struct Timing {
    start: Instant,
    info: AttemptInfo,
}

impl Timing {
    pub(super) fn new(context: Context) -> Self {
        Self {
            start: Instant::now(),
            info: AttemptInfo {
                page: context.page,
                delegation: context.delegation,
                pending: true,
                ..Default::default()
            },
        }
    }

    pub(super) fn stop(&mut self) {
        if self.info.pending {
            self.info.elapsed = self.start.elapsed();
            self.info.pending = false;
        }
    }

    fn at(&self, now: Instant) -> AttemptInfo {
        let mut info = self.info.clone();
        if info.pending {
            info.elapsed = now.saturating_duration_since(self.start);
        }
        info
    }
}

impl Capture {
    /// Read the same cut of the session and its private measurements. Look up
    /// an attempt by Event::attempt or its enclosing action by Event::action.
    pub fn inspect(&self) -> (Snapshot, BTreeMap<u64, AttemptInfo>) {
        let Ok(buffer) = self.0.lock() else {
            return (
                Snapshot {
                    gaps: 1,
                    ..Snapshot::default()
                },
                BTreeMap::new(),
            );
        };
        let now = Instant::now();
        let details = buffer
            .timings
            .iter()
            .map(|(&id, t)| (id, t.at(now)))
            .collect();
        (buffer.snapshot(), details)
    }
}

/// Clones share the same interval. Dropping the last handle ends a local wait
/// even if the adapter had no outcome to report.
pub(super) struct Span {
    pub(super) capture: Capture,
    pub(super) sequence: u64,
    pub(super) sent: AtomicBool,
}

impl Span {
    pub(super) fn start(capture: &Capture, sequence: u64) -> Arc<Self> {
        Arc::new(Self {
            capture: capture.clone(),
            sequence,
            sent: AtomicBool::new(false),
        })
    }

    fn update(&self, change: impl FnOnce(&mut Timing)) {
        if let Ok(mut buffer) = self.capture.0.lock()
            && let Some(timing) = buffer.timings.get_mut(&self.sequence)
            && timing.info.pending
        {
            change(timing);
        }
    }
}

impl Drop for Span {
    fn drop(&mut self) {
        self.update(Timing::stop);
    }
}

impl Trace {
    pub(crate) fn delegated_read(&self, plan: &crate::launch::delegation::Plan) -> Self {
        let mut child = self.clone();
        if let Some((_, context)) = &mut child.0 {
            context.delegation = Some(DelegatedRead {
                initiator: plan.initiator.release,
                delegate: plan.recipient.release,
                through: plan.through,
            });
        }
        child
    }

    /// A local task handoff after the recipient accepted its input.
    pub fn delivered_task(&self, guest: Guest, release: Address, page: u64, reference: bool) {
        if let Some((span, _)) = &self.0 {
            span.update(|t| t.info.recipient_page = Some((release, page)));
            self.handoff(
                guest,
                if reference {
                    Category::Identifier
                } else {
                    Category::Metadata
                },
            );
        }
    }

    /// Record the local text byte count only after the worker accepted it.
    pub fn delivered_text(&self, guest: Guest, bytes: usize) {
        let Some((span, context)) = &self.0 else {
            return;
        };
        if let Some(id) = self.emit(
            Entry {
                recipient: Recipient::Guest(guest),
                ..Entry::local(context.operation)
            },
            Detail::Access {
                direction: Direction::Out,
                category: Category::Text,
            },
        ) {
            span.update(|t| {
                let recent = &mut t.info.delivered_text;
                if recent.len() == 16 {
                    recent.pop_front();
                }
                recent.push_back((id, bytes));
            });
        }
    }

    /// Bind a fresh action to a page before sharing its trace with adapters.
    pub fn with_page(mut self, page: u64) -> Self {
        if let Some((span, context)) = &mut self.0
            && Arc::get_mut(span).is_some()
            && context.page.is_none()
        {
            span.update(|timing| {
                timing.info.page = Some(page);
                context.page = Some(page);
            });
        }
        self
    }
}

impl Attempt {
    pub fn checked_desk_receipt(&self, receipt: DeskReceipt) {
        if let Some(span) = &self.span {
            span.update(|t| t.info.desk_receipt = Some(receipt));
        }
    }

    pub(crate) fn resolved(&self, answer: &Resolution) {
        if let Some(span) = &self.span {
            span.update(|t| {
                let subject = answer.credential.id;
                t.info.assignment = answer
                    .assignment
                    .as_ref()
                    .map(|a| AssignmentInfo::new(subject, a));
                t.info.resolution = Some(ResolutionInfo {
                    subject,
                    credential_revision: answer.credential_revision,
                    offerings: answer
                        .services
                        .iter()
                        .map(|s| (s.body.profile.clone(), s.body.revision))
                        .collect(),
                });
            });
        }
    }

    pub(crate) fn routed(&self, owner: Id, assignment: &Assignment) {
        if let Some(span) = &self.span {
            span.update(|t| t.info.assignment = Some(AssignmentInfo::new(owner, assignment)));
        }
    }

    pub(crate) fn delivered_notices(&self, batch: &protocol::resources::Changes) {
        if let Some(span) = &self.span {
            span.update(|t| {
                let at = t.start.elapsed();
                let recent = &mut t.info.recent_notices;
                t.info.delivered_notices = t
                    .info
                    .delivered_notices
                    .saturating_add(batch.notices.len() as u64);
                for n in batch.notices.iter().rev().take(16).rev() {
                    if recent.len() == 16 {
                        recent.pop_front();
                    }
                    recent.push_back((Scope::item(n.item), n.revision, at));
                }
            });
        }
    }

    pub(crate) fn circuit_actor(&self, actor: Id) {
        if let Some(span) = &self.span {
            span.update(|t| t.info.actor = Some(actor));
        }
    }

    pub(crate) fn sent_frame(&self, bytes: usize, category: Category) {
        if let Some(span) = &self.span {
            span.update(|t| {
                t.info.sent_after = Some(t.start.elapsed());
                t.info.sent_bytes = Some(bytes);
            });
        }
        self.sent(Direction::Out, category);
    }

    pub(crate) fn received_frame(&self, bytes: usize) {
        if let Some(span) = &self.span {
            span.update(|t| {
                t.info.received_after = Some(t.start.elapsed());
                t.info.received_bytes = Some(bytes);
            });
        }
    }

    pub(crate) fn verified(&self) {
        if let Some(span) = &self.span {
            span.update(|t| t.info.verified_after = Some(t.start.elapsed()));
        }
    }

    pub(crate) fn checked_record(&self, exact: &Exact, signer: Id, acceptor: Option<Id>) {
        if let Some(span) = &self.span {
            span.update(|t| {
                t.info.schema = Some(exact.schema.clone());
                t.info.signer = Some(signer);
                t.info.acceptor = acceptor;
            });
        }
    }
}

#[cfg(test)]
mod tests;
