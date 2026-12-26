//! Only the event is evidence of activity. The SDK catalog and field guides
//! describe possible exchanges, even for attempts stopped before dispatch.
use super::{
    Command, Desktop, Frame, Measurements, Selection, service,
    timeline::{bytes, elapsed},
};
use crate::desktop::{management::infrastructure::SavedPin, observe};
use std::collections::BTreeMap;
use trust_network::{
    Statement,
    activity::{
        Claim, Detail, Direction, Event, Evidence as Proof, Guest, Operation, Recipient,
        ResolutionInfo, Schema, Scope,
    },
    authorization::{self, CircuitLimit, KeyRule, LimitRequest, Resource, ServiceProfile},
    contributions, group, profiles, resolution, resources,
};

#[derive(Default)]
struct Evidence<'a> {
    pins: Vec<&'a SavedPin>,
    offers: Vec<(u64, &'a ResolutionInfo, u64)>,
    sends: Vec<&'a Event>,
    attempts: Vec<&'a Event>,
}

impl Frame {
    pub(super) fn services(
        &mut self,
        desk: Option<&Desktop>,
        current: &Selection,
        selected: Option<&Event>,
        events: &[Event],
        measures: &Measurements,
    ) {
        let pins = desk.and_then(|d| d.inspector_pins().ok());
        let recording = desk.is_none_or(|d| d.library.capture.is_some());
        let mut entries = BTreeMap::<String, Evidence>::new();
        for name in catalog() {
            entries.entry(name).or_default();
        }
        if let Some((pins, omitted)) = &pins {
            for pin in pins {
                if matches!(current.filter, super::Filter::Provider(id) if pin.provider != id) {
                    continue;
                }
                entries
                    .entry(pin.profile.clone())
                    .or_default()
                    .pins
                    .push(pin);
            }
            if *omitted > 0 {
                self.status
                    .push_str(&format!(" · {omitted} additional pins omitted"));
            }
        } else {
            self.status.push_str(" · saved pins unavailable");
        }
        for e in events {
            let matches = current.filter.matches(e, measures);
            match e.detail {
                Detail::Attempted => {
                    if matches && let Some(name) = e.profile() {
                        entries.entry(name.into()).or_default().attempts.push(e);
                    }
                    if let Some(answer) = measures
                        .get(&e.sequence)
                        .and_then(|m| m.resolution.as_ref())
                        .filter(|answer| match current.filter {
                            // The IRS answers a lookup for another provider.
                            // Its registration is evidence about the subject,
                            // never traffic to the subject.
                            super::Filter::Provider(id) => answer.subject == id,
                            _ => matches,
                        })
                    {
                        for (profile, revision) in &answer.offerings {
                            entries
                                .entry(profile.clone())
                                .or_default()
                                .offers
                                .push((e.sequence, answer, *revision));
                        }
                    }
                }
                Detail::Sent {
                    direction: Direction::Out,
                    ..
                } => {
                    if matches && let Some(name) = e.profile() {
                        entries.entry(name.into()).or_default().sends.push(e);
                    }
                }
                _ => {}
            }
        }
        self.columns = vec!["Profile", "Operations", "Pins", "Offers", "Sends"];
        self.selected = current
            .profile
            .clone()
            .or_else(|| selected?.profile().map(String::from));
        if let Some(name) = &self.selected {
            entries.entry(name.clone()).or_default();
        }
        self.details.push("Pins are local choices for this persona and network. Offers count verified registrations in matching lookups. Sends count outbound messages in this view.".into());
        self.details
            .push("Opening this catalog makes no service requests.".into());
        // Keep all definitions and pins available even after many unrelated lookups.
        let mut additional = 0;
        for (name, evidence) in entries {
            let definition = profiles::find(&name);
            let active = self.selected.as_ref() == Some(&name);
            if definition.is_none() && evidence.pins.is_empty() && !active {
                additional += 1;
                if additional > 64 {
                    continue;
                }
            }
            self.row(
                name.clone(),
                vec![
                    name.clone(),
                    definition.map_or_else(|| "Unknown".into(), |p| p.operations.len().to_string()),
                    pins.as_ref()
                        .map_or_else(|| "—".into(), |_| evidence.pins.len().to_string()),
                    if recording {
                        evidence.offers.len().to_string()
                    } else {
                        "—".into()
                    },
                    if recording {
                        evidence.sends.len().to_string()
                    } else {
                        "—".into()
                    },
                ],
                Command::Profile(name.clone()),
            );
            if let Some(row) = self.rows.last_mut() {
                for pin in &evidence.pins {
                    row.search
                        .push_str(&format!(" {} {}", pin.alias, pin.provider));
                }
                if let Some(p) = definition {
                    for op in &p.operations {
                        row.search.push(' ');
                        row.search.push_str(op.permission.name());
                    }
                }
            }
            if active {
                evidence.describe(&mut self.details, measures);
                if let Some(last) = evidence.attempts.last() {
                    self.tool("Latest attempt", Command::Select(last.sequence));
                }
                self.details.extend(profile(&name));
            }
        }
        if additional > 64 {
            self.status
                .push_str(&format!(" · {} other profiles omitted", additional - 64));
        }
    }

