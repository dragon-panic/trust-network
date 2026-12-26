//! Offline trust review. Keep hypothetical disclosures outside the capture.
//! A check's timestamp belongs to the observer, not the original statement.
mod controls;
pub(super) use controls::{control, examples};

use super::Library;
use app_runtime::admission::Operation as Effect;
use trust_network::activity::{
    AttemptInfo, Authority, Category, Claim, Detail, Direction, Event, Evidence, Operation,
    Outcome, Recipient, Scope,
};

const PHOTOS: &[&str] = &[
    "Photo fixtures only. Both examples concern Bridge v1.",
    "Fixture  Encrypted storage at River Archive",
    "  Confidentiality / local host, 2 days ago",
    "  Sealed before sending. Only the owner received the key.",
    "  River sees size and timing. Other disclosures unknown.",
    "  Integrity / local reader, 1 hour ago",
    "  Checked restored bytes against the owner's pinned digest.",
    "  Availability / River promise, 2 days ago",
    "  Store for one year. Retrieval also needs the owner's key.",
    "  Deletion / unknown after the term, including backups.",
    "Fixture  Readable copy for restoration at River",
    "  Confidentiality / local host, 3 hours ago",
    "  Sent the original. River can read the photo and metadata.",
    "  Attestation / Valley Lab, 30 days ago",
    "  Reviewed processor v3. Version running at River unknown.",
    "  Integrity / local reader, 1 hour ago",
    "  Checked River's signature on the result. Edits unverified.",
    "  Availability / River promise, 3 hours ago",
    "  Result available for 7 days. Later retrieval unknown.",
    "  Deletion / River promise, 3 hours ago",
    "  Delete working copy within 24 hours. Backups unknown.",
    "  Host sent Request Deletion 2 hours ago. Awaiting reply.",
    "  Host timed out. No reply. Deletion unknown.",
    "  Recovered River's signed statement 1 hour ago",
    "  \"I deleted my working copy\"",
    "  Other copies unknown. The separate promise remains.",
];

/// Accept the same filtered snapshot and measurements as the timeline.
/// A second capture here could revive cleared rows or include another persona.
pub(super) fn rows(
    library: &Library,
    events: &[Event],
    measures: &std::collections::BTreeMap<u64, AttemptInfo>,
) -> Vec<String> {
    let mut rows = Vec::new();
    if library.capture.is_some() {
        if library.work.is_none() {
            rows.push("Simulation mode. Notes calls stay local.".into());
        }
        rows.push("Age since local observation. Original issue dates unknown.".into());
        let now = std::time::UNIX_EPOCH.elapsed().ok().map(|t| t.as_secs());
        let start = rows.len();
        let mut ordered: Vec<_> = events.iter().collect();
        ordered.sort_by_key(|e| std::cmp::Reverse(e.action));
        for event in ordered {
            // Keep room for the examples and selectable evidence in narrow
            // text displays, even after a full session of checked records.
            if rows.len() >= 512 {
                rows.push(
                    "Older summaries omitted. Use All activity to review earlier actions.".into(),
                );
                break;
            }
            let info = event.attempt.and_then(|id| measures.get(&id));
            observation(&mut rows, event, now, info);
        }
        if rows.len() == start {
            rows.push("No matching checks recorded.".into());
        }
    } else {
        rows.push("Session recording is off.".into());
    }
    controls::compare(&mut rows);
    rows.extend(PHOTOS.iter().copied().map(String::from));
    rows.push("End of examples. These are fixtures, outside session history.".into());
    rows
}

