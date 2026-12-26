//! The host owns this buffer. Guests, including Home, have no history request.
use super::{Library, Pin, sandbox::Sandbox};
use app_runtime::admission::Operation as Effect;
use trust_network::activity::{
    Authority, Capture, Detail, Event, Guest, Operation, Outcome, Recipient, Review, Rule, Scope,
    Snapshot, Source, Trace,
};
use trust_network::{Id, Signer};

pub(super) fn session() -> Capture {
    #[cfg(feature = "test-interrupt")]
    if std::env::var_os("TN_FAIL_ACTIVITY").is_some() {
        return Capture::new(Source::Desktop, 0);
    }
    Capture::new(Source::Desktop, 512)
}

#[cfg(feature = "test-interrupt")]
pub(super) fn trial(capture: &Option<Capture>) {
    if std::env::var_os("TN_CHECK_ACTIVITY").is_some()
        && let Some(capture) = capture
        && let Ok(bytes) = capture.snapshot().encode()
    {
        eprintln!("session-activity {}", String::from_utf8_lossy(&bytes));
    }
}

pub(super) fn guest(pin: &Pin) -> Guest {
    match pin.app.as_str() {
        "Observe" => Guest::Observe,
        "Notes" => Guest::Notes,
        "Resources" => Guest::Resources,
        "Quill" => Guest::Quill,
        "Publisher" => Guest::Publisher,
        "Panels" => Guest::Panels,
        "Reader" => Guest::Reader,
        "Chat" => Guest::Chat,
        "Gazette" => Guest::Gazette,
        "Files" => Guest::Files,
        "Viewer" => Guest::Viewer,
        "Sessions" => Guest::Sessions,
        _ => Guest::Other,
    }
}

fn operation(effect: Effect) -> Operation {
    match effect {
        Effect::ListChannels => Operation::ListChannels,
        Effect::ViewChannel => Operation::ViewChannel,
        Effect::PostChannel => Operation::PostChannel,
        Effect::SaveChannelFile => Operation::SaveChannelFile,
        Effect::ReadSnapshot => Operation::ReadSnapshot,
        Effect::ReadText => Operation::ReadText,
        Effect::CreateText => Operation::CreateText,
        Effect::ReviseText => Operation::ReviseText,
        Effect::ListApplications => Operation::ListApplications,
        Effect::ReviewApplication => Operation::ReviewApplication,
        Effect::ListItems => Operation::ListItems,
        Effect::ReturnReference => Operation::ReturnReference,
    }
}

impl Library {
    pub(super) fn admission(&self, guest: &Sandbox, page: u64) {
        let mut requested = Effect::ALL
            .into_iter()
            .filter(|op| guest.requested(*op))
            .peekable();
        if self.capture.is_none() || requested.peek().is_none() {
            return;
        }
        let trace = self
            .action(Some(&guest.pin), Operation::Launch)
            .with_page(page);
        for op in requested {
            trace.authority(operation(op), Scope::Session, Authority::Requested);
            trace.authority(
                operation(op),
                Scope::Session,
                if guest.permits(op) {
                    Authority::Admitted
                } else {
                    Authority::Refused
                },
            );
        }
        trace.finish(Outcome::Acknowledged);
    }

    pub(super) fn refused(&self, guest: &Sandbox, op: Effect, page: u64) {
        let step = operation(op);
        let trace = self.action(Some(&guest.pin), step).with_page(page);
        let rule = if guest.requested(op) {
            Rule::Runtime
        } else {
            Rule::Manifest
        };
        trace.permission(step, Scope::Session, rule, false);
        trace.finish(Outcome::Refused);
    }

    pub(super) fn reset_capture(&mut self) {
        if let Some(capture) = &self.capture {
            capture.stop_note_capture();
            self.capture = Some(session());
        }
    }

    pub(super) fn activity_context(&self) -> (Option<Id>, Option<Id>) {
        let work = self.work.as_ref();
        if let Some(notes) = work.and_then(|w| w.notes.as_ref()) {
            let (network, subject) = notes.identities();
            (Some(network), Some(subject))
        } else if let Some(files) = work.and_then(|w| w.files.as_ref()) {
            (
                Some(files.network.issuer.id),
                files.signer.as_deref().map(Signer::id),
            )
        } else {
            (None, None)
        }
    }

    pub(super) fn action(&self, pin: Option<&Pin>, step: Operation) -> Trace {
        let Some(capture) = &self.capture else {
            return Trace::default();
        };
        let (network, subject) = self.activity_context();
        capture.action_for_release(
            pin.map(guest),
            pin.map(Pin::release_digest),
            step,
            network,
            subject,
        )
    }

