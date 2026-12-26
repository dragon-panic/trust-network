//! Trusted, read-only panels. No directory lookup, provider refresh, agent
//! request or return of preferences or session observations to a manager.
use super::Desktop;
use crate::desktop::{files::Settings, networks};
use rustix::fs::{Mode, OFlags, openat};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read},
    path::Path,
};
use trust_network::{
    Address, Credential, Id, Signer,
    activity::{AttemptInfo, Detail, Direction, Event, Guest, Outcome, Recipient},
    profiles, resources,
};

const MAX_ROWS: usize = 64;
const MAX_PINS: usize = 12;
const MAX_PREFS: u64 = 256 * 1024;

// Read only the service fields of tn's preferences. The serialized order
// of a pin determines the filename of its last explicit verification.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ServicePin {
    credential: Credential,
    profile: String,
    descriptor: Option<Address>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Choices {
    services: BTreeMap<String, ServicePin>,
    service_defaults: BTreeMap<String, String>,
}

fn child(dir: &File, name: &str, flags: OFlags) -> io::Result<File> {
    let flags = flags
        | OFlags::RDONLY
        | OFlags::CLOEXEC
        | OFlags::NOFOLLOW
        | OFlags::NONBLOCK
        | OFlags::NOCTTY;
    Ok(File::from(openat(dir, name, flags, Mode::empty())?))
}

fn read(dir: &File, name: &str, limit: u64) -> io::Result<Vec<u8>> {
    let file = child(dir, name, OFlags::empty())?;
    let info = file.metadata()?;
    if !info.is_file() || info.len() > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

fn choices(home: &Path, subject: Id, issuer: Credential) -> io::Result<(Choices, Option<File>)> {
    // Same full context key as tn/src/local.rs Pin::directory. Never consult
    // the CLI's active context, another persona or a name-based fallback.
    let hash = Address::of(&serde_json::to_vec(&(subject, issuer))?);
    let home = rustix::fs::open(
        home,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC | OFlags::NOFOLLOW,
        Mode::empty(),
    )?;
    let contexts = child(&File::from(home), "contexts", OFlags::DIRECTORY)?;
    let dir = child(&contexts, &hash.to_string(), OFlags::DIRECTORY)?;
    let prefs: Choices = serde_json::from_slice(&read(&dir, "preferences", MAX_PREFS)?)?;
    if prefs
        .services
        .iter()
        .any(|(name, pin)| !networks::valid_name(name) || !resources::versioned(&pin.profile))
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok((prefs, child(&dir, "service-checks", OFlags::DIRECTORY).ok()))
}

fn last_check(checks: Option<&File>, pin: &ServicePin) -> &'static str {
    let status = checks.and_then(|dir| {
        let hash = Address::of(&serde_json::to_vec(pin).ok()?);
        read(dir, &hash.to_string(), 32).ok()
    });
    match status.as_deref() {
        Some(b"\"verified\"") => "verified",
        Some(b"\"unavailable\"") => "unavailable",
        _ => "unknown",
    }
}

/// The inspector can compare provider IDs and prior checks, without taking
/// credentials, route information or the rest of the preferences with it.
pub(in crate::desktop) struct SavedPin {
    pub alias: String,
    pub profile: String,
    pub provider: Id,
    pub default: bool,
    pub descriptor: Option<Address>,
    pub last_check: &'static str,
}

fn project_pins(prefs: &Choices, checks: Option<&File>) -> (Vec<SavedPin>, usize) {
    let pins = prefs
        .services
        .iter()
        .take(MAX_PINS)
        .map(|(alias, pin)| SavedPin {
            alias: alias.clone(),
            profile: pin.profile.clone(),
            provider: pin.credential.id,
            default: prefs.service_defaults.get(&pin.profile) == Some(alias),
            descriptor: pin.descriptor,
            last_check: last_check(checks, pin),
        })
        .collect();
    (pins, prefs.services.len().saturating_sub(MAX_PINS))
}