fn observation(rows: &mut Vec<String>, e: &Event, now: Option<u64>, info: Option<&AttemptInfo>) {
    let mut describe = |result: String| {
        let caller = e.guest.map_or_else(|| "Host".into(), |g| format!("{g:?}"));
        let age = now
            .and_then(|t| t.checked_sub(e.time))
            .map_or_else(|| "age unknown".into(), |s| format!("{s}s ago"));
        rows.push(format!("#{} {caller}  {:?}  {age}", e.action, e.operation));
        rows.push(format!("  {result}"));
    };
    match e.detail {
        Detail::Permission { rule, allowed } => {
            let decision = if allowed { "allowed" } else { "refused" };
            describe(format!("Local {rule:?}  {decision}"));
            if let Some(release) = e.release {
                rows.push(format!("Release {release}"));
            }
        }
        Detail::Authority(Authority::Exercised) if e.recipient == Recipient::Local => {
            let effect = match e.operation {
                Operation::ReadSnapshot => Effect::ReadSnapshot,
                Operation::ReadText => Effect::ReadText,
                Operation::CreateText => Effect::CreateText,
                Operation::ReviseText => Effect::ReviseText,
                Operation::ListItems => Effect::ListItems,
                Operation::ReturnReference => Effect::ReturnReference,
                _ => return,
            };
            describe("Local host exercised the declared operation".into());
            control(effect).rows(rows);
        }
        Detail::Trust { claim, evidence } => {
            describe(format!("Checked {claim:?} via {evidence:?}"));
            rows.push(format!(
                "  Issuer  {}",
                issuer(claim, evidence, e.recipient, info)
            ));
        }
        Detail::Blocks { bytes } => {
            describe(format!(
                "Local check  {bytes} verified bytes, possibly partial"
            ));
        }
        Detail::Sent {
            direction: Direction::Out,
            category: Category::Record,
        } if e.operation == Operation::Submit => describe("Sent a record".into()),
        Detail::Outcome(Outcome::Unknown) if e.operation == Operation::Submit => {
            describe("Submission outcome unknown".into());
        }
        Detail::Accepted { revision, digest }
            if e.operation == Operation::Submit && matches!(e.recipient, Recipient::Ids(_)) =>
        {
            describe(format!("IDS acknowledged revision {revision}"));
            rows.push(format!("  {digest}"));
        }
        Detail::Inspected { revision, digest } => {
            describe(format!("Checked earlier revision {revision}"));
            rows.push(format!("  {digest}"));
        }
        _ => return,
    }
    rows.push(match e.scope {
        Scope::Item(id) => format!("  Item {id}"),
        Scope::Order(id) => format!("  Order {id}"),
        Scope::Collection(id) => format!("  Collection {id}"),
        scope => format!("  Scope  {scope:?}"),
    });
    if e.recipient != Recipient::Local {
        rows.push(format!("  Endpoint  {}", endpoint(e.recipient)));
    }
}

fn endpoint(recipient: Recipient) -> String {
    match recipient {
        Recipient::Irs(id) => format!("IRS {id}"),
        Recipient::Ids(id) => format!("IDS {id}"),
        Recipient::Group(id) => format!("Group roster {id}"),
        Recipient::Channel(id) => format!("Channel operator {id}"),
        Recipient::Contributions(id) => format!("IDS contributions {id}"),
        Recipient::Directory(id) => format!("Directory {id}"),
        Recipient::Collection(id) => format!("Collection {id}"),
        Recipient::Archive(id) => format!("Archive {id}"),
        Recipient::SimulatedDesk(id) => format!("Simulated desk {id}"),
        local => format!("{local:?}"),
    }
}