    pub(super) fn decision(
        &self,
        instance: u64,
        pin: &Pin,
        step: Operation,
        effect: Effect,
        basis: Rule,
        allowed: bool,
    ) -> Trace {
        let trace = self.action(Some(pin), step).with_page(instance);
        trace.permission(operation(effect), Scope::Session, basis, allowed);
        if !allowed {
            trace.finish(Outcome::Refused);
        }
        trace
    }

    pub(super) fn draft(&self, pin: &Pin, page: u64) {
        self.action(Some(pin), Operation::Draft)
            .with_page(page)
            .finish(Outcome::Acknowledged);
    }

    pub(super) fn result(&self, trace: &Trace, effect: Option<Effect>, success: bool) {
        if success
            && self.work.is_some()
            && let Some(effect) = effect
        {
            trace.authority(operation(effect), Scope::Session, Authority::Exercised);
        }
        trace.finish(if self.work.is_none() {
            Outcome::Simulated
        } else if success {
            Outcome::Acknowledged
        } else {
            Outcome::Unknown
        });
    }

    // An adapter may record a child step under another subject. Scope the
    // snapshot before following action links or offering item references.
    fn local_snapshot(&self) -> Option<Snapshot> {
        let context = self.activity_context();
        let mut snapshot = self.capture.as_ref()?.snapshot();
        snapshot
            .events
            .retain(|e| e.source == Source::Desktop && (e.network, e.subject) == context);
        Some(snapshot)
    }

    pub(super) fn items(&self) -> Vec<trust_network::Address> {
        let Some(snapshot) = self.local_snapshot() else {
            return vec![];
        };
        let mut items: Vec<_> = snapshot
            .events
            .into_iter()
            .filter_map(|e| {
                if let Scope::Item(reference) = e.scope {
                    Some(reference)
                } else {
                    None
                }
            })
            .collect();
        items.sort_unstable();
        items.dedup();
        items
    }

