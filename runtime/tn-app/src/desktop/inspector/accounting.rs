//! Review only the active context, using the same bounded capture as Network.
//! Never open a draft, load an installation or enumerate the cache on redraw.
use super::{Command, Desktop, Filter, Frame, PageKind, Selection, Tab, service};
use crate::desktop::{Pin, Sandbox};
use app_runtime::admission::Operation as Effect;
use std::collections::{BTreeMap, BTreeSet};
use trust_network::{
    Address,
    activity::{AttemptInfo, Detail, Event, Operation, Outcome, Recipient, Rule, Scope},
};

fn includes(filter: Filter, events: &[Event], measures: &super::Measurements, pin: &Pin) -> bool {
    let release = pin.release_digest();
    match filter {
        Filter::All => true,
        Filter::Release(id) | Filter::Page(id, _) => id == release,
        _ => events
            .iter()
            .any(|e| e.release == Some(release) && filter.matches(e, measures)),
    }
}

fn origin(pin: &Pin) -> &'static str {
    if pin.is_run_once() {
        "Run once"
    } else if pin.lineage.is_some() {
        "Participant installation"
    } else {
        "Starter"
    }
}

fn draft_policy(desk: &Desktop, guest: &Sandbox) -> &'static str {
    if guest.pin.is_run_once() || guest.supports("Applications") {
        "Page only"
    } else if let Some(work) = &desk.library.work {
        if work.files.as_ref().is_some_and(|f| f.signer.is_none()) {
            "Visitor · page only"
        } else {
            "Private profile"
        }
    } else {
        "Session memory"
    }
}