// A mirror can relay another party's statement. A previous IDS can
// have accepted a record now read from a new provider after a handoff.
fn issuer(
    claim: Claim,
    evidence: Evidence,
    recipient: Recipient,
    info: Option<&AttemptInfo>,
) -> String {
    match (evidence, recipient) {
        (Evidence::SignedResolution | Evidence::SignedObservation, Recipient::Irs(_))
        | (Evidence::SignedObservation, Recipient::Ids(_))
        | (Evidence::SupplierSignature, Recipient::SimulatedDesk(_))
        | (Evidence::CircuitReply, _) => endpoint(recipient),
        (Evidence::SignedObservation, _) if claim == Claim::PublicStatus => {
            "Assigned IDS, ID unavailable".into()
        }
        (Evidence::SignedObservation | Evidence::SignedResolution, _) => {
            "IRS, ID unavailable".into()
        }
        (Evidence::OwnerSignature, _) => info.and_then(|m| m.signer).map_or_else(
            || "Record owner, ID unavailable".into(),
            |id| format!("Record signer {id}"),
        ),
        (Evidence::Acceptance, _) => info.and_then(|m| m.acceptor).map_or_else(
            || "Accepting IDS, ID unavailable".into(),
            |id| format!("Accepting IDS {id}"),
        ),
        (Evidence::SupplierSignature, _) => "Supplier, ID unavailable".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_network::{
        Address, Id,
        activity::{Capture, Guest, Rule, Source},
    };

    #[test]
    fn distinguish_observer_contact_and_original_issuer() -> anyhow::Result<()> {
        let irs = Id::new()?;
        let ids = Id::new()?;
        let mirror = Id::new()?;
        let item = Address::of(b"Friday");
        let capture = Capture::new(Source::Desktop, 32);
        let trace = capture.action(Some(Guest::Notes), Operation::Read, Some(irs), None);
        trace
            .attempt(
                Operation::ResolveCollection,
                Recipient::Irs(irs),
                Scope::Collection(Id::new()?),
            )
            .trust(Claim::Assignment, Evidence::SignedResolution);
        let read = trace.attempt(Operation::Read, Recipient::Ids(ids), Scope::Item(item));
        read.trust(Claim::Record, Evidence::OwnerSignature);
        read.trust(Claim::Record, Evidence::Acceptance);
        let proof = capture.action(Some(Guest::Reader), Operation::Refresh, Some(irs), None);
        proof
            .attempt(
                Operation::Discover,
                Recipient::Directory(mirror),
                Scope::Item(item),
            )
            .trust(Claim::PublicStatus, Evidence::SignedObservation);

        let mut view = Vec::new();
        for mut event in capture.snapshot().events {
            event.time = if event.operation == Operation::Discover {
                11
            } else {
                3
            };
            observation(&mut view, &event, Some(10), None);
        }
        let view = view.join("\n");
        assert!(view.contains(&format!("Issuer  IRS {irs}")));
        assert!(view.contains("ResolveCollection  7s ago"));
        assert!(view.contains("Discover  age unknown"));
        assert!(view.contains(&format!("Endpoint  Directory {mirror}")));
        assert!(view.contains(&format!("Item {item}")));
        assert!(view.contains("Issuer  Record owner, ID unavailable"));
        assert!(view.contains("Issuer  Accepting IDS, ID unavailable"));
        assert!(!view.contains(&format!("Issuer  IDS {ids}")));
        assert!(!view.contains(&format!("Issuer  Directory {mirror}")));
        Ok(())
    }

    #[test]
    fn all_allowed_never_promotes_a_send_or_label_to_a_checked_edit() -> anyhow::Result<()> {
        let mut library = Library::open(None);
        let capture = Capture::new(Source::Desktop, 64);
        library.capture = Some(capture.clone());
        let trace = capture.action(Some(Guest::Notes), Operation::Save, None, None);
        for op in [
            Operation::ReadText,
            Operation::CreateText,
            Operation::ReviseText,
            Operation::ListItems,
            Operation::ReturnReference,
        ] {
            trace.permission(op, Scope::Session, Rule::HostPolicy, true);
        }
        let attempt = trace.attempt(
            Operation::Submit,
            Recipient::Ids(Id::new()?),
            Scope::Unknown,
        );
        attempt.sent(Direction::Out, Category::Record);
        attempt.finish(Outcome::Unknown);
        let session = || {
            rows(&library, &capture.snapshot().events, &Default::default())
                .into_iter()
                .take_while(|s| !s.starts_with("Control examples"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let pending = session();
        assert_eq!(pending.matches("HostPolicy  allowed").count(), 5);
        assert!(pending.contains("Sent a record"));
        assert!(pending.contains("Submission outcome unknown"));
        assert!(!pending.contains("Host checks"));
        assert!(!pending.contains("acknowledged"));
        capture
            .action(Some(Guest::Notes), Operation::Save, None, None)
            .authority(Operation::ReviseText, Scope::Session, Authority::Exercised);
        let actual = session();
        assert!(actual.contains("Host checks"));
        assert!(actual.contains("assigned IDS can read it"));
        assert!(!actual.contains("seals for"));
        Ok(())
    }

    #[test]
    fn both_views_identify_examples_without_adding_activity() {
        let library = Library::open(None);
        let snapshot = || library.capture.as_ref().unwrap().snapshot();
        let before = snapshot();
        let review = rows(&library, &before.events, &Default::default());
        assert_eq!(before, snapshot());
        let report = examples();
        assert_eq!(report["fixture"], true);
        let cases = report["all_allowed"].as_array().unwrap();
        assert_eq!(cases.len(), 4);
        for case in cases {
            let history = case["history"].as_str().unwrap();
            assert!(review.iter().any(|line| line.ends_with(history)));
            for value in case["declaration"].as_object().unwrap().values() {
                assert!(
                    review
                        .iter()
                        .any(|line| line.ends_with(value.as_str().unwrap()))
                );
            }
        }
        assert_eq!(cases[3]["history"], "Sent an opaque instruction to River");
        let deletion = [
            "Deletion / River promise",
            "Awaiting reply",
            "Deletion unknown",
            "Recovered River's signed statement",
            "I deleted my working copy",
            "Other copies unknown",
        ];
        let mut lines = review.iter();
        for stage in deletion {
            assert!(lines.any(|line| line.contains(stage)));
        }
        assert_eq!(
            review
                .iter()
                .filter(|s| s.contains("Confidentiality"))
                .count(),
            2
        );
        assert!(review.iter().all(|s| s.len() <= 72));
        let off = rows(&Library::default(), &[], &Default::default());
        assert!(off.iter().any(|line| line.contains("recording is off")));
        assert!(off.iter().any(|line| line.contains("Photo fixtures only")));
    }
}