    // Keep the event IDs in display order from this very snapshot. An
    // observation can expire between painting the summary and activation.
    pub(super) fn review_entries(&self, view: View, ids: &mut Vec<u64>) -> Vec<String> {
        let Some(snapshot) = self.local_snapshot() else {
            return vec!["Session recording is off".into()];
        };
        let mut review = Review::default();
        if review.import(&snapshot).is_err() {
            return vec!["Gap in session history".into()];
        }
        let review = review.related(|e| view.includes(e));
        let totals = review.totals(|_| true);
        let mut rows = vec![
            format!(
                "{} actions  {} attempts  {} sent  {} accepted revisions",
                totals.actions, totals.attempts, totals.sent, totals.accepted
            ),
            format!(
                "Session start {} UTC seconds  {} earlier events dropped  {} gaps",
                snapshot
                    .started
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "unknown".into()),
                snapshot.truncated,
                snapshot.gaps
            ),
            format!(
                "{} distinct recipients of observed sends",
                totals.recipients
            ),
            "Partial coverage. Agent decisions unavailable here.".into(),
        ];
        let counts = review.authority(|_| true);
        for states in [
            [
                Authority::Requested,
                Authority::Admitted,
                Authority::Exercised,
            ],
            [Authority::Refused, Authority::Expired, Authority::Withdrawn],
        ] {
            rows.push(
                states
                    .map(|state| {
                        let value = counts
                            .get(&state)
                            .map_or_else(|| "unobserved".into(), usize::to_string);
                        format!("{state:?} {value}")
                    })
                    .join("  "),
            );
        }
        if self.work.is_none() {
            rows.push("Simulation mode. Notes calls are local.".into());
        }
        if self
            .work
            .as_ref()
            .and_then(|w| w.notes.as_ref())
            .is_some_and(|n| n.pending())
        {
            rows.push("Unresolved save  dispatch uncertain until checked".into());
        }
        if totals.simulated_orders > 0 {
            rows.push(format!(
                "Simulated desk  {} decisions  {} credits",
                totals.simulated_orders, totals.simulated_credits
            ));
        }
        // Newest actions first. Keep the evidence within each action in order.
        let mut events: Vec<_> = review.events().collect();
        events.sort_by_key(|e| std::cmp::Reverse(e.action));
        if matches!(view, View::Publisher | View::Readers) {
            rows.push(match view {
                View::Publisher => "Saving and public release are separate. Who read or kept a copy is unknown.",
                _ => "Receiving text here does not tell the publisher who read it.",
            }.into());
            rows.extend(
                events
                    .iter()
                    .filter_map(|e| publication_summary(e))
                    .take(10),
            );
        }
        ids.extend(events.iter().map(|e| e.sequence));
        rows.extend(events.into_iter().map(describe));
        rows
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum View {
    Notes,
    Resources,
    Ids,
    Irs,
    Agent,
    All,
    Sessions,
    Panels,
    Readers,
    Publisher,
    Files,
    Archive,
    Directory,
    Items,
    Item(trust_network::Address),
}

impl View {
    pub(super) const MENU: [Self; 14] = [
        Self::Notes,
        Self::Resources,
        Self::Ids,
        Self::Irs,
        Self::Agent,
        Self::All,
        Self::Sessions,
        Self::Panels,
        Self::Readers,
        Self::Files,
        Self::Archive,
        Self::Directory,
        Self::Items,
        Self::Publisher,
    ];

    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Notes => "Notes",
            Self::Resources => "Resources",
            Self::Ids => "Identity data services",
            Self::Irs => "Identity resolution",
            Self::Agent => "Signing agent",
            Self::All => "All observed work",
            Self::Sessions => "Active now",
            Self::Panels => "Panels",
            Self::Readers => "Reader and Gazette",
            Self::Files => "Files and Viewer",
            Self::Archive => "Archive suppliers",
            Self::Directory => "Directory",
            Self::Items => "Items by resource reference",
            Self::Publisher => "Publisher",
            Self::Item(_) => "Item",
        }
    }

    pub(super) fn includes(self, e: &Event) -> bool {
        match self {
            Self::Notes => e.guest == Some(Guest::Notes) || e.operation == Operation::Reconcile,
            Self::Resources => e.guest == Some(Guest::Resources),
            Self::Ids => matches!(
                e.recipient,
                Recipient::Ids(_)
                    | Recipient::Group(_)
                    | Recipient::Channel(_)
                    | Recipient::Contributions(_)
            ),
            Self::Irs => matches!(e.recipient, Recipient::Irs(_)),
            Self::Agent => e.recipient == Recipient::Agent,
            Self::All | Self::Items => true,
            Self::Item(id) => e.scope == Scope::Item(id),
            Self::Sessions => matches!(
                e.operation,
                Operation::Play | Operation::StartJob | Operation::JobStatus | Operation::CancelJob
            ),
            Self::Panels => e.guest == Some(Guest::Panels),
            Self::Publisher => e.guest == Some(Guest::Publisher),
            Self::Readers => matches!(e.guest, Some(Guest::Reader | Guest::Gazette)),
            Self::Files => matches!(e.guest, Some(Guest::Files | Guest::Viewer)),
            Self::Archive => matches!(e.recipient, Recipient::Archive(_)),
            Self::Directory => matches!(e.recipient, Recipient::Directory(_)),
        }
    }
}

fn public_status(sequence: u64, revision: Option<u64>) -> String {
    match revision {
        Some(r) => format!("Verified public revision {r} at sequence {sequence}"),
        None => format!("Verified suspension at sequence {sequence}"),
    }
}

fn publication_summary(e: &Event) -> Option<String> {
    use trust_network::activity::{Category, Direction};
    let fact = match (e.operation, e.recipient, e.detail) {
        (Operation::Submit, Recipient::Ids(_), Detail::Accepted { revision, .. }) => {
            format!("IDS saved revision {revision}")
        }
        (_, Recipient::Ids(_), Detail::PublicStatus { sequence, revision }) => {
            public_status(sequence, revision)
        }
        (Operation::Release, Recipient::Ids(_), Detail::Outcome(Outcome::Unknown)) => {
            "Release unconfirmed. Check Reconcile submission.".into()
        }
        (
            Operation::DisclosePlacement,
            Recipient::Irs(_),
            Detail::Outcome(Outcome::Acknowledged),
        ) => "Server location shared".into(),
        (
            _,
            Recipient::Guest(guest),
            Detail::Access {
                direction: Direction::Out,
                category: Category::Text,
            },
        ) => format!("{guest:?} received a page of text"),
        _ => return None,
    };
    Some(format!("#{}  {fact}", e.action))
}