impl Frame {
    pub(super) fn accounting(
        &mut self,
        desk: &Desktop,
        current: &Selection,
        events: &[Event],
        measures: &BTreeMap<u64, AttemptInfo>,
    ) {
        desk.sample_resources();
        let visible = || {
            events
                .iter()
                .filter(|e| current.filter.matches(e, measures))
        };
        let source_page = visible()
            .find(|e| Some(e.sequence) == current.sequence)
            .and_then(|e| measures.get(&e.attempt.unwrap_or(e.action)))
            .and_then(|m| m.page);
        // Worker IDs and event sequences belong to different namespaces.
        self.selected = None;
        self.columns = match current.tab {
            Tab::Overview => vec!["Application", "Page", "Status", "RSS", "Source", "Release"],
            Tab::Performance => vec![
                "Application",
                "Page",
                "Turn",
                "Controls",
                "State",
                "Last frame",
            ],
            Tab::Storage => vec!["Application", "Page", "State", "Draft policy"],
            _ => return,
        };
        match current.tab {
            Tab::Overview => {
                let (network, persona) = desk.library.activity_context();
                if let Some(id) = network {
                    self.details.push(format!("Network · {id}"));
                }
                if let Some(id) = persona {
                    self.details.push(format!("Selected persona · {id}"));
                }
                let providers: BTreeSet<_> = visible()
                    .filter(|e| matches!(e.detail, Detail::Sent { .. }))
                    .filter_map(|e| service(e.recipient).map(|(_, id)| id))
                    .collect();
                self.details.push(format!(
                    "Distinct providers with recorded sends · {}",
                    providers.len()
                ));
            }
            Tab::Storage => {
                self.drafts(desk, current.filter, events, measures);
                if desk.library.capture.is_some() {
                    self.storage_activity(visible());
                }
            }
            Tab::Performance => {
                if desk.library.capture.is_some() {
                    self.waits(visible(), measures);
                }
                self.details.push("CPU in us per release this interval. Memory per worker. Pages of the same release share CPU totals. Frame time covers foreground host composition including the sidebar. Widget builds are reported separately. Neither measures screen paint.".into());
            }
            _ => unreachable!(),
        }
        let mut seen = BTreeSet::new();
        let mut releases = BTreeSet::new();
        if let Filter::Release(id) | Filter::Page(id, _) = current.filter {
            releases.insert(id);
        }
        let mut state_bytes = 0;
        for (page, guest) in desk.workers().filter(|(page, guest)| {
            page.context == desk.context
                && page.kind != PageKind::Navigation
                && !matches!(current.filter, Filter::Page(_, id) if page.instance != id)
                && includes(current.filter, events, measures, &guest.pin)
        }) {
            let pin = &guest.pin;
            let release = pin.release_digest();
            releases.insert(release);
            let mut cells = vec![pin.display_name().into(), page.instance.to_string()];
            let state = format!("{} B", guest.state().len());
            let key = format!("page-{}", page.instance);
            if Some(page.instance) == source_page
                || matches!(current.filter, Filter::Page(_, id) if id == page.instance)
            {
                self.selected = Some(key.clone());
            }
            match current.tab {
                Tab::Overview => {
                    let status = if page.suspended {
                        "Suspended"
                    } else if guest.waiting() {
                        "Waiting"
                    } else {
                        "Running"
                    };
                    cells.extend([
                        status.into(),
                        crate::desktop::measurements::bytes(desk.page_memory(page.instance)),
                        origin(pin).into(),
                        pin.sequence.to_string(),
                    ]);
                    self.details.extend([
                        format!("{} · page {}", pin.label(), page.instance),
                        format!("Application {} · network {}", pin.subject, pin.network),
                        format!("Publisher key {}", Address::from_bytes(pin.publisher)),
                        format!("Release {release}"),
                    ]);
                    let requested = Effect::ALL
                        .into_iter()
                        .filter(|&op| guest.requested(op))
                        .map(|op| format!("{op:?}"))
                        .collect::<Vec<_>>();
                    if !requested.is_empty() {
                        self.details
                            .push(format!("Requested · {}", requested.join(", ")));
                    }
                }
                Tab::Performance => {
                    cells.extend([
                        guest.generation().to_string(),
                        guest.controls().len().to_string(),
                        state,
                        page.rendering.last_frame(),
                    ]);
                    desk.append_stats(page, guest, &mut self.details, seen.insert(release));
                    page.rendering.describe(&mut self.details);
                }
                Tab::Storage => {
                    state_bytes += guest.state().len();
                    cells.extend([state, draft_policy(desk, guest).into()]);
                    if let Some(files) = &page.files
                        && let Some((drafts, bytes, pins, sealed)) = files.local_usage()
                    {
                        self.details.push(format!(
                            "{} · page {} · file drafts {drafts} · {bytes} B",
                            pin.display_name(),
                            page.instance
                        ));
                        self.details.push(format!("Offline pins {pins} · {sealed} B of sealed payloads before deduplication"));
                    }
                }
                _ => unreachable!(),
            }
            self.row(
                key,
                cells,
                if current.route.is_some() {
                    Command::Object(Filter::Page(release, page.instance))
                } else {
                    Command::Filter(Filter::Release(release))
                },
            );
        }
        for release in releases {
            let reading = desk.measurements(release);
            self.details.push(format!("Release totals · {release}"));
            self.details.extend(match current.tab {
                Tab::Overview => reading.overview(),
                Tab::Performance => reading.performance(),
                Tab::Storage => reading.storage(),
                _ => unreachable!(),
            });
        }
        if current.tab == Tab::Storage {
            self.details.push(format!(
                "Live state · {state_bytes} B · open pages {}",
                self.rows.len()
            ));
        }
        if self.rows.is_empty() {
            self.details
                .push("No matching open application pages.".into());
        } else {
            self.details
                .push("Select a page to inspect its activity.".into());
        }
    }