impl Desktop {
    pub(in crate::desktop) fn inspector_pins(&self) -> io::Result<(Vec<SavedPin>, usize)> {
        let Some(settings) = self
            .library
            .work
            .as_ref()
            .and_then(|work| work.files.as_ref())
        else {
            return Ok(Default::default());
        };
        let Some(signer) = &settings.signer else {
            return Ok(Default::default());
        };
        match choices(&settings.home, signer.id(), settings.network.issuer) {
            Ok((prefs, checks)) => Ok(project_pins(&prefs, checks.as_ref())),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Default::default()),
            Err(e) => Err(e),
        }
    }
}

fn compute_profile(profile: &str) -> Option<&'static str> {
    [("calculator", "Calculator"), ("runner", "File inspection")]
        .into_iter()
        .find_map(|(role, label)| {
            profiles::for_role(role)
                .filter(|p| p.name == profile)
                .map(|_| label)
        })
}

fn compute_pins(rows: &mut Vec<String>, settings: &Settings) {
    let Some(signer) = &settings.signer else {
        return;
    };
    let (prefs, checks) = match choices(&settings.home, signer.id(), settings.network.issuer) {
        Ok(value) => value,
        Err(e) if e.kind() == io::ErrorKind::NotFound => (Choices::default(), None),
        Err(_) => {
            rows.push(
                "Saved service choices unavailable. Check this context with tn service list."
                    .into(),
            );
            return;
        }
    };
    show_compute_pins(rows, &prefs, checks.as_ref());
}

fn show_compute_pins(rows: &mut Vec<String>, prefs: &Choices, checks: Option<&File>) {
    let mut found = 0;
    for (name, pin) in &prefs.services {
        let Some(label) = compute_profile(&pin.profile) else {
            continue;
        };
        found += 1;
        if found > MAX_PINS {
            continue;
        }
        if found == 1 {
            rows.push(
                "Saved service choices · last checks can be stale. Reachability unknown.".into(),
            );
        }
        let default = if prefs.service_defaults.get(&pin.profile) == Some(name) {
            " · default"
        } else {
            ""
        };
        rows.push(format!("Alias {name}{default}"));
        rows.push(format!("{label} · {}", pin.profile));
        rows.push(format!(
            "{} · last check {}",
            pin.credential.id,
            last_check(checks, pin)
        ));
    }
    if found == 0 {
        rows.push("No saved Calculator or file inspection provider here.".into());
    } else if found > MAX_PINS {
        rows.push(format!(
            "{} more saved choices. See tn service list.",
            found - MAX_PINS
        ));
    }
}

fn connection(rows: &mut Vec<String>, settings: &Settings) {
    let route = settings.network.connection_method();
    let method = match route.as_ref().map(|m| m.method.as_str()) {
        Ok("local-fifo/1") => "Local IPC",
        Ok("tn-route/1") => "Routed destination",
        _ => "Method unknown",
    };
    let mode = if settings.options.offline {
        "Offline mode"
    } else {
        "Network enabled"
    };
    rows.push(format!("{mode} · {method} · live reachability unknown"));
    rows.push(format!("Pinned IRS {}", settings.network.issuer.id));
    delivery(rows, settings);
    storage(rows, settings);
}

fn delivery(rows: &mut Vec<String>, settings: &Settings) {
    let terms = settings.network.delivery();
    let minimum = match terms.minimum_bps {
        0 => "Best effort".to_string(),
        bps => format!("Requested minimum {bps} bit/s"),
    };
    rows.push(minimum);
    rows.push(format!(
        "Delivery · new spending ceiling {} nanocents",
        terms.max_nanocents
    ));
    rows.push("Delivery policy only. Reserved bandwidth, current rate and charges unknown.".into());
}

fn storage(rows: &mut Vec<String>, settings: &Settings) {
    rows.push(format!(
        "Local offline cache limit {} bytes",
        settings.options.quota.unwrap_or(512 << 20)
    ));
}

pub(in crate::desktop) fn service(recipient: Recipient) -> Option<(&'static str, Id)> {
    Some(match recipient {
        Recipient::Irs(id) => ("IRS", id),
        Recipient::Ids(id) => ("IDS", id),
        Recipient::Directory(id) => ("Directory", id),
        Recipient::Archive(id) => ("Archive", id),
        Recipient::Channel(id) => ("Channel", id),
        Recipient::Group(id) => ("Group roster", id),
        Recipient::Contributions(id) => ("IDS contributions", id),
        Recipient::Collection(id) => ("Collection", id),
        _ => return None,
    })
}