    pub(super) fn provenance(&mut self, e: &Event, events: &[Event], measures: &Measurements) {
        let rows = &mut self.details;
        if let Some(guest) = e.guest {
            rows.push(format!(
                "Host context · {guest:?} · release and persona selected locally"
            ));
        }
        if let Some((role, id)) = service(e.recipient) {
            rows.push(format!("Intended recipient · {role} · {id}"));
        }
        let Some(id) = e.attempt else { return };
        let Some(info) = measures.get(&id) else {
            return;
        };
        if let Some(plan) = info.delegation {
            rows.push(format!(
                "Delegated read · initiating release {}",
                plan.initiator
            ));
            rows.push(format!(
                "  Delegate release {} · through {} UTC seconds",
                plan.delegate, plan.through
            ));
        }
        if let Some(actor) = info.actor {
            rows.push(
                match e.subject {
                    Some(subject) if subject == actor => {
                        "Signed circuit introduction · same identity as selected persona"
                    }
                    Some(_) => {
                        "Signed circuit introduction · different identity from selected persona"
                    }
                    None => "Circuit identity comes from the signed introduction",
                }
                .into(),
            );
        }
        if let Some(resolution) = &info.resolution {
            rows.push(format!(
                "Verified {} · subject {} · credential revision {}",
                resolution::Resolution::SCHEMA,
                resolution.subject,
                resolution.credential_revision
            ));
            for (profile, revision) in &resolution.offerings {
                rows.push(format!(
                    "  Signed {} · {profile} · revision {revision}",
                    resolution::ServiceRegistration::SCHEMA
                ));
            }
        }
        if let Some(a) = info.assignment {
            rows.push(format!(
                "Verified IRS assignment · revision {} · IDS {}",
                a.revision, a.provider
            ));
            rows.push(format!("  Owner {} · collection {}", a.owner, a.collection));
        }
        if info.signer.is_some() {
            rows.push(
                "The client checked the record signature. Agent decisions are logged separately."
                    .into(),
            );
        }
        if e.operation == Operation::Submit && matches!(e.recipient, Recipient::Ids(_)) {
            if e.guest == Some(Guest::Notes) && info.schema.as_deref() == Some("personal/note/1") {
                rows.push("Notes supplies UTF-8 text. The host builds the signed record with its item, schema and revision.".into());
            }
            if events.iter().any(|other| {
                other.action == e.action
                    && other.attempt == Some(id)
                    && other.detail
                        == Detail::Trust {
                            claim: Claim::Record,
                            evidence: Proof::CircuitReply,
                        }
            }) {
                rows.push("IDS replied Committed with the matching revision and digest. This acknowledgement carries no signed receipt.".into());
            }
        }
        if let Detail::Trust { claim, evidence } = e.detail {
            rows.push(format!("Client verified · {claim:?} via {evidence:?}"));
        }
    }
}