    fn drafts(
        &mut self,
        desk: &Desktop,
        filter: Filter,
        events: &[Event],
        measures: &super::Measurements,
    ) {
        if let Some(work) = &desk.library.work {
            if let Some(settings) = &work.files {
                self.details.push(format!(
                    "Desktop offline cache limit · {} B",
                    settings.options.quota.unwrap_or(512 << 20)
                ));
            }
            self.details.push("Private usage · logical sizes from the latest 512 samples in this session. Memory-only drafts and remote storage are excluded from local disk.".into());
            let mut shown = 0;
            for (pin, count, bytes) in work.usage.totals() {
                if !includes(filter, events, measures, &pin)
                    || (desk.library.capture.is_none()
                        && !desk
                            .workers()
                            .any(|(page, guest)| page.context == desk.context && guest.pin == pin))
                {
                    continue;
                }
                if shown == 24 {
                    self.details
                        .push("More releases omitted. Filter by release to inspect one.".into());
                    break;
                }
                let scope = if pin.lineage.is_some() {
                    "installation entries including title hints"
                } else {
                    "starter drafts opened or saved"
                };
                self.details
                    .push(format!("{} · {scope} {count} · {bytes} B", pin.label()));
                shown += 1;
            }
            if shown == 0 {
                self.details
                    .push("No matching private draft measurements.".into());
            }
        } else {
            let mut count = 0;
            let mut bytes = 0;
            for ((context, pin, _), state) in &desk.drafts {
                if *context == desk.context && includes(filter, events, measures, pin) {
                    count += 1;
                    bytes += state.len();
                }
            }
            self.details.push(format!(
                "In-memory drafts · {count} · {bytes} B including closed pages"
            ));
        }
    }