/// Group only explicit destinations and release identities. The same caller
/// can use several profiles at one provider, even in a single action.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::desktop) struct Contact {
    pub guest: Option<Guest>,
    pub release: Option<Address>,
    pub role: &'static str,
    pub provider: Id,
    pub profile: &'static str,
}

impl Contact {
    pub fn caller(self) -> String {
        match (self.guest, self.release) {
            (Some(Guest::Other), Some(_)) => "Application".into(),
            (Some(g), Some(_)) => format!("{g:?}"),
            (None, None) => "Host".into(),
            _ => "Unattributed".into(),
        }
    }
}

#[derive(Default)]
pub(in crate::desktop) struct Observed {
    pub attempts: usize,
    pub sent: usize,
    pub replies: usize,
    pub verified: usize,
    pub bytes: u128,
    pub last: Option<(Outcome, u64)>,
    pub sequence: u64,
}

impl Observed {
    pub fn observe(&mut self, e: &Event, measures: &BTreeMap<u64, AttemptInfo>) {
        self.sequence = e.sequence;
        match e.detail {
            Detail::Attempted => {
                self.attempts += 1;
                // Only the starting event owns these measurements. A single
                // successful read can generate several Trust observations.
                if let Some(info) = measures.get(&e.sequence) {
                    self.replies += usize::from(info.received_bytes.is_some());
                    self.verified += usize::from(info.verified_after.is_some());
                }
            }
            Detail::Sent {
                direction: Direction::Out,
                ..
            } => self.sent += 1,
            Detail::Blocks { bytes } => self.bytes += u128::from(bytes),
            Detail::Outcome(outcome) => self.last = Some((outcome, e.time)),
            _ => (),
        }
    }
}

pub(in crate::desktop) fn traffic<'a>(
    events: impl Iterator<Item = &'a Event>,
    measures: &BTreeMap<u64, AttemptInfo>,
) -> BTreeMap<Contact, Observed> {
    let mut seen = BTreeMap::<Contact, Observed>::new();
    for e in events {
        let Some((role, provider)) = service(e.recipient) else {
            continue;
        };
        let contact = Contact {
            guest: e.guest,
            release: e.release,
            role,
            provider,
            profile: e.profile().unwrap_or("Unknown"),
        };
        seen.entry(contact).or_default().observe(e, measures);
    }
    seen
}

impl Desktop {
    pub(in crate::desktop) fn infrastructure_rows(&self, section: &str) -> Vec<String> {
        let heading = match section {
            "connection" => "Network connection",
            "storage" => "Storage and suppliers",
            "costs" => "Spending and charges",
            "compute" => "Compute and allocations",
            _ => return vec!["Network view unavailable".into()],
        };
        let (name, persona) = self.labels();
        let mut rows = vec![
            heading.into(),
            format!("Network context {name}"),
            format!("Persona {persona}"),
        ];
        let work = self.library.work.as_ref();
        let settings = work.and_then(|w| w.files.as_ref());
        if settings.is_none() {
            rows.push(
                if work.is_none() {
                    "Simulation only. No network selected."
                } else {
                    "This device only. No network selected."
                }
                .into(),
            );
        }
        match section {
            "connection" => {
                if let Some(settings) = settings {
                    connection(&mut rows, settings);
                }
            }
            "costs" => {
                if let Some(settings) = settings {
                    delivery(&mut rows, settings);
                }
                rows.push("Actual provider charges unknown.".into());
            }
            "storage" => {
                if let Some(settings) = settings {
                    rows.push(format!("Pinned IRS {}", settings.network.issuer.id));
                    if let Some(pin) = work
                        .and_then(|w| w.notes.as_ref())
                        .and_then(|n| n.provider())
                    {
                        rows.push(format!(
                            "Last recorded Notes IDS {} · assignment may change",
                            pin.id
                        ));
                    }
                    storage(&mut rows, settings);
                    let suppliers = &settings.options.suppliers;
                    if suppliers.is_empty() {
                        rows.push("No Archive supplier selected.".into());
                    }
                    for id in suppliers.iter().take(6) {
                        rows.push(format!("Selected Archive {id} · zero-price requests only"));
                    }
                    if suppliers.len() > 6 {
                        rows.push(format!("{} more selected suppliers", suppliers.len() - 6));
                    }
                    rows.push("A selection gives no guarantee of availability or access.".into());
                }
            }
            "compute" => {
                rows.push("Remote CPU, memory, running jobs and prices unknown.".into());
                if let Some(settings) = settings {
                    delivery(&mut rows, settings);
                    compute_pins(&mut rows, settings);
                }
                rows.push("Local worker CPU and memory appear under Running.".into());
                rows.extend(self.activity.current(self.context));
            }
            _ => unreachable!(),
        }
        bounded(rows)
    }
}