impl Evidence<'_> {
    fn describe(&self, rows: &mut Vec<String>, measures: &Measurements) {
        for pin in &self.pins {
            rows.push(format!(
                "Saved pin · {}{} · {}",
                pin.alias,
                if pin.default { " (default)" } else { "" },
                pin.provider
            ));
            rows.push(format!("  Last saved check · {}", pin.last_check));
            if let Some(digest) = pin.descriptor {
                rows.push(format!("  Pinned descriptor · {digest}"));
            }
        }
        if !self.offers.is_empty() {
            rows.push(format!(
                "Verified {} · latest {} of {}",
                resolution::ServiceRegistration::SCHEMA,
                self.offers.len().min(12),
                self.offers.len()
            ));
            for (sequence, answer, revision) in self.offers.iter().rev().take(12) {
                rows.push(format!("  #{sequence} · {} · credential revision {} · registration revision {revision}",
                    answer.subject, answer.credential_revision));
            }
        }
        if !self.attempts.is_empty() {
            rows.push(format!(
                "Observed attempts · latest {} of {} · missing measurements shown as —",
                self.attempts.len().min(12),
                self.attempts.len()
            ));
            for e in self.attempts.iter().rev().take(12) {
                let info = measures.get(&e.sequence);
                let schema = info.and_then(|m| m.schema.as_deref()).unwrap_or("—");
                let result = match info {
                    Some(m) if m.verified_after.is_some() => "verified",
                    Some(m) if m.pending => "pending",
                    _ => "verification unknown",
                };
                rows.push(format!(
                    "  #{} · {:?} · schema {schema} · sent {} · received {} · {} · {result}",
                    e.sequence,
                    e.operation,
                    bytes(info.and_then(|m| m.sent_bytes)),
                    bytes(info.and_then(|m| m.received_bytes)),
                    info.map_or_else(|| "—".into(), |m| elapsed(m.elapsed))
                ));
            }
        }
        if !self.sends.is_empty() {
            rows.push(format!(
                "Observed sends · latest {} of {}",
                self.sends.len().min(12),
                self.sends.len()
            ));
            rows.extend(
                self.sends
                    .iter()
                    .rev()
                    .take(12)
                    .map(|e| format!("  #{} · {}", e.sequence, observe::describe(e))),
            );
        }
    }
}

pub(super) fn catalog() -> Vec<String> {
    let mut names: Vec<_> = profiles::PROFILES.iter().map(|p| p.name.clone()).collect();
    names.sort_unstable();
    names
}

fn resource(kind: &Resource) -> String {
    match kind {
        Resource::Service => "Service".into(),
        Resource::Id(name) => format!("{name} ID"),
        Resource::Reference(name) => format!("{name} reference"),
    }
}

fn operation(rows: &mut Vec<String>, op: &authorization::Operation) {
    rows.push(format!(
        "{:?} {} · {}",
        op.permission.pattern(),
        op.permission.name(),
        resource(&op.resource)
    ));
    for (label, schemas) in [
        ("Required", &op.requires),
        ("Optional", &op.optional),
        ("Output", &op.produces),
    ] {
        for schema in schemas {
            if op.event_schema.as_ref() != Some(schema) {
                rows.push(format!("  {label} · {schema}"));
            }
        }
    }
    if let Some(schema) = &op.event_schema {
        rows.push(format!("  Event · {schema}"));
    }
}

pub(super) fn profile(name: &str) -> Vec<String> {
    let Some(p) = profiles::find(name) else {
        return vec![format!(
            "No built-in definition for this profile · {name} · contents opaque"
        )];
    };
    let mut rows = vec![
        format!(
            "{} · built-in definition · {}",
            p.name,
            ServiceProfile::SCHEMA
        ),
        "This catalog does not check providers or current permissions.".into(),
    ];
    if matches!(name, profiles::AGENT | profiles::RUNTIME) {
        rows.push("Local operations only".into());
    }
    if (CircuitLimit {
        capabilities: vec![],
    })
    .supported(name)
    {
        rows.push(format!(
            "Circuit limit request · up to {} entries · {} bytes",
            if name == profiles::IRS {
                1
            } else {
                LimitRequest::MAX_ENTRIES
            },
            LimitRequest::MAX_BYTES
        ));
    }
    match name {
        profiles::IRS => rows.push(format!(
            "Up to {} registrations per resolution",
            resolution::MAX_SERVICES
        )),
        profiles::IDS => rows.push(format!(
            "Value limit · {} bytes · up to {} records per page",
            resources::MAX_VALUE_BYTES,
            resources::MAX_PAGE
        )),
        profiles::GROUP => rows.push(format!(
            "Roster limits · {} groups per check · {} members · {} changes per page",
            group::MAX_GROUPS,
            group::MAX_MEMBERS,
            group::MAX_PAGE
        )),
        profiles::CONTRIBUTIONS => rows.push(format!(
            "Batch limits · {} bytes · {} records · {} entries per history page",
            contributions::MAX_BATCH_BYTES,
            contributions::MAX_MEMBERS,
            contributions::MAX_PAGE
        )),
        _ => {}
    }
    for subject in &p.subjects {
        rows.push(format!("Subject form · {subject:?}"));
    }
    for r in &p.resources {
        let key = match &r.key {
            KeyRule::Service => "whole service",
            KeyRule::Guid => "GUID",
            KeyRule::Address => "address",
            KeyRule::Item => "ids/item/1",
            KeyRule::Collection => "ids/collection/1",
            KeyRule::Sha256Raw { input_schema } => &format!("sha256/raw-bytes/1 of {input_schema}"),
        };
        rows.push(format!("{} · {key}", resource(&r.resource)));
    }
    rows.push(format!("Operations · {}", p.operations.len()));
    rows.push("Field guides cover known types. Other message bodies remain opaque.".into());
    for op in &p.operations {
        operation(&mut rows, op);
        fields(&mut rows, name, op.permission.name());
    }
    rows
}