    pub(super) fn storage_activity<'a>(&mut self, events: impl Iterator<Item = &'a Event>) {
        let (mut hits, mut verified) = (0u128, 0u128);
        let mut revisions = BTreeSet::new();
        let mut collections = BTreeSet::new();
        for e in events {
            match e.detail {
                Detail::CacheHits { blocks } => hits += u128::from(blocks),
                Detail::Blocks { bytes } => verified += u128::from(bytes),
                Detail::Accepted { revision, digest }
                    if e.operation == Operation::Submit
                        && matches!(e.recipient, Recipient::Ids(_)) =>
                {
                    revisions.insert((e.network, revision, digest));
                }
                _ => {}
            }
            if let (Recipient::Ids(provider), Scope::Collection(id), Detail::Sent { .. }) =
                (e.recipient, e.scope, e.detail)
            {
                collections.insert((id, provider));
            }
        }
        self.details.push(format!(
            "Observed · {hits} cached blocks · {verified} verified block bytes"
        ));
        self.details.push(format!(
            "Distinct accepted revisions · {} · remote usage unknown",
            revisions.len()
        ));
        if collections.len() > 12 {
            self.details.push(format!(
                "First 12 of {} observed collection and provider pairs",
                collections.len()
            ));
        }
        for (id, provider) in collections.into_iter().take(12) {
            self.details
                .push(format!("Collection {id} · IDS {provider}"));
        }
    }

    fn waits<'a>(
        &mut self,
        events: impl Iterator<Item = &'a Event>,
        measures: &BTreeMap<u64, AttemptInfo>,
    ) {
        let mut waits = Vec::new();
        let mut attempts = 0;
        for e in events.filter(|e| e.detail == Detail::Attempted) {
            let Some((role, _)) = service(e.recipient) else {
                continue;
            };
            attempts += 1;
            let Some(info) = measures.get(&e.sequence) else {
                continue;
            };
            if let (Some(sent), Some(received)) = (info.sent_after, info.received_after)
                && let Some(wait) = received.checked_sub(sent)
            {
                waits.push((wait, e.sequence, role, e.operation));
            }
        }
        self.details.push(format!(
            "Service waits · {} of {attempts} attempts measured from flush to reply",
            waits.len()
        ));
        if waits.len() > 5 {
            self.details.push("Five longest waits".into());
        }
        waits.sort_unstable_by_key(|(time, ..)| std::cmp::Reverse(*time));
        for (wait, seq, role, op) in waits.into_iter().take(5) {
            self.details.push(format!(
                "  #{seq} · {role} {op:?} · {:.2} ms",
                wait.as_secs_f64() * 1000.
            ));
        }
    }

    pub(super) fn diagnostics(
        &mut self,
        desk: &Desktop,
        current: &Selection,
        events: &[Event],
        measures: &super::Measurements,
    ) {
        let mut failures = 0;
        let mut unknown = 0;
        let mut validation = 0;
        for e in events
            .iter()
            .filter(|e| current.filter.matches(e, measures))
        {
            match e.detail {
                Detail::Permission {
                    allowed: false,
                    rule: Rule::Manifest | Rule::Runtime,
                } => validation += 1,
                Detail::Outcome(Outcome::LocalFailure | Outcome::Conflict) => failures += 1,
                Detail::Outcome(Outcome::Unknown) => unknown += 1,
                _ => {}
            }
        }
        if desk.library.capture.is_some() {
            self.details.push(format!("Validation refusals {validation} · failures or conflicts {failures} · unknown outcomes {unknown}"));
        }
        // A static runtime reason is safe here. Guest controls and output can
        // contain whole drafts, paths or other private fields.
        for (page, guest) in desk.workers() {
            if page.context == desk.context
                && page.kind != PageKind::Navigation
                && !matches!(current.filter, Filter::Page(_, id) if page.instance != id)
                && includes(current.filter, events, measures, &guest.pin)
                && let Some(reason) = guest.refusal()
            {
                self.details.push(format!(
                    "{} · page {} · last turn · {reason}",
                    guest.pin.display_name(),
                    page.instance
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::{Context, Home, sandbox};
    use std::time::Duration;
    use trust_network::{
        Id,
        activity::{Category, Direction, Guest},
        resources::{Collection, Exact},
    };

    #[test]
    fn storage_scopes_drafts_and_observations_without_rendering_values() {
        let mut desk = Desktop::new(Home::None);
        desk.graphical = true;
        let bundle = include_bytes!("../../../../../applications/fixtures/notes.tnapp");
        let pin = Pin::new(&sandbox::verify(bundle).unwrap(), [3; 32]);
        let release = pin.release_digest();
        desk.drafts.insert(
            (
                Context {
                    persona: 1,
                    ..desk.context
                },
                pin.clone(),
                None,
            ),
            vec![2; 45],
        );
        desk.drafts
            .insert((desk.context, pin, None), b"secret".to_vec());
        let capture = desk.library.capture.clone().unwrap();
        let trace = capture.action_for_release(
            Some(Guest::Notes),
            Some(release),
            Operation::Save,
            None,
            None,
        );
        trace.cache_hits(2);
        trace.delivery(Id::from_bytes([3; 16]), 40);
        capture
            .action(Some(Guest::Reader), Operation::Read, None, None)
            .cache_hits(12);
        let provider = Id::from_bytes([1; 16]);
        let collection = Collection::named(Id::from_bytes([2; 16]), "notes");
        let exact = Exact {
            item: collection.item(Address::of(b"private item")),
            schema: "personal/note/1".into(),
            revision: 1,
            digest: Address::of(b"record"),
        };
        for _ in 0..2 {
            trace
                .attempt(
                    Operation::Submit,
                    Recipient::Ids(provider),
                    Scope::item(exact.item),
                )
                .accepted(&exact);
        }
        trace
            .attempt(
                Operation::List,
                Recipient::Ids(provider),
                Scope::Collection(collection.collection),
            )
            .sent(Direction::Out, Category::Metadata);
        desk.open_inspector(Tab::Storage, Filter::Release(release));
        let details = desk.inspector_frame().unwrap().details.join("\n");
        assert!(details.contains("In-memory drafts · 1 · 6 B"));
        assert!(details.contains("2 cached blocks · 40 verified block bytes"));
        assert!(details.contains("Distinct accepted revisions · 1"));
        assert!(details.contains(&collection.collection.to_string()));
        assert!(!details.contains("secret"));
        assert!(!details.contains(&exact.item.key.to_string()));
        desk.library.capture = None;
        let off = desk.inspector_frame().unwrap();
        assert!(off.status.contains("off"));
        assert!(off.details.join(" ").contains("In-memory drafts"));
        assert!(!off.details.join(" ").contains("accepted revisions"));
    }

    #[test]
    fn storage_uses_completed_draft_operations_without_reopening_files() -> anyhow::Result<()> {
        use crate::desktop::work::Work;
        let dir = std::env::temp_dir().join(format!("tn-inspector-{}", Id::new()?));
        let work = Work::open(&dir, &dir, None, false, Default::default())?;
        let bundle = include_bytes!("../../../../../applications/fixtures/notes.tnapp");
        let declaration = sandbox::verify(bundle)?;
        let pin = Pin::new(&declaration, [4; 32]);
        let other = Pin::new(&declaration, [5; 32]);
        work.save(&pin, None, b"private text")?;
        work.save(&other, None, b"other draft")?;
        work.save(&pin.clone().run_once(), None, b"ignore me")?;
        assert_eq!(work.usage.totals().len(), 2);
        let mut desk = Desktop::new(Home::None);
        desk.graphical = true;
        desk.library.work = Some(work);
        desk.open_inspector(Tab::Storage, Filter::Release(pin.release_digest()));
        let panel = || desk.inspector_frame().unwrap().details.join("\n");
        assert!(panel().contains("starter drafts opened or saved 1 · 12 B"));
        assert!(!panel().contains("private text"));
        assert!(!panel().contains(&other.label()));
        let w = desk.library.work.as_ref().unwrap();
        w.save(&pin, None, b"changed")?;
        let before = panel();
        assert!(before.contains("starter drafts opened or saved 1 · 7 B"));
        let fresh = Work::open(&dir, &dir, None, false, Default::default())?;
        assert!(fresh.usage.totals().is_empty());
        assert_eq!(fresh.load(&pin, None)?, b"changed");
        assert_eq!(fresh.usage.totals(), [(pin.clone(), 1, 7)]);
        std::fs::remove_dir_all(&dir)?;
        assert_eq!(panel(), before);
        assert!(!dir.exists());
        desk.library.capture = None;
        let off = desk.inspector_frame().unwrap();
        assert!(!off.details.join(" ").contains(&pin.label()));
        Ok(())
    }

    #[test]
    fn waits_require_both_frames_and_console_separates_validation_from_unknown_outcomes() {
        let mut desk = Desktop::new(Home::Failed);
        desk.graphical = true;
        let capture = desk.library.capture.clone().unwrap();
        let trace = capture.action(Some(Guest::Notes), Operation::Save, None, None);
        trace.permission(Operation::CreateText, Scope::Session, Rule::Manifest, false);
        let other = capture.action(Some(Guest::Notes), Operation::Read, None, None);
        let ids = Recipient::Ids(Id::from_bytes([3; 16]));
        let attempt = other.attempt(Operation::Read, ids, Scope::Session);
        attempt.finish(Outcome::Unknown);
        other.attempt(Operation::Read, ids, Scope::Session);
        other.attempt(Operation::SignRecord, Recipient::Agent, Scope::Session);
        desk.open_inspector(Tab::Console, Filter::All);
        let mut frame = desk.inspector_frame().unwrap();
        let messages = frame.details.join("\n");
        assert!(messages.contains("Validation refusals 1"));
        assert!(messages.contains("unknown outcomes 1"));
        let (snapshot, mut measurements) = capture.inspect();
        for info in measurements.values_mut() {
            info.sent_after = Some(Duration::from_millis(3));
        }
        let first = snapshot
            .events
            .iter()
            .find(|e| e.detail == Detail::Attempted)
            .unwrap();
        measurements
            .get_mut(&first.sequence)
            .unwrap()
            .received_after = Some(Duration::from_millis(12));
        frame.waits(snapshot.events.iter(), &measurements);
        let costs = frame.details.join("\n");
        assert!(costs.contains("1 of 2 attempts"));
        assert!(costs.contains("IDS Read · 9.00 ms"));
    }
}