fn bounded(mut rows: Vec<String>) -> Vec<String> {
    if rows.len() > MAX_ROWS {
        rows.truncate(MAX_ROWS - 1);
        rows.push("More observations omitted. See Activity for the session log.".into());
    }
    for row in &mut rows {
        if row.chars().count() > 96
            && let Some((cut, _)) = row.char_indices().nth(95)
        {
            row.truncate(cut);
            row.push('…');
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::Home;
    use std::{fs, os::unix::fs::symlink};
    use trust_network::{
        Authority, Wallet,
        activity::{Capture, Category, Operation, Scope, Source},
    };

    #[test]
    fn saved_choices_follow_the_exact_pin_and_never_supply_display_text_unchecked()
    -> anyhow::Result<()> {
        let root = std::env::temp_dir().join(format!("tn-network-{}", Id::new()?));
        let issuer = Wallet::new()?.credential();
        let subject = Id::new()?;
        let key = Address::of(&serde_json::to_vec(&(subject, issuer))?);
        let dir = root.join("contexts").join(key.to_string());
        let check = dir.join("service-checks");
        fs::create_dir_all(&check)?;
        let calculator = ServicePin {
            credential: Wallet::new()?.credential(),
            profile: "addition/1".into(),
            descriptor: None,
        };
        let path = dir.join("preferences");
        let mut data = serde_json::json!({
            "services": { "math": calculator },
            "service_defaults": { "addition/1":"math" },
            "bookmarks": { "private": "never display this" }
        });
        fs::write(&path, serde_json::to_vec(&data)?)?;
        let status = check.join(Address::of(&serde_json::to_vec(&calculator)?).to_string());
        fs::write(&status, b"\"verified\"")?;
        let (prefs, checks) = choices(&root, subject, issuer)?;
        let mut rows = Vec::new();
        show_compute_pins(&mut rows, &prefs, checks.as_ref());
        let rendered = rows.join("\n");
        assert!(rendered.contains("math · default"));
        assert!(rendered.contains("Calculator · addition/1"));
        assert!(rendered.contains("last check verified"));
        assert!(!rendered.contains("private"));
        let (saved, omitted) = project_pins(&prefs, checks.as_ref());
        assert_eq!(omitted, 0);
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].provider, calculator.credential.id);
        assert_eq!(saved[0].last_check, "verified");
        assert!(saved[0].default);
        fs::write(&status, b"\"forged\"")?;
        assert_eq!(last_check(checks.as_ref(), &calculator), "unknown");
        assert!(choices(&root, Id::new()?, issuer).is_err());
        let changed = Credential {
            key: Wallet::new()?.credential().key,
            ..issuer
        };
        assert!(choices(&root, subject, changed).is_err());
        data["services"]["math"]["profile"] = "addition/1\nbutton".into();
        fs::write(&path, serde_json::to_vec(&data)?)?;
        assert!(choices(&root, subject, issuer).is_err());
        fs::write(&path, vec![b' '; MAX_PREFS as usize + 1])?;
        assert!(choices(&root, subject, issuer).is_err());
        fs::rename(&path, dir.join("other"))?;
        fs::write(dir.join("other"), b"{}")?;
        symlink("other", &path)?;
        assert!(choices(&root, subject, issuer).is_err());
        fs::remove_dir_all(root)?;
        Ok(())
    }

    #[test]
    fn links_group_observations_by_recipient_and_exact_release_in_this_context()
    -> anyhow::Result<()> {
        let capture = Capture::new(Source::Desktop, 64);
        let mut desk = Desktop::new(Home::None);
        desk.library.capture = Some(capture.clone());
        let hash = Address::of(b"release");
        let ids = Id::new()?;
        let other = Id::new()?;
        for (network, actor, digest, recipient) in [
            (None, None, hash, ids),
            (Some(Id::new()?), None, hash, other),
            (None, Some(Id::new()?), hash, other),
            (None, None, Address::of(b"other"), other),
        ] {
            let trace = capture.action_for_release(
                Some(Guest::Notes),
                Some(digest),
                Operation::Save,
                network,
                actor,
            );
            let a = trace.attempt(Operation::Submit, Recipient::Ids(recipient), Scope::Persona);
            a.sent(Direction::Out, Category::Record);
            a.finish(Outcome::Unknown);
            trace.delivery(recipient, 512);
        }
        capture.gap();
        let (snapshot, measures) = capture.inspect();
        let context = desk.library.activity_context();
        let seen = traffic(
            snapshot
                .events
                .iter()
                .filter(|e| (e.network, e.subject) == context && e.release == Some(hash)),
            &measures,
        );
        assert_eq!(seen.len(), 2);
        assert!(seen.keys().all(|key| key.provider == ids));
        let ids_use = seen.iter().find(|(key, _)| key.role == "IDS").unwrap().1;
        assert_eq!((ids_use.attempts, ids_use.sent, ids_use.replies), (1, 1, 0));
        assert_eq!(ids_use.last.unwrap().0, Outcome::Unknown);
        let archive = seen
            .iter()
            .find(|(key, _)| key.role == "Archive")
            .unwrap()
            .1;
        assert_eq!(archive.bytes, 512);
        assert_eq!(snapshot.gaps, 1);
        Ok(())
    }

    #[test]
    fn service_usage_excludes_host_and_unattributed_activity() -> anyhow::Result<()> {
        let desk = Desktop::new(Home::None);
        let capture = desk.library.capture.as_ref().unwrap();
        let app = Id::new()?;
        let host = Id::new()?;
        let unknown = Id::new()?;
        let hash = Address::of(b"editor");
        for (guest, release, recipient) in [
            (Some(Guest::Notes), Some(hash), app),
            (None, None, host),
            (Some(Guest::Notes), None, unknown),
        ] {
            capture
                .action_for_release(guest, release, Operation::Fetch, None, None)
                .delivery(recipient, 123);
        }
        let (snapshot, measures) = capture.inspect();
        let network = traffic(snapshot.events.iter(), &measures);
        assert!(
            network
                .keys()
                .any(|key| key.provider == host && key.caller() == "Host")
        );
        assert!(
            network
                .keys()
                .any(|key| key.provider == unknown && key.caller() == "Unattributed")
        );
        let usage = traffic(
            snapshot
                .events
                .iter()
                .filter(|e| e.guest.is_some() && e.release.is_some()),
            &measures,
        );
        assert_eq!(usage.len(), 1);
        assert_eq!(usage.keys().next().unwrap().provider, app);
        Ok(())
    }

    #[test]
    fn the_local_view_does_not_refresh_a_provider_or_leak_the_socket_path() -> anyhow::Result<()> {
        let issuer = Wallet::new()?.credential();
        let settings = Settings {
            network: Authority::local(issuer, Path::new("/private/unreachable"))?,
            home: Default::default(),
            options: Default::default(),
            signer: None,
            pins: Vec::new(),
        };
        let mut rows = Vec::new();
        connection(&mut rows, &settings);
        let rendered = rows.join("\n");
        assert!(rendered.contains("Local IPC"));
        assert!(rendered.contains("live reachability unknown"));
        assert!(rendered.contains("ceiling 0 nanocents"));
        assert!(!rendered.contains("private"));
        let mut desk = Desktop::new(Home::None);
        desk.activity.remember_job(desk.context, "running");
        assert!(
            desk.infrastructure_rows("compute")
                .join("\n")
                .contains("Simulated job provider")
        );
        let rows = bounded(vec!["large".repeat(50); 100]);
        assert_eq!(rows.len(), MAX_ROWS);
        assert!(rows.last().unwrap().contains("omitted"));
        assert!(rows.iter().all(|s| s.chars().count() <= 96));
        Ok(())
    }
}