// These are type definitions, never values recovered from a message.
fn fields(rows: &mut Vec<String>, profile: &str, name: &str) {
    match (profile, name) {
        (profiles::IRS, "Resolve" | "ResolveCollection") => {
            rows.push("  Lookup · nonce, subject, optional collection".into());
            rows.push(format!(
                "  {} · request, credential, credential_revision,",
                resolution::Resolution::SCHEMA
            ));
            rows.push("    assignment, service_revision, services".into());
        }
        (profiles::IRS, "RegisterService" | "WithdrawService") => {
            rows.push(format!(
                "  Signed {} · network, subject, credential_revision, profile, methods, revision",
                resolution::ServiceRegistration::SCHEMA
            ));
        }
        (profiles::DIRECTORY, "LookupTopic" | "TopicChanged") => {
            rows.push("  Read · topic, challenge, mode".into());
            rows.push("  Signed page · request, observer, cursor, more, records".into());
        }
        (profiles::IDS, "Submit") => {
            rows.push(
                "  Submission · provider, assignment_revision, expected_revision, record".into(),
            );
            rows.push(format!(
                "  Signed {} · item, schema, revision, content, optional inline commitment",
                resources::Record::SCHEMA
            ));
            rows.push("  Reply · Committed · item, schema, revision, digest".into());
        }
        (profiles::IDS, "Read") => {
            rows.push("  Item · collection, key".into());
            rows.push("  Reply · Item · metadata, data, optional tracker_v1".into());
            rows.push("  Stored metadata · record, lookup, resolution, receipt".into());
            rows.push(format!(
                "  Signed receipt · {} · record, resolution",
                resources::Acceptance::SCHEMA
            ));
        }
        (profiles::IDS, "List") => {
            rows.push("  Query · linked_to, collection, schema, after, limit".into());
            rows.push("  Reply · Page · records, next".into());
        }
        (profiles::IDS, "ItemChanged" | "CollectionChanged") => {
            rows.push("  Changes · cursor, notices".into());
            rows.push("  Notice · item, revision, change".into())
        }
        (profiles::GROUP, "Admit" | "Remove" | "SetAccess" | "GroupChanged") => {
            rows.push("  Change · network, provider, group, actor, revision, action".into())
        }
        (profiles::GROUP, "CheckMember" | "CheckGroups") => {
            rows.push("  Check · group or groups, member".into());
            rows.push("  Eligible · one result per group".into());
        }
        (profiles::GROUP, "ListRoster") => {
            rows.push("  Request · group".into());
            rows.push("  Roster · revision, members".into());
        }
        (profiles::CHANNEL, "ReadChannel") => {
            rows.push("  Page · channel, author, optional after pin".into());
            rows.push("  Reply · stored records".into());
        }
        (profiles::CHANNEL, "ReadAttachment") => {
            rows.push("  Part · channel, event pin, offset".into());
            rows.push("  Reply · payload, offset, bytes".into());
        }
        (profiles::CHANNEL, "SourceChanged") => {
            rows.push("  Pin · author, operation, digest".into())
        }
        (profiles::CONTRIBUTIONS, "Append") => {
            rows.push(format!(
                "  Signed {} · route, grant, stream, sequence, records",
                contributions::Batch::SCHEMA
            ));
            rows.push("  Signed receipt · batch".into());
        }
        (profiles::CONTRIBUTIONS, "History") => {
            rows.push("  History · route, after, limit".into());
            rows.push("  Signed page · omitted, epoch, summaries, preview, request, head, policy, policy_revision, entries".into());
        }
        (profiles::CONTRIBUTIONS, "ReadBatches") => {
            rows.push("  Read · route, stream, after, through, limit".into());
            rows.push(
                "  Records · retired, summaries, request, schema, through, next, entries".into(),
            );
        }
        (profiles::CONTRIBUTIONS, "Appended") => {
            rows.push("  Notices · retired, request, through, more, digests".into())
        }
        (profiles::RUNTIME, "CreateText" | "ReviseText") => {
            rows.push("  Notes adapter · the editor supplies text/plain in UTF-8".into());
            rows.push(format!(
                "  The host builds a personal/note/1 value inside {}",
                resources::Record::SCHEMA
            ));
        }
        _ => {}
    }
}

