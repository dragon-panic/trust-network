//! Private work and accepted IDS resources have separate lifetimes. No token
//! table, approval or live agent connection is part of a saved draft.
mod usage;
use super::rules::Ticket;
use super::{
    Context,
    library::{Operation, Revision},
    policy::{Pin, Principal},
};
use crate::storage::{Installation, Space};
use anyhow::{Context as _, Result, ensure};
use app_runtime::admission::Operation as Effect;
use serde::{Deserialize, Serialize};
use std::{fs, os::unix::fs::MetadataExt, path::Path, sync::Arc};
use trust_network::{
    Address, Authority, Credential, Id, Signed, Signer,
    activity::{Operation as Step, Outcome, Recipient, Scope, Trace},
    agent::{Agent, Persona, task::ReadTask},
    authorization::CircuitLimit,
    direct,
    launch::{Destination, ReadSession, Selection},
    resources::{Collection, Content, Exact, MAX_PAGE, Query, Record, Target},
};

const NOTE: &str = "personal/note/1";
const JOURNAL: &str = "desktop/requests-v1";

pub struct Work {
    pub(super) usage: usage::Usage,
    pub(super) home: std::path::PathBuf,
    pub(super) store: Installation,
    pub place: String,
    pub subject: String,
    pub notes: Option<Notes>,
    pub files: Option<super::files::Settings>,
}

pub struct Notes {
    #[cfg(feature = "test-interrupt")]
    pub(super) trial: Option<trust_network::activity::Capture>,
    network: Authority,
    signer: Arc<Persona>,
    space: Space,
    state: Journal,
}

#[derive(Default, Serialize, Deserialize)]
struct Journal {
    provider: Option<Credential>,
    items: Vec<Exact>,
    pending: Option<Submission>,
    conflicts: Vec<Submission>,
}

#[derive(Serialize, Deserialize)]
struct Submission {
    package: Pin,
    network: Credential,
    destination: Credential,
    assignment: u64,
    expected: u64,
    record: Signed<Record>,
    exact: Exact,
}

impl Work {
    pub fn open(
        profile: &Path,
        home: &Path,
        network: Option<&str>,
        different: bool,
        options: super::files::Options,
    ) -> Result<Self> {
        let store = Installation::open(&profile.join("work"))?;
        let Some(name) = network else {
            ensure!(
                !different
                    && !options.offline
                    && options.guest.is_none()
                    && options.suppliers.is_empty()
                    && options.quota.is_none(),
                "select a network before accessing a library"
            );
            return Ok(Self {
                usage: Default::default(),
                home: home.into(),
                store,
                place: super::networks::LOCAL.into(),
                subject: "Local".into(),
                notes: None,
                files: None,
            });
        };
        ensure!(super::networks::valid_name(name), "invalid network name");
        #[derive(Deserialize)]
        struct AttachedNetwork {
            #[serde(flatten)]
            pin: Authority,
            direct: Option<direct::Attached>,
        }
        let attached: AttachedNetwork =
            serde_json::from_slice(&fs::read(home.join("networks").join(name))?)?;
        let network = if !options.offline
            && let Some(endpoint) = attached.direct
        {
            let path = home.join("links").join(name);
            let metadata = path.symlink_metadata()?;
            ensure!(
                metadata.is_file() && metadata.mode() & 0o077 == 0,
                "expected private reader link"
            );
            let link: direct::Installation = serde_json::from_slice(&fs::read(path)?)?;
            link.connect(&attached.pin, &endpoint)?
        } else {
            attached.pin
        };
        let socket = std::env::var_os("TN_AGENT_SOCKET")
            .map(Into::into)
            .unwrap_or_else(|| home.join("agent.sock"));
        let signer = if options.guest.is_none() {
            let agent = Agent::new(socket);
            Some(Arc::new(if options.offline {
                agent.offline_persona(network.issuer, different)?
            } else {
                agent.persona(Some(&network), different)?
            }))
        } else {
            ensure!(!different, "a visitor has no local persona");
            None
        };
        let subject = signer
            .as_ref()
            .map(|p| p.id().to_string())
            .unwrap_or_else(|| "Visitor".into());
        let files = Some(super::files::Settings {
            home: fs::canonicalize(home)?,
            network: network.clone(),
            options,
            signer: signer.clone(),
            pins: Vec::new(),
        });
        let Some(signer) = signer.filter(|_| !files.as_ref().unwrap().options.offline) else {
            return Ok(Self {
                usage: Default::default(),
                home: home.into(),
                store,
                place: name.into(),
                subject,
                notes: None,
                files,
            });
        };
        let space = store.scope(network.issuer, signer.id(), JOURNAL)?;
        let state = space.load("notes")?.unwrap_or_default();
        Ok(Self {
            usage: Default::default(),
            home: home.into(),
            store,
            place: name.to_owned(),
            subject,
            files,
            notes: Some(Notes {
                #[cfg(feature = "test-interrupt")]
                trial: None,
                network,
                signer,
                space,
                state,
            }),
        })
    }
    fn drafts(&self, pin: &Pin) -> Result<Space> {
        self.private_scope(&format!(
            "desktop/guest/{}",
            Address::of(&serde_json::to_vec(pin)?)
        ))
    }