pub(super) fn describe(e: &Event) -> String {
    let caller = e.guest.map_or_else(|| "Host".into(), |g| format!("{g:?}"));
    let recipient = match e.recipient {
        Recipient::Local => "local".into(),
        Recipient::Agent => "tn-agent".into(),
        Recipient::Irs(id) => format!("IRS {id}"),
        Recipient::Ids(id) => format!("IDS {id}"),
        Recipient::Group(id) => format!("Group roster {id}"),
        Recipient::Channel(id) => format!("Channel operator {id}"),
        Recipient::Contributions(id) => format!("IDS contributions {id}"),
        Recipient::Guest(g) => format!("{g:?}"),
        Recipient::Collection(id) => format!("Collection {id}"),
        Recipient::Archive(id) => format!("Archive {id}"),
        Recipient::Directory(id) => format!("Directory {id}"),
        Recipient::SimulatedDesk(id) => format!("Simulated desk {id}"),
        Recipient::Output => "output".into(),
    };
    let what = match e.detail {
        Detail::Action if e.operation == Operation::Draft && e.guest == Some(Guest::Panels) => {
            "local estimate edit".into()
        }
        Detail::Action => "started".into(),
        Detail::Blocks { bytes } => format!("{bytes} verified bytes"),
        Detail::CacheHits { blocks } => format!("{blocks} local block hits"),
        Detail::Subscription { running: true } => "local subscription running".into(),
        Detail::Subscription { running: false } => "local subscription stopped".into(),
        Detail::OrderTerms {
            credits,
            ceiling,
            through,
        } => {
            format!("queued at {credits} credits, limit {ceiling}, through {through}")
        }
        Detail::Charge { credits } => format!("verified charge {credits} credits"),
        Detail::Access {
            category: trust_network::activity::Category::OrderFields,
            direction,
        } => format!("part, payer, terms and instruction IDs {direction:?}"),
        Detail::Authority(state) => format!("{state:?}"),
        Detail::Permission {
            rule: Rule::Manifest,
            allowed: false,
        } => "undeclared, refused before approval".into(),
        Detail::Permission {
            rule: Rule::Runtime,
            allowed: false,
        } => "runtime refused before approval".into(),
        Detail::Permission { rule, allowed } => match (rule, allowed) {
            (Rule::Once, true) => "allowed once",
            (Rule::SessionAllow, true) => "allowed for session",
            (Rule::RememberedAllow, true) => "remembered permission",
            (Rule::BlockOperation, false) => "blocked operation",
            (Rule::BlockProvider, false) => "blocked provider",
            (Rule::BlockRelease, false) => "blocked release",
            (_, true) => "allowed",
            (_, false) => "denied here",
        }
        .into(),
        Detail::Trust { claim, evidence } => format!("verified {claim:?} via {evidence:?}"),
        Detail::Attempted => "attempted".into(),
        Detail::Sent { category, .. } => format!("sent {category:?}"),
        Detail::Access {
            direction,
            category,
        } => format!("{category:?} {direction:?}"),
        Detail::Proposed { revision, .. } => format!("proposed revision {revision}"),
        Detail::Accepted { revision, .. } => format!("accepted revision {revision}"),
        Detail::PublicStatus { sequence, revision } => public_status(sequence, revision),
        Detail::Inspected { revision, .. } => format!("found earlier revision {revision}"),
        Detail::Exported { revision, .. } => format!("exported revision {revision}"),
        Detail::ItemReadGrant {
            reader, through, ..
        } => format!("read granted to {reader} through {through}"),
        Detail::GrantWithdrawn { .. } => "verified a withdrawal receipt".into(),
        Detail::Outcome(outcome) => format!("{outcome:?}"),
    };
    let release = match (e.detail, e.release) {
        (Detail::Action, Some(digest)) => format!("  release {:.12}", digest.to_string()),
        _ => String::new(),
    };
    format!(
        "#{} {:?}  {caller}  {:?}  {what}  {recipient}{release}",
        e.action,
        e.phase(),
        e.operation
    )
}

#[test]
fn item_links_and_related_actions_stay_inside_the_active_principal() {
    use trust_network::Address;
    let library = Library::open(None);
    let capture = library.capture.as_ref().unwrap();
    let local = Address::of(b"local");
    let elsewhere = Address::of(b"elsewhere");
    let id = Id::from_bytes([1; 16]);
    let trace = capture.action(Some(Guest::Notes), Operation::Read, None, None);
    trace.attempt(Operation::Read, Recipient::Ids(id), Scope::Item(local));
    trace
        .context(id, id)
        .attempt(Operation::Read, Recipient::Ids(id), Scope::Item(elsewhere));
    assert_eq!(library.items(), [local]);
    let mut sequences = Vec::new();
    let _ = library.review_entries(View::Notes, &mut sequences);
    assert_eq!(sequences, [1, 2]);
    sequences.clear();
    let _ = library.review_entries(View::Item(elsewhere), &mut sequences);
    assert!(sequences.is_empty());
}