fn definition(rows: &mut Vec<String>, e: &Event, profile: &str) {
    rows.push(format!("Profile · {profile} · local definition"));
    let Some(p) = profiles::find(profile) else {
        return;
    };
    let name = match (profile, e.operation, e.scope) {
        (profiles::DIRECTORY, Operation::Poll, _) => "TopicChanged".into(),
        (profiles::DIRECTORY, Operation::Snapshot, _) => "LookupTopic".into(),
        (profiles::IDS, Operation::Revoke, _) => "Withdraw".into(),
        (
            profiles::IDS,
            Operation::Snapshot | Operation::Continue | Operation::Poll,
            Scope::Item(_),
        ) => "ItemChanged".into(),
        (
            profiles::IDS,
            Operation::Snapshot | Operation::Continue | Operation::Poll,
            Scope::Collection(_),
        ) => "CollectionChanged".into(),
        _ => e
            .runtime_operation()
            .map_or_else(|| format!("{:?}", e.operation), str::to_owned),
    };
    if let Some(op) = p.operations.iter().find(|op| op.permission.name() == name) {
        operation(rows, op);
        fields(rows, profile, &name);
    } else if let Some(schema) = e.public_event_schema() {
        rows.push(format!("Event schema · {schema}"));
    } else {
        rows.push("No matching operation in this definition".into());
    }
}