    pub(super) fn sidebar(&self) -> Result<Space> {
        self.private_scope("desktop/sidebar-v1")
    }

    fn private_scope(&self, domain: &str) -> Result<Space> {
        match &self.files {
            None => self.store.local_scope(domain),
            Some(config) => self.store.scope(
                config.network.issuer,
                config.signer.as_ref().context("no visitor drafts")?.id(),
                domain,
            ),
        }
    }
    fn draft_name(&self, input: Option<&Revision>) -> Result<String> {
        if let Some(input) = input {
            if input.schema == super::channels::CHANNEL {
                return Ok(format!("private-channel/{}/{}", input.id, input.version));
            }
            if input.schema == super::files::SCHEMA {
                let file = self
                    .files
                    .as_ref()
                    .and_then(|config| config.resolve(input))
                    .context("unknown file")?;
                return Ok(format!("view/{}", file.digest));
            }
            let target = self
                .notes
                .as_ref()
                .context("unavailable input")?
                .target(input)?;
            return Ok(format!("edit/{}", target.digest));
        }
        Ok("new".into())
    }
    pub fn load(&self, pin: &Pin, input: Option<&Revision>) -> Result<Vec<u8>> {
        if self.files.as_ref().is_some_and(|f| f.signer.is_none()) {
            return Ok(vec![]);
        }
        if pin.is_run_once() {
            return Ok(vec![]);
        }
        if pin.lineage.is_some() {
            return self.managed_draft(pin, self.draft_name(input)?, None);
        }
        let name = self.draft_name(input)?;
        let state = self.drafts(pin)?.load::<Vec<u8>>(&name)?;
        self.usage.starter(pin, &name, state.as_ref().map(Vec::len));
        Ok(state.unwrap_or_default())
    }
    pub fn save(&self, pin: &Pin, input: Option<&Revision>, state: &[u8]) -> Result<()> {
        if self.files.as_ref().is_some_and(|f| f.signer.is_none()) {
            return Ok(());
        }
        if pin.is_run_once() {
            return Ok(());
        }
        if pin.lineage.is_some() {
            return self
                .managed_draft(pin, self.draft_name(input)?, Some(state))
                .map(drop);
        }
        let name = self.draft_name(input)?;
        self.usage.save(&self.drafts(pin)?, pin, &name, &state)?;
        self.usage.starter(pin, &name, Some(state.len()));
        Ok(())
    }
}

/// A private hint for a revision this release already received or wrote.
/// Listing alone must never disclose words from an unfamiliar record.
pub(super) fn title(text: &str) -> String {
    let mut title = text
        .lines()
        .map(str::trim)
        .find(|s| !s.is_empty())
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(40)
        .collect::<String>();
    if title.is_empty() {
        title.push_str("Untitled");
    }
    title
}

type Titles = Vec<(String, String)>;

impl Work {
    pub(super) fn note_titles(&self, pin: &Pin) -> Result<Titles> {
        if pin.is_run_once() {
            return Ok(vec![]);
        }
        if pin.lineage.is_some() {
            let bytes =
                self.managed_draft(pin, format!("titles/{}", pin.release_digest()), None)?;
            return if bytes.is_empty() {
                Ok(vec![])
            } else {
                Ok(serde_json::from_slice(&bytes)?)
            };
        }
        Ok(self.drafts(pin)?.load("titles")?.unwrap_or_default())
    }

    pub(super) fn note_digest(&self, revision: &Revision) -> Option<String> {
        Some(
            self.notes
                .as_ref()?
                .target(revision)
                .ok()?
                .digest
                .to_string(),
        )
    }

