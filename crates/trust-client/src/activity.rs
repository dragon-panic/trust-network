//! Local, caller-owned observations. No statement, capability or payload can
//! be submitted to an observer. A trace is never serialized with a client.
use crypto::{Address, Id};
use protocol::resources::{Exact, Item};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

mod authority;
mod inspect;
pub use inspect::{
    AssignmentInfo, AttemptInfo, DelegatedRead, DeskReceipt, DeskResult, ResolutionInfo,
};
use inspect::{Span, Timing};
mod note_capture;
pub use note_capture::NoteCapture;
use note_capture::Window;
pub mod offline;
mod review;
pub use review::{Review, Totals};

macro_rules! vocabulary {
    ($($name:ident { $($body:tt)* })*) => {$(
        #[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub enum $name { $($body)* }
    )*}
}

vocabulary! {
    Schema { #[serde(rename = "participant/activity/1")] V1 }
    Source { Cli, Desktop, Agent, SdkTrial }
    Peer { Cli, Desktop, Other }
    Guest { Notes, Observe, Resources, Quill, Publisher, Reader, Chat, Gazette, Panels, Files, Viewer, Sessions, Other }
    Recipient { Local, Agent, Irs(Id), Ids(Id), Contributions(Id), Group(Id), Channel(Id), Directory(Id), Archive(Id), Collection(Id), Output, Guest(Guest), SimulatedDesk(Id) }
    Scope { Session, Persona, Item(Address), Collection(Id), Order(Address), Unknown }
    Operation {
        ListChannels, ViewChannel, PostChannel, SaveChannelFile,
        ReadSnapshot, ReadText, CreateText, ReviseText, ListItems, ReturnReference, ListApplications, ReviewApplication,
        OpenCircuit, Render, ReturnTask, StartReadTask, StartEditTask, ActivateTask,
        SubmitAny, ItemChanged, CollectionChanged, Grant, Revoke, SetReadAccess, PublishEdition,
        Admit, Remove, SetAccess, CheckMember, CheckGroups, ListRoster, GroupChanged,
        ReviseChannel, OpenChannel, ObserveChannel, CheckChannel, StoreAttachment, Contribute, ReadChannel, ReadAttachment, SourceChanged,
        DefineLog, GrantStream, WithdrawStream, ChangePolicy, FreezeLog, SetRetention, PrepareSummary, RetireBatches, CancelReplacement, Append, History, ShareLog, UnshareLog, ReadBatches, Appended,
        AttachInspection, GetEdition, EditionPublished,
        Get, Put, Save, Reconcile, Launch, Output, Export, Cleanup, Invoke, Return, Draft,
        Resolve, ResolveCollection, ListAssignments, KeyHistory, Open, OpenLimited, Close,
        List, Describe, Read, Submit, Snapshot, Continue, Poll, Journal, StartJob, JobStatus, CancelJob,
        BrowseFiles, UnlockFiles, SelectFile, Play, FileRequest, Cache, ReceiveBlocks,
        Follow, Refresh, Historical, OpenFollow, UpdateFollow, VerifyCopy, CheckHistory,
        SaveWork, SaveEdition, DisclosePlacement, ReviewTarget, CheckPublication, ReadPublic, OpenReference,
        Observe, Release, Discover, Bundle, Quote, Fetch, ReadPart,
        Catalog, Stock, Reserve, Purchase, CancelOrder, OrderStatus,
        PrivateValue, ChangeReader, SignRecord, SignIntroduction, SignOther, SelectPersona, CheckPersona, ListKeys, AgentRequest
    }
    Direction { In, Out }
    Category { Statement, Introduction, Persona, Record, Metadata, Identifier, Text, Block, OrderFields, Receipt, UnitPrice }
    Claim { Assignment, Credential, Record, Limit, PublicStatus, Catalog, Receipt }
    Evidence { SignedResolution, OwnerSignature, Acceptance, CircuitReply, SignedObservation, SupplierSignature }
    Rule {
        HostPolicy, AgentPolicy, Confirmation, Manifest, Runtime,
        Once, SessionAllow, RememberedAllow, BlockOperation, BlockProvider, BlockRelease
    }
    Phase { Setup, Work, Cleanup }
    Authority { Requested, Admitted, Allowed, Exercised, Refused, Expired, Withdrawn }
    Outcome { Acknowledged, Refused, Unknown, LocalFailure, Stopped, Pending, Simulated, Recovered, Conflict }
    Detail {
        Action,
        Authority(Authority),
        Permission { rule: Rule, allowed: bool },
        Trust { claim: Claim, evidence: Evidence },
        Attempted,
        Sent { direction: Direction, category: Category },
        Access { direction: Direction, category: Category },
        Outcome(Outcome),
        Subscription { running: bool },
        OrderTerms { credits: u64, ceiling: u64, through: u64 },
        Charge { credits: u64 },
        Blocks { bytes: u64 },
        CacheHits { blocks: u64 },
        Proposed { revision: u64, digest: Address },
        Accepted { revision: u64, digest: Address },
        PublicStatus { sequence: u64, revision: Option<u64> },
        Inspected { revision: u64, digest: Address },
        Exported { revision: u64, digest: Address },
        ItemReadGrant { link: Address, reader: Id, through: u64 },
        GrantWithdrawn { link: Address }
    }
}

impl Scope {
    /// Link a desk receipt to its instruction without retaining the order handle.
    pub fn order(operation: Id) -> Self {
        Self::Order(Address::of(
            format!("activity/order/1/{operation}").as_bytes(),
        ))
    }

    /// Use the profile's non-transferable resource reference, never the raw item key.
    pub fn item(item: Item) -> Self {
        match item.scope() {
            Ok(protocol::authorization::Scope::Reference(_, reference)) => Self::Item(reference),
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub schema: Schema,
    pub source: Source,
    pub session: Id,
    /// The session and sequence together are the event ID.
    pub sequence: u64,
    pub time: u64,
    pub action: u64,
    pub parent: Option<u64>,
    pub attempt: Option<u64>,
    pub network: Option<Id>,
    pub subject: Option<Id>,
    pub peer: Option<Peer>,
    pub guest: Option<Guest>,
    /// Digest of the package admitted by this host, if observed.
    pub release: Option<Address>,
    pub recipient: Recipient,
    pub operation: Operation,
    pub scope: Scope,
    pub detail: Detail,
}

impl Event {
    pub fn public_event_schema(&self) -> Option<&'static str> {
        if matches!(self.recipient, Recipient::Directory(_)) && self.operation == Operation::Poll {
            return Some("directory/topic-page/1");
        }
        if matches!(self.recipient, Recipient::Channel(_))
            && self.operation == Operation::SourceChanged
        {
            return Some("tn/channel-pin/1");
        }
        if matches!(self.recipient, Recipient::Group(_))
            && self.operation == Operation::GroupChanged
        {
            return Some(<protocol::group::Change as crypto::Statement>::SCHEMA);
        }
        if matches!(self.recipient, Recipient::Contributions(_))
            && self.operation == Operation::Appended
        {
            return Some(<protocol::contributions::Notices as crypto::Statement>::SCHEMA);
        }
        (matches!(self.recipient, Recipient::Ids(_))
            && matches!(
                self.operation,
                Operation::Snapshot | Operation::Continue | Operation::Poll
            ))
        .then_some(protocol::resources::Notice::SCHEMA)
    }

    pub fn profile(&self) -> Option<&'static str> {
        match self.recipient {
            Recipient::Agent => Some(protocol::profiles::AGENT),
            Recipient::Local if self.source == Source::Agent => Some(protocol::profiles::AGENT),
            Recipient::Output | Recipient::Guest(_) => Some(protocol::profiles::RUNTIME),
            Recipient::Local if self.runtime_operation().is_some() => {
                Some(protocol::profiles::RUNTIME)
            }
            Recipient::Irs(_) => Some(protocol::profiles::IRS),
            Recipient::Ids(_) => Some(protocol::profiles::IDS),
            Recipient::Group(_) => Some(protocol::profiles::GROUP),
            Recipient::Channel(_) => Some(protocol::profiles::CHANNEL),
            Recipient::Contributions(_) => Some(protocol::profiles::CONTRIBUTIONS),
            Recipient::Directory(_) => Some(protocol::profiles::DIRECTORY),
            Recipient::Collection(_) => Some(protocol::profiles::COLLECTION),
            Recipient::Archive(_) => Some(protocol::profiles::ARCHIVE),
            _ => None,
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    pub started: Option<u64>,
    pub gaps: u64,
    pub truncated: u64,
    pub events: Vec<Event>,
}

struct Buffer {
    session: Option<Id>,
    started: Option<u64>,
    capacity: usize,
    sequence: u64,
    events: VecDeque<Event>,
    timings: BTreeMap<u64, Timing>,
    note: Option<Window>,
    gaps: u64,
    truncated: u64,
}

/// One session for a single trusted caller. Drop it on a principal change.
/// Capacity zero simulates a writer that cannot record any observations.
#[derive(Clone)]
pub struct Capture(Arc<Mutex<Buffer>>, Source);

#[derive(Clone, Copy)]
struct Context {
    release: Option<Address>,
    guest: Option<Guest>,
    network: Option<Id>,
    subject: Option<Id>,
    peer: Option<Peer>,
    operation: Operation,
    page: Option<u64>,
    delegation: Option<DelegatedRead>,
}

impl Capture {
    pub fn new(source: Source, capacity: usize) -> Self {
        let session = Id::new().ok();
        let started = types::now().ok();
        Self(
            Arc::new(Mutex::new(Buffer {
                session,
                started,
                capacity,
                sequence: 0,
                events: VecDeque::new(),
                timings: BTreeMap::new(),
                note: None,
                gaps: u64::from(session.is_none() || started.is_none()),
                truncated: 0,
            })),
            source,
        )
    }

    pub fn gap(&self) {
        if let Ok(mut b) = self.0.lock() {
            b.gaps += 1;
        }
    }

    fn record(
        &self,
        time: Option<u64>,
        context: Context,
        entry: Entry,
        detail: Detail,
    ) -> Option<u64> {
        let mut b = self.0.lock().ok()?;
        let (Some(session), Some(time)) = (b.session, time) else {
            b.gaps += 1;
            return None;
        };
        if b.capacity == 0 {
            b.gaps += 1;
            return None;
        }
        if b.events.len() == b.capacity {
            if let Some(event) = b.events.pop_front() {
                b.timings.remove(&event.sequence);
                if b.note
                    .as_ref()
                    .is_some_and(|w| w.attempt() == Some(event.sequence))
                {
                    b.note = None;
                }
            }
            b.truncated += 1;
        }
        b.sequence += 1;
        let sequence = b.sequence;
        let action = entry.action.unwrap_or(sequence);
        let attempt = if detail == Detail::Attempted {
            Some(sequence)
        } else {
            entry.attempt
        };
        if matches!(detail, Detail::Action | Detail::Attempted) {
            b.timings.insert(sequence, Timing::new(context));
        } else if matches!(detail, Detail::Outcome(_) | Detail::Accepted { .. })
            && let Some(timing) = b.timings.get_mut(&attempt.unwrap_or(action))
        {
            timing.stop();
        }
        b.events.push_back(Event {
            schema: Schema::V1,
            source: self.1,
            session,
            sequence,
            time,
            action,
            parent: entry.attempt.or(entry.action),
            attempt,
            network: context.network,
            subject: context.subject,
            guest: context.guest,
            release: context.release,
            peer: context.peer,
            operation: entry.operation,
            recipient: entry.recipient,
            scope: entry.scope,
            detail,
        });
        Some(sequence)
    }

    pub fn action(
        &self,
        guest: Option<Guest>,
        operation: Operation,
        network: Option<Id>,
        subject: Option<Id>,
    ) -> Trace {
        self.action_for_release(guest, None, operation, network, subject)
    }

    pub fn action_for_release(
        &self,
        guest: Option<Guest>,
        release: Option<Address>,
        operation: Operation,
        network: Option<Id>,
        subject: Option<Id>,
    ) -> Trace {
        let context = Context {
            guest,
            release,
            operation,
            network,
            subject,
            peer: None,
            page: None,
            delegation: None,
        };
        let action = self.record(
            types::now().ok(),
            context,
            Entry::local(operation),
            Detail::Action,
        );
        Trace(action.map(|id| (Span::start(self, id), context)))
    }

    /// Project an existing decision. No inferred guest, contact or client action.
    pub fn audit(
        &self,
        time: u64,
        peer: Option<Peer>,
        operation: Operation,
        rule: Rule,
        allowed: bool,
    ) {
        if self.1 != Source::Agent {
            self.gap();
            return;
        }
        let context = Context {
            guest: None,
            release: None,
            operation,
            network: None,
            subject: None,
            peer,
            page: None,
            delegation: None,
        };
        self.record(
            Some(time),
            context,
            Entry::local(operation),
            Detail::Permission { rule, allowed },
        );
    }

    pub fn snapshot(&self) -> Snapshot {
        match self.0.lock() {
            Ok(b) => b.snapshot(),
            Err(_) => Snapshot {
                gaps: 1,
                ..Snapshot::default()
            },
        }
    }
}

impl Buffer {
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            started: self.started,
            gaps: self.gaps,
            truncated: self.truncated,
            events: self.events.iter().cloned().collect(),
        }
    }
}

#[derive(Clone, Copy)]
struct Entry {
    action: Option<u64>,
    attempt: Option<u64>,
    operation: Operation,
    recipient: Recipient,
    scope: Scope,
}

impl Entry {
    fn local(operation: Operation) -> Self {
        Self {
            operation,
            recipient: Recipient::Local,
            scope: Scope::Session,
            action: None,
            attempt: None,
        }
    }
}

/// Pass a trace explicitly to each adapter participating in this action.
#[derive(Default, Clone)]
pub struct Trace(Option<(Arc<Span>, Context)>);

impl Trace {
    /// Locate this action in a local snapshot. Activity IDs carry no authority.
    pub fn action_id(&self) -> Option<(Id, u64)> {
        let (span, _) = self.0.as_ref()?;
        Some((span.capture.0.lock().ok()?.session?, span.sequence))
    }

    pub fn enabled(&self) -> bool {
        self.0.is_some()
    }

    pub fn context(&self, network: Id, subject: Id) -> Self {
        let mut next = self.clone();
        if let Some((_, context)) = &mut next.0 {
            context.network = Some(network);
            context.subject = Some(subject);
        }
        next
    }

    fn emit(&self, mut entry: Entry, detail: Detail) -> Option<u64> {
        let (span, context) = self.0.as_ref()?;
        entry.action = Some(span.sequence);
        span.capture
            .record(types::now().ok(), *context, entry, detail)
    }

    /// A local handoff carries no claim about a remote dispatch.
    pub fn handoff(&self, guest: Guest, category: Category) {
        if let Some((_, context)) = &self.0 {
            self.emit(
                Entry {
                    recipient: Recipient::Guest(guest),
                    ..Entry::local(context.operation)
                },
                Detail::Access {
                    direction: Direction::Out,
                    category,
                },
            );
        }
    }

    pub fn permission(&self, operation: Operation, scope: Scope, rule: Rule, allowed: bool) {
        self.emit(
            Entry {
                scope,
                ..Entry::local(operation)
            },
            Detail::Permission { rule, allowed },
        );
    }

    /// Aggregate verified traffic, including partial progress on a failed
    /// transfer. An observation of bytes does not imply another dispatch.
    pub fn delivery(&self, supplier: Id, bytes: usize) {
        if bytes > 0 {
            let entry = Entry {
                recipient: Recipient::Archive(supplier),
                ..Entry::local(Operation::ReceiveBlocks)
            };
            self.emit(
                entry,
                Detail::Blocks {
                    bytes: bytes as u64,
                },
            );
        }
    }

    pub fn cache_hits(&self, blocks: usize) {
        if blocks > 0 {
            self.emit(
                Entry::local(Operation::Cache),
                Detail::CacheHits {
                    blocks: blocks as u64,
                },
            );
        }
    }

    pub fn finish(&self, outcome: Outcome) {
        if let Some((_, context)) = &self.0 {
            self.emit(Entry::local(context.operation), Detail::Outcome(outcome));
        }
    }

    pub fn attempt(&self, operation: Operation, recipient: Recipient, scope: Scope) -> Attempt {
        let mut entry = Entry {
            recipient,
            scope,
            ..Entry::local(operation)
        };
        entry.attempt = self.emit(entry, Detail::Attempted);
        Attempt {
            trace: self.clone(),
            entry,
            span: self
                .0
                .as_ref()
                .zip(entry.attempt)
                .map(|((action, _), id)| Span::start(&action.capture, id)),
        }
    }
}

#[derive(Clone)]
pub struct Attempt {
    trace: Trace,
    entry: Entry,
    span: Option<Arc<Span>>,
}

impl Attempt {
    fn emit(&self, detail: Detail) {
        if self.entry.attempt.is_some() {
            self.trace.emit(self.entry, detail);
        }
    }

    pub fn sent(&self, direction: Direction, category: Category) {
        if let Some(span) = &self.span
            && !span.sent.swap(true, Ordering::Relaxed)
        {
            self.emit(Detail::Sent {
                direction,
                category,
            });
        }
    }
    pub fn was_sent(&self) -> bool {
        self.span
            .as_ref()
            .is_some_and(|span| span.sent.load(Ordering::Relaxed))
    }
    pub fn access(&self, direction: Direction, category: Category) {
        self.emit(Detail::Access {
            direction,
            category,
        });
    }
    pub fn trust(&self, claim: Claim, evidence: Evidence) {
        self.emit(Detail::Trust { claim, evidence });
    }
    /// The host's local delivery state. No grant, dispatch or remote stop is implied.
    pub(crate) fn subscription(&self, running: bool) {
        self.emit(Detail::Subscription { running });
    }
    /// Terms on the signed instruction written to the simulated desk's outbox.
    pub fn order_terms(&self, credits: u64, ceiling: u64, through: u64) {
        self.emit(Detail::OrderTerms {
            credits,
            ceiling,
            through,
        });
    }
    /// Only a verified receipt establishes the amount. A quote or outbox write cannot.
    pub fn charge(&self, credits: u64) {
        self.emit(Detail::Charge { credits });
    }
    pub fn finish(&self, outcome: Outcome) {
        self.emit(Detail::Outcome(outcome));
    }
    pub fn blocks(&self, bytes: u64) {
        self.emit(Detail::Blocks { bytes });
    }

    /// Record only the signed revision written to a new local file.
    pub fn exported(&self, revision: u64, digest: Address) {
        self.emit(Detail::Exported { revision, digest });
    }

    // A correlation tag is neither the grant handle nor a signed statement.
    fn grant_link(reference: Address) -> Address {
        Address::of(format!("activity/grant/1/{reference}").as_bytes())
    }

    pub(crate) fn item_read_grant(&self, reference: Address, reader: Id, through: u64) {
        self.emit(Detail::ItemReadGrant {
            link: Self::grant_link(reference),
            reader,
            through,
        });
    }

    pub(crate) fn withdrawn(&self, reference: Address) {
        self.emit(Detail::GrantWithdrawn {
            link: Self::grant_link(reference),
        });
    }

    pub fn proposed(&self, exact: &Exact) {
        self.emit(Detail::Proposed {
            revision: exact.revision,
            digest: exact.digest,
        });
    }
    pub fn accepted(&self, exact: &Exact) {
        self.emit(Detail::Accepted {
            revision: exact.revision,
            digest: exact.digest,
        });
    }
    pub(crate) fn public_status(&self, sequence: u64, revision: Option<u64>) {
        self.emit(Detail::PublicStatus { sequence, revision });
    }
    pub fn inspected(&self, exact: &Exact) {
        self.emit(Detail::Inspected {
            revision: exact.revision,
            digest: exact.digest,
        });
    }
}