pub(super) fn details(e: &Event) -> Vec<String> {
    let schema = match e.schema {
        Schema::V1 => "participant/activity/1",
    };
    let mut rows = vec![
        observe::describe(e),
        format!(
            "Event #{} · {:?} · {} UTC seconds",
            e.sequence, e.source, e.time
        ),
    ];
    if let Some(parent) = e.parent {
        rows.push(format!("Parent event #{parent}"));
    }
    if let Some(attempt) = e.attempt {
        rows.push(format!("Attempt #{attempt}"));
    }
    if let Some(state) = e.authority() {
        rows.push(format!("Authority · {state:?}"));
    }
    match e.detail {
        Detail::Permission { rule, .. } => rows.push(format!("Decision basis · {rule:?}")),
        Detail::Sent { direction, .. } => rows.push(format!("Dispatch · {direction:?}")),
        Detail::Proposed { digest, .. }
        | Detail::Accepted { digest, .. }
        | Detail::Inspected { digest, .. }
        | Detail::Exported { digest, .. } => {
            rows.push(format!("Signed revision digest · {digest}"));
        }
        Detail::ItemReadGrant { link, .. } | Detail::GrantWithdrawn { link } => {
            rows.push(format!("Grant correlation tag · {link}"));
        }
        _ => {}
    }
    rows.push(match e.scope {
        Scope::Item(id) => format!("Item reference · {id}"),
        Scope::Collection(id) => format!("Collection · {id}"),
        Scope::Order(id) => format!("Order reference · {id}"),
        scope => format!("Scope · {scope:?}"),
    });
    if let Some(release) = e.release {
        rows.push(format!("Release · {release}"));
    }
    for (what, id) in [("Network", e.network), ("Persona", e.subject)] {
        rows.push(format!(
            "{what} · {}",
            id.map_or_else(|| "unrecorded".into(), |id| id.to_string())
        ));
    }
    if let Some(peer) = e.peer {
        rows.push(format!("Peer · {peer:?}"));
    }
    if e.recipient == Recipient::Agent {
        rows.push("The signing agent keeps its own decision log.".into());
    }
    rows.push(format!("Session · {}", e.session));
    rows.push(format!("Observation schema · {schema}"));
    rows.push("Activity records omit message contents and signing credentials.".into());
    if let Some(name) = e.profile() {
        definition(&mut rows, e, name);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::super::{Filter, Inspector, Tab};
    use super::*;
    use trust_network::{
        Address, Id,
        activity::{AssignmentInfo, Capture, Category, Guest, Rule, Source},
    };

    #[test]
    fn a_verified_offer_is_neither_a_pin_nor_a_send() {
        let capture = Capture::new(Source::Desktop, 16);
        let issuer = Id::from_bytes([1; 16]);
        let subject = Id::from_bytes([2; 16]);
        let provider = Id::from_bytes([3; 16]);
        let release = Address::of(b"caller");
        let trace = capture.action_for_release(
            Some(Guest::Notes),
            Some(release),
            Operation::Save,
            Some(issuer),
            Some(subject),
        );
        trace
            .attempt(Operation::Resolve, Recipient::Irs(issuer), Scope::Persona)
            .sent(Direction::Out, Category::Identifier);
        trace.attempt(Operation::Submit, Recipient::Ids(provider), Scope::Session);
        let (snapshot, mut measures) = capture.inspect();
        let events = &snapshot.events;
        measures.get_mut(&events[1].sequence).unwrap().resolution = Some(ResolutionInfo {
            subject: provider,
            credential_revision: 7,
            offerings: vec![("extra/1".into(), 9)],
        });
        let show = |filter| {
            let mut state = Inspector::new(Tab::Network, filter);
            let mut frame = state.render(None, None, (None, None), ("home", "user"));
            state.current.profile = Some("extra/1".into());
            frame.services(None, &state.current, None, events, &measures);
            frame
        };
        let frame = show(Filter::Release(release));
        let row = frame.rows.iter().find(|r| r.key == "extra/1").unwrap();
        assert_eq!(row.cells, ["extra/1", "Unknown", "—", "1", "0"]);
        assert!(frame.details.join(" ").contains("registration revision 9"));
        assert_eq!(
            frame
                .rows
                .iter()
                .find(|r| r.key == profiles::IDS)
                .unwrap()
                .cells[4],
            "0"
        );
        let provider_view = show(Filter::Provider(provider));
        assert!(
            provider_view
                .details
                .join(" ")
                .contains("registration revision 9")
        );
        assert!(provider_view.rows.iter().all(|row| row.cells[4] == "0"));
        let hidden = show(Filter::Release(Address::of(b"other")));
        assert!(!hidden.details.join(" ").contains(&provider.to_string()));
        let submit = events.last().unwrap();
        let info = measures.get_mut(&submit.sequence).unwrap();
        info.actor = Some(provider);
        info.assignment = Some(AssignmentInfo {
            owner: subject,
            collection: subject,
            provider,
            revision: 4,
        });
        let mut panel = frame;
        panel.details.clear();
        panel.provenance(submit, events, &measures);
        let details = panel.details.join(" ");
        assert!(details.contains("Verified IRS assignment · revision 4"));
        assert!(details.contains("different identity"));
        assert!(!details.contains("Delegated read"));
        assert!(!details.contains("IDS replied"));
    }

    #[test]
    fn browse_local_profiles_without_a_provider() {
        let names = catalog();
        assert!(names.windows(2).all(|ab| ab[0] < ab[1]));
        for p in profiles::PROFILES.iter() {
            assert!(names.contains(&p.name));
            let rows = profile(&p.name).join("\n");
            for op in &p.operations {
                assert!(rows.contains(op.permission.name()));
                for schema in op.requires.iter().chain(&op.optional).chain(&op.produces) {
                    assert!(rows.contains(schema));
                }
            }
        }
        assert!(profile("ids").join("").contains("No built-in definition"));
    }

    #[test]
    fn distinguish_permissions_and_schema_guides_from_observed_data() {
        let capture = Capture::new(Source::Desktop, 8);
        let subject = Id::from_bytes([2; 16]);
        let release = Address::of(b"editor");
        let trace = capture.action_for_release(
            Some(Guest::Notes),
            Some(release),
            Operation::Save,
            None,
            Some(subject),
        );
        trace.permission(Operation::ReviseText, Scope::Session, Rule::Once, true);
        let item = Address::of(b"item");
        trace.attempt(
            Operation::Submit,
            Recipient::Ids(Id::from_bytes([3; 16])),
            Scope::Item(item),
        );
        let snapshot = capture.snapshot();
        let auth = details(&snapshot.events[1]).join("\n");
        for term in [
            "Once",
            "ReviseText",
            "text/plain",
            "personal/note/1",
            "ids/record/2",
        ] {
            assert!(auth.contains(term));
        }
        let submit = details(&snapshot.events[2]).join("\n");
        assert!(submit.contains("Command Submit"));
        assert!(submit.contains("participant/activity/1"));
        assert!(submit.contains(&item.to_string()));
        assert!(submit.contains(&subject.to_string()));
        assert!(submit.contains(&release.to_string()));
        assert!(!submit.contains("personal/note/1"));
        assert!(!submit.contains("ids/accepted/1"));
    }
}