    pub(super) fn remember_title(&self, pin: &Pin, revision: &Revision, title: String) {
        if pin.is_run_once() {
            return;
        }
        let (Some(digest), Ok(mut titles)) = (self.note_digest(revision), self.note_titles(pin))
        else {
            return;
        };
        titles.retain(|(key, _)| key != &digest);
        titles.insert(0, (digest, title));
        titles.truncate(64);
        // A missing hint must never turn an accepted write into a retry.
        if pin.lineage.is_some() {
            if let Ok(bytes) = serde_json::to_vec(&titles) {
                let _ = self.managed_draft(
                    pin,
                    format!("titles/{}", pin.release_digest()),
                    Some(&bytes),
                );
            }
        } else if let Ok(space) = self.drafts(pin) {
            let _ = self.usage.save(&space, pin, "titles", &titles);
        }
    }
}

impl Notes {
    pub fn principal(&self) -> Principal {
        Principal::new(self.network.issuer, self.signer.id())
    }
    pub(super) fn identities(&self) -> (Id, Id) {
        (self.network.issuer.id, self.signer.id())
    }
    fn collection(&self) -> Collection {
        Collection::named(self.signer.id(), "notes")
    }
    pub(super) fn target(&self, revision: &Revision) -> Result<&Exact> {
        let pin = self
            .state
            .items
            .get(revision.id.checked_sub(1).context("invalid item")? as usize)
            .context("unknown item")?;
        ensure!(
            pin.revision == revision.version
                && pin.item.collection == self.collection()
                && pin.schema == NOTE
                && revision.schema == "text/plain",
            "mismatched revision"
        );
        Ok(pin)
    }
    fn remember(&mut self, pin: Exact) -> Revision {
        let version = pin.revision;
        let index = if let Some(i) = self.state.items.iter().position(|r| r == &pin) {
            i
        } else {
            self.state.items.push(pin);
            self.state.items.len() - 1
        };
        Revision {
            owner: Context::default(),
            id: (index + 1) as u64,
            version,
            schema: "text/plain".into(),
        }
    }
    fn route(&self, provider: Option<Credential>) -> ReadTask {
        ReadTask {
            issuer: self.network.issuer,
            provider,
        }
    }
    pub fn provider(&self) -> Option<Credential> {
        self.state.provider
    }
    pub fn list(&mut self, trace: &Trace, ticket: Option<&Ticket>) -> Result<Vec<Revision>> {
        let collection = self.collection();
        let mut pins = Vec::new();
        {
            let task = self.signer.read_task(self.route(None), trace)?;
            let limit =
                super::permissions::limit(Effect::ListItems, Target::Collection(collection))?;
            let mut route = self.network.observed(trace).open_checked(
                &task,
                Target::Collection(collection),
                None,
                &limit,
                |service, profile, _| {
                    if let Some(check) = ticket {
                        check
                            .check((profile == trust_network::profiles::IDS).then_some(service))?;
                    }
                    Ok(())
                },
            )?;
            let service = route
                .resolution()
                .body
                .assignment
                .as_ref()
                .context("missing assignment")?
                .locator
                .ids;
            let mut client = route.client();
            let mut after = None;
            while pins.len() < 32 {
                if let Some(check) = ticket {
                    check.check(Some(service))?;
                }
                let page = client.list(Query {
                    collection,
                    schema: Some(NOTE.into()),
                    after,
                    linked_to: None,
                    limit: MAX_PAGE.min(32 - pins.len()),
                })?;
                for stored in page.records {
                    let r = stored.record;
                    let pin = Record::verify(&r, r.issuer, r.body.item, NOTE)?;
                    ensure!(pin.item.collection == collection, "wrong collection");
                    pins.push(pin);
                }
                after = page.next;
                if after.is_none() {
                    break;
                }
            }
            task.check()?;
            if let Some(check) = ticket {
                check.check(Some(service))?;
            }
            self.state.provider = Some(service);
        }
        let available = pins.into_iter().map(|pin| self.remember(pin)).collect();
        self.space.save("notes", &self.state)?;
        Ok(available)
    }
    pub fn contains(&self, revision: &Revision) -> bool {
        self.target(revision).is_ok()
    }
    pub fn read(
        &self,
        package: &Pin,
        revision: &Revision,
        trace: &Trace,
        ticket: &Ticket,
    ) -> Result<String> {
        let pin = self.target(revision)?;
        let selection = Selection {
            release: package.release_digest(),
            actor: self.signer.credential(),
            network: self.network.issuer,
            provider: ticket.provider(),
            item: pin.item,
            destination: Destination::View,
        };
        let task = self
            .signer
            .read_task(self.route(ticket.provider()), trace)?;
        let mut session =
            ReadSession::prepare(&self.network.observed(trace), &task, selection, |request| {
                let dest = match &request {
                    trust_network::launch::Request::Open {
                        profile: trust_network::profiles::IDS,
                        service,
                        ..
                    } => Some(*service),
                    _ => None,
                };
                ticket.check(dest).is_ok() && selection.permits(request)
            })?;
        let stored = session.read(session.reference(), selection, Some(NOTE), |request| {
            #[cfg(feature = "test-interrupt")]
            if matches!(request, trust_network::launch::Request::Deliver(_))
                && std::env::var_os("TN_HOLD_NOTE_DELIVERY").is_some()
            {
                eprintln!("awaiting-note-delivery");
                let mut signal = String::new();
                if std::io::stdin().read_line(&mut signal).is_err() || signal.trim() != "resume" {
                    return false;
                }
            }
            selection.permits(request)
                && ticket.check(ticket.provider()).is_ok()
                && task.check().is_ok()
        })?;
        pin.verify(&stored.record, stored.record.issuer)?;
        let Content::Value(data) = stored.record.body.content else {
            anyhow::bail!("not an inline note")
        };
        ensure!(data.len() <= 4000, "note too long");
        ticket.check(ticket.provider())?;
        Ok(String::from_utf8(data)?)
    }
    pub fn conflicts(&self) -> Vec<String> {
        let mut rows = Vec::new();
        for op in self.state.conflicts.iter().rev() {
            rows.push(op.package.label());
            rows.push(format!(
                "notes/{} r{}",
                op.record.body.item.key, op.exact.revision
            ));
            if let Content::Value(bytes) = &op.record.body.content {
                let text = String::from_utf8_lossy(bytes).escape_default().to_string();
                rows.extend(
                    text.as_bytes()
                        .chunks(48)
                        .map(|s| String::from_utf8_lossy(s).into_owned()),
                );
            }
        }
        rows
    }
    pub fn pending(&self) -> bool {
        self.state.pending.is_some()
    }
    pub fn write(
        &mut self,
        op: &Operation,
        value: &str,
        trace: &Trace,
        ticket: &Ticket,
    ) -> Result<Revision> {
        ensure!(!self.pending(), "reconcile the pending write first");
        let previous = &op.resource;
        let collection = self.collection();
        let item = if previous.id == 0 {
            ensure!(previous.version == 0, "new revision expected");
            collection.item(Address::of(&serde_json::to_vec(&Id::new()?)?))
        } else {
            self.target(previous)?.item
        };
        let body = Record {
            item,
            schema: NOTE.into(),
            revision: previous.version.checked_add(1).context("revision limit")?,
            content: Content::Value(value.as_bytes().to_vec()),
        };
        ensure!(value.len() <= 4000, "note too long");
        body.validate(self.signer.credential(), item, NOTE)?;
        let task = self
            .signer
            .edit_task(self.route(ticket.provider()), &body, trace)?;
        let target = Target::Item(item);
        let effect = if previous.id == 0 {
            Effect::CreateText
        } else {
            Effect::ReviseText
        };
        let limit = super::permissions::limit(effect, target)?;
        let mut route = self.network.observed(trace).open_checked(
            &task,
            target,
            ticket.provider(),
            &limit,
            |service, profile, _| {
                ticket.check((profile == trust_network::profiles::IDS).then_some(service))
            },
        )?;
        let assignment = route.revision();
        let destination = route
            .resolution()
            .body
            .assignment
            .as_ref()
            .context("missing assignment")?
            .locator
            .ids;
        ticket.check(Some(destination))?;
        let mut client = route.client();
        if previous.id != 0 {
            let current = client.read(item, NOTE)?.record;
            self.target(previous)?.verify(&current, current.issuer)?;
        }
        ticket.check(Some(destination))?;
        let record = task.sign(body)?;
        let exact = Record::verify(&record, self.signer.credential(), item, NOTE)?;
        self.state.pending = Some(Submission {
            package: op.package.clone(),
            network: self.network.issuer,
            destination,
            assignment,
            expected: previous.version,
            record: record.clone(),
            exact: exact.clone(),
        });
        let journal = trace.attempt(Step::Journal, Recipient::Local, Scope::item(item));
        #[cfg(feature = "test-interrupt")]
        let fail = std::env::var_os("TN_FAIL_PENDING_NOTE").is_some();
        #[cfg(not(feature = "test-interrupt"))]
        let fail = false;
        let saved = if fail {
            Err(anyhow::anyhow!("pending journal unavailable"))
        } else {
            self.space.save("notes", &self.state)
        };
        if let Err(error) = saved {
            journal.finish(Outcome::LocalFailure);
            return Err(error);
        }
        journal.finish(Outcome::Pending);
        #[cfg(feature = "test-interrupt")]
        if std::env::var_os("TN_CHECK_PENDING_NOTE").is_some() {
            // Observe the durable proposal independently of the in-memory edit.
            let saved = self
                .space
                .load::<Journal>("notes")?
                .and_then(|j| j.pending)
                .context("missing saved proposal")?;
            ensure!(
                saved.record == record
                    && saved.exact == exact
                    && saved.network == self.network.issuer
                    && saved.destination == destination
                    && saved.assignment == assignment
                    && saved.expected == previous.version,
                "pending proposal differs from dispatch"
            );
            saved
                .exact
                .verify(&saved.record, self.signer.credential())?;
            eprintln!(
                "pending-note {}",
                serde_json::json!({
                    "provider": saved.destination.id.to_string(),
                    "assignment": saved.assignment,
                    "item": saved.exact.item.key.to_string(),
                    "expected": saved.expected,
                    "revision": saved.exact.revision,
                    "digest": saved.exact.digest.to_string()
                })
            );
            if std::env::var_os("TN_INTERRUPT_BEFORE_SUBMIT").is_some() {
                super::observe::trial(&self.trial);
                std::process::exit(85);
            }
        }
        task.check()?;
        ticket.check(Some(destination))?;
        let result = client.submit(assignment, record);
        #[cfg(feature = "test-interrupt")]
        if std::env::var_os("TN_CHECK_PENDING_NOTE").is_some() {
            let outcome = match &result {
                Ok(_) => "accepted",
                Err(e) if e.is::<trust_network::Refusal>() => "refused",
                Err(_) => "unknown",
            };
            eprintln!("note-submit {outcome}");
        }
        let accepted = result?;
        ensure!(accepted == exact, "unrelated acceptance");
        #[cfg(feature = "test-interrupt")]
        if std::env::var_os("TN_INTERRUPT_AFTER_COMMIT").is_some() {
            super::observe::trial(&self.trial);
            std::process::exit(86);
        }
        drop(client);
        drop(route);
        ticket.check(Some(destination))?;
        self.state.provider = Some(destination);
        self.confirm(accepted)
    }
    fn confirm(&mut self, accepted: Exact) -> Result<Revision> {
        let revision = self.remember(accepted);
        let pending = self.state.pending.take();
        if let Err(e) = self.space.save("notes", &self.state) {
            self.state.pending = pending;
            return Err(e);
        }
        Ok(revision)
    }
    pub fn recover(&mut self, trace: &Trace) -> Result<Option<Revision>> {
        let result = self.inspect_pending(trace);
        trace.finish(match &result {
            Ok(Some(_)) => Outcome::Recovered,
            Ok(None) => Outcome::Conflict,
            Err(_) => Outcome::Unknown,
        });
        result
    }

    fn inspect_pending(&mut self, trace: &Trace) -> Result<Option<Revision>> {
        let op = self.state.pending.as_ref().context("no pending write")?;
        ensure!(
            op.network == self.network.issuer
                && op.exact.item.collection == self.collection()
                && op.expected.checked_add(1) == Some(op.exact.revision),
            "mismatched pending operation"
        );
        op.exact.verify(&op.record, self.signer.credential())?;
        let task = self
            .signer
            .read_task(self.route(Some(op.destination)), trace)?;
        let stored = self
            .network
            .observed(trace)
            .open_limited_target(
                &task,
                Target::Item(op.exact.item),
                Some(op.destination),
                &CircuitLimit::item(op.exact.item)?,
            )?
            .client()
            .inspect(op.exact.item, None)?;
        task.check()?;
        if stored.record == op.record {
            let pin = op.exact.clone();
            let journal = trace.attempt(Step::Journal, Recipient::Local, Scope::item(pin.item));
            journal.inspected(&pin);
            return Ok(Some(self.confirm(pin)?));
        }
        ensure!(
            stored.record.body.revision >= op.exact.revision,
            "write not confirmed"
        );
        // Never replay over a competing or later revision. Keep the original
        // signed proposal so the participant can recover the work separately.
        self.state
            .conflicts
            .push(self.state.pending.take().unwrap());
        if let Err(error) = self.space.save("notes", &self.state) {
            self.state.pending = self.state.conflicts.pop();
            return Err(error);
        }
        Ok(None)
    }
}
