use super::console::window::file_log as output;
macro_rules! report {
    ($($arg:tt)*) => {
        $crate::desktop::console::window::file_log(format_args!("{}\n",format_args!($($arg)*)))
    };
}

mod actions;
pub(super) mod question;
use question::{Answer, Question, confirm, decide, input};
mod library;
mod named;
pub(super) use library::SHARE;
pub(super) use named::{Member, Named};
mod retention;
mod shares;
use super::{Context as DesktopContext, Revision, sandbox::Sandbox};
use crate::media::Recording;
use crate::storage::{Installation, Space, cache::Local};
use anyhow::{Context, Result, ensure};
use app_runtime::files::{FileAction, FileLocation, FilePage, FileRequest};
use app_runtime::worker::Watch;
use library::{Account, Entry, Personal, Secret, safe_name};
use serde::{Deserialize, Serialize};
pub(super) use shares::terms;
use shares::{AccessLink, Description, Published, Ticket};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};
use trust_network::activity::{Operation as Step, Outcome as Observed, Rule, Scope, Trace};
use trust_network::{
    Authority, Credential, Id, Signed, Signer, Statement, Wallet, agent::Persona, resources::Exact,
};

pub(super) const SCHEMA: &str = "tn/sealed-file";
const ROW: &str = "tn/file-row";

enum FileSigner {
    Participant(Arc<Persona>),
    Visitor(Wallet),
}

impl FileSigner {
    fn persona(&self) -> Result<&Persona> {
        match self {
            Self::Participant(p) => Ok(p),
            Self::Visitor(_) => anyhow::bail!("a personal library requires an enrolled persona"),
        }
    }
}
impl Signer for FileSigner {
    fn credential(&self) -> Credential {
        match self {
            Self::Participant(p) => p.credential(),
            Self::Visitor(w) => w.credential(),
        }
    }
    fn sign<T: Statement>(&self, body: T) -> Result<Signed<T>> {
        match self {
            Self::Participant(p) => p.sign(body),
            Self::Visitor(w) => {
                ensure!(
                    T::SCHEMA == trust_network::Connect::SCHEMA,
                    "guest link permits introductions only"
                );
                w.sign(body)
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct Draft {
    id: Id,
    name: String,
    bytes: u64,
}

// This permission lasts for one synchronous file request. A decision about
// audience, a path or replacement still goes through the ordinary picker.
#[derive(Default)]
struct Permission(Option<std::cell::Cell<usize>>);

impl Permission {
    fn for_request(playground: bool, action: FileAction) -> Self {
        use FileAction::*;
        Self(
            (playground
                && matches!(
                    action,
                    Browse | Setup | Unlock | Verify | Download | Play | Save
                ))
            .then(Default::default),
        )
    }

    fn confirm(&self, label: &str) -> Result<()> {
        if let Some(count) = &self.0 {
            count.set(count.get() + 1);
            Ok(())
        } else {
            confirm(label)
        }
    }
}

pub(super) struct Desk {
    permission: Permission,
    _lock: fs::File,
    organizer: bool,
    single: bool,
    picker: bool,
    rows: Vec<(usize, Revision)>,
    account: Account,
    home: PathBuf,
    worker: Watch,
    recording: Option<Box<Recording>>,
    app: String,
    key: Option<Secret>,
    space: Space,
    cache: Local,
    library: Vec<Personal>,
    shares: Vec<Published>,
    saved: Vec<(Id, Exact, Entry)>,
    drafts: Vec<Draft>,
    received: Option<(AccessLink, Exact, Description)>,
    page: String,
    filter: String,
    selected: usize,
    skip: usize,
    offline: bool,

    unavailable: bool,
    checked: std::collections::BTreeSet<(trust_network::Address, Id)>,
}
const PAGE: usize = 12;
impl Desk {
    pub(super) fn live(&self) -> Result<()> {
        ensure!(self.worker.idle(), "worker lost");
        if let FileSigner::Participant(p) = &self.account.signer {
            p.check()?;
        }
        Ok(())
    }
    fn approve(&self, message: &str) -> Result<()> {
        self.live()?;
        let result = self.permission.confirm(&format!(
            "{} · {} @ {} · {message}",
            self.app,
            self.account.signer.id(),
            self.account.network.issuer.id
        ));
        self.account.network.trace().permission(
            Step::FileRequest,
            Scope::Session,
            Rule::Confirmation,
            result.is_ok(),
        );
        result?;
        self.live()
    }
    fn secret(&self) -> Result<&Secret> {
        self.key.as_ref().context("library locked")
    }
    // Only count the private index already opened by this page. A single
    // selection may have bypassed the index entirely.
    pub(super) fn local_usage(&self) -> Option<(usize, u128, usize, u128)> {
        if self.unavailable || self.single || matches!(self.account.signer, FileSigner::Visitor(_))
        {
            return None;
        }
        let drafts = self.drafts.iter().map(|d| u128::from(d.bytes)).sum();
        let pinned = self.saved.iter().try_fold(0u128, |bytes, (_, _, entry)| {
            Some(bytes + u128::from(entry.stream.payload().ok()?.length))
        })?;
        Some((self.drafts.len(), drafts, self.saved.len(), pinned))
    }

    fn local(&mut self) -> Result<()> {
        self.saved = self
            .cache
            .list::<Entry>(&self.space)?
            .into_iter()
            .map(|(id, s)| (id, s.revision, s.details))
            .collect();
        self.saved.sort_by_key(|s| s.0);
        self.drafts = self.space.load("drafts")?.unwrap_or_default();
        Ok(())
    }
    fn refresh(&mut self) -> Result<()> {
        self.unavailable = true;
        self.load_page()?;
        self.unavailable = false;
        Ok(())
    }
    fn load_page(&mut self) -> Result<()> {
        self.live()?;
        self.local()?;
        if self.offline && self.page == "shares" {
            self.shares = self.space.load("index")?.context("no saved share index")?;
            return Ok(());
        }
        if self.offline || self.page == "local" {
            return Ok(());
        }
        if self.page == "received" {
            if let Some((ticket, pin, doc)) = &mut self.received {
                (*pin, *doc) = ticket.read(&self.account.network, &self.account.signer)?;
            }
            return Ok(());
        }
        let key = self.secret()?;
        if self.page == "shares" {
            let next = self.account.shares(key)?;
            self.space.save("index", &next)?;
            self.shares = next;
        } else {
            self.library = self.account.library(key)?;
        }
        Ok(())
    }
    fn visible(&self) -> Vec<(usize, String, String)> {
        if self.unavailable {
            return vec![];
        }
        let mut result = vec![];
        let filter = self.filter.to_lowercase();
        let mut add = |i: usize, name: &str, status: String, facts: String| {
            if format!("{name} {facts}").to_lowercase().contains(&filter) {
                result.push((i, name.to_owned(), status));
            }
        };
        let facts = |e: &Entry| {
            format!(
                "{} {} {}",
                e.name,
                e.stream.mime(),
                e.stream.author.issuer.id
            )
        };
        match self.page.as_str() {
            "shares" => {
                for (i, s) in self.shares.iter().enumerate() {
                    let members = s
                        .doc
                        .members
                        .iter()
                        .map(facts)
                        .collect::<Vec<_>>()
                        .join(" ");
                    let state = if s.active().unwrap_or(false) {
                        "Active"
                    } else {
                        "Expired"
                    };
                    let audience = if s.doc.community.is_some() {
                        "community".into()
                    } else if s.doc.transferable {
                        "link".into()
                    } else {
                        format!("{} named", s.doc.readers.len())
                    };
                    let kept = s
                        .doc
                        .members
                        .iter()
                        .filter(|entry| {
                            self.saved
                                .iter()
                                .any(|(_, pin, e)| pin == &s.pin && entry.id == e.id)
                        })
                        .count();
                    let verified = s
                        .doc
                        .members
                        .iter()
                        .filter(|entry| self.checked.contains(&(s.pin.digest, entry.id)))
                        .count();
                    let supply = match verified {
                        0 => "supply unknown".to_string(),
                        n if n == s.doc.members.len() => "verified this session".into(),
                        n => format!("{n} verified this session"),
                    };
                    let source = if self.offline { "offline " } else { "" };
                    add(
                        i,
                        &s.doc.title,
                        format!(
                            "{source}r{} · {} {} · {audience} · {state} · {kept} saved · {supply}",
                            s.pin.revision,
                            s.doc.members.len(),
                            if s.doc.members.len() == 1 {
                                "file"
                            } else {
                                "files"
                            }
                        ),
                        format!("{} {} {members}", s.doc.description, s.doc.tags.join(" ")),
                    );
                }
            }
            "library" => {
                for (i, e) in self.library.iter().enumerate() {
                    add(
                        i,
                        &e.entry.name,
                        format!(
                            "r{} · {} · {} B",
                            e.pin.revision,
                            e.entry.stream.mime(),
                            e.entry.stream.length()
                        ),
                        facts(&e.entry),
                    );
                }
            }
            "local" => {
                for (i, (_, pin, e)) in self.saved.iter().enumerate() {
                    add(
                        i,
                        &e.name,
                        format!(
                            "Saved r{} · {} B · offline",
                            pin.revision,
                            e.stream.length()
                        ),
                        facts(e),
                    );
                }
                for (i, d) in self.drafts.iter().enumerate() {
                    add(
                        self.saved.len() + i,
                        &d.name,
                        format!("Draft · {} B", d.bytes),
                        String::new(),
                    );
                }
            }
            "received" => {
                if let Some((_, pin, doc)) = &self.received {
                    for (i, e) in doc.members.iter().enumerate() {
                        add(
                            i,
                            &e.name,
                            format!("r{} · {} B", pin.revision, e.stream.length()),
                            facts(e),
                        );
                    }
                }
            }
            _ => {}
        }
        result
    }
    fn page(&mut self, page: &str) -> Result<()> {
        ensure!(
            !self.offline || matches!(page, "local" | "shares"),
            "offline mode, restart for fresh requests"
        );
        ensure!(page != "shares" || self.organizer, "not a player operation");
        self.page = page.into();
        self.filter.clear();
        self.skip = 0;
        self.selected = 0;
        self.refresh()
    }
}

#[derive(Default)]
pub(super) struct Options {
    pub suppliers: Vec<Id>,
    pub guest: Option<PathBuf>,
    pub private_link: Option<PathBuf>,
    pub community: Option<Id>,
    pub quota: Option<u64>,
    pub offline: bool,
}

pub(super) struct Settings {
    pub network: Authority,
    pub home: PathBuf,
    pub options: Options,
    pub signer: Option<Arc<Persona>>,
    pub pins: Vec<Exact>,
}

impl Settings {
    pub(super) fn copy_for_publication(&self, pin: &Exact) -> Result<(String, Vec<u8>)> {
        ensure!(
            !self.options.offline && self.options.guest.is_none(),
            "online owner required"
        );
        let signer = self.signer.clone().context("choose a persona")?;
        signer.check()?;
        let account = Account {
            network: self.network.clone(),
            signer: FileSigner::Participant(signer),
            suppliers: self.options.suppliers.clone(),
        };
        let installation = Installation::open(&self.home.join("app-host"))?;
        let cache = installation.cache(self.options.quota.unwrap_or(512 << 20))?;
        let (name, bytes) = account.copy_selected(pin, &cache)?;
        ensure!(
            serde_json::from_slice::<Ticket>(&bytes).is_err(),
            "protected link"
        );
        Ok((name, bytes))
    }

    pub fn resolve(&self, revision: &Revision) -> Option<&Exact> {
        let pin = self
            .pins
            .get(usize::try_from(revision.id.checked_sub(1)?).ok()?)?;
        (revision.schema == SCHEMA
            && pin.revision == revision.version
            && revision.owner == DesktopContext::default()
            && pin.item.collection.subject == self.signer.as_ref()?.id())
        .then_some(pin)
    }

    fn reference(&mut self, pin: &Exact) -> Revision {
        let index = self.pins.iter().position(|p| p == pin).unwrap_or_else(|| {
            self.pins.push(pin.clone());
            self.pins.len() - 1
        });
        Revision {
            owner: DesktopContext::default(),
            id: (index + 1) as u64,
            version: pin.revision,
            schema: SCHEMA.into(),
        }
    }

    fn open(
        &self,
        guest: &Sandbox,
        action: FileAction,
        single: Option<&Exact>,
        picker: bool,
        permission: &Permission,
        trace: &Trace,
    ) -> Result<Desk> {
        let setup = action == FileAction::Setup;
        let browse = action == FileAction::Browse;
        let network = self.network.observed(trace);
        let organizer = guest.supports("Organize");
        let offline = self.options.offline;
        let visitor = self.options.guest.is_some();
        ensure!(
            guest.supports("Files") && guest.live(),
            "file access unavailable"
        );
        ensure!(
            !setup || organizer && !offline && !visitor && single.is_none() && !picker,
            "setup unavailable"
        );
        ensure!(
            !(single.is_some() || browse || picker) || !visitor && !offline,
            "online library required"
        );
        let worker = guest.watch()?;
        let mode = if offline { "offline" } else { "current IDS" };
        let mut received = None;
        let signer = if let Some(path) = self.options.guest.as_ref() {
            confirm(&format!(
                "{} · {mode} · use the selected transferable link on {} without a personal account",
                guest.pin.label(),
                self.network.issuer.id
            ))?;
            ensure!(worker.idle(), "worker lost");
            let ticket = actions::ticket(path)?;
            let buyer = ticket
                .bearer()?
                .context("named link requires its reader persona")?;
            if !offline {
                let (pin, doc) = ticket.read(&network, &buyer)?;
                report!(
                    "Publisher {} · {} r{} · expires {}",
                    pin.item.collection.subject,
                    doc.title,
                    pin.revision,
                    doc.through
                );
                received = Some((AccessLink::Personal(ticket), pin, doc));
            }
            FileSigner::Visitor(buyer)
        } else {
            let signer = self.signer.clone().context("choose a persona")?;
            signer.check()?;
            let scope = if let Some(pin) = single {
                format!("selected file {} r{} only", pin.item.key, pin.revision)
            } else if picker || browse {
                "private file names and revision references".into()
            } else if organizer {
                "private library, local files and shares".into()
            } else {
                "private library and local files".into()
            };
            permission.confirm(&format!(
                "Open {} as {} on {} · {mode} · {scope}",
                guest.pin.label(),
                signer.id(),
                self.network.issuer.id
            ))?;
            ensure!(worker.idle(), "worker lost");
            signer.check()?;
            FileSigner::Participant(signer)
        };
        let account = Account {
            network,
            signer,
            suppliers: self.options.suppliers.clone(),
        };
        let installation = Installation::open(&self.home.join("app-host"))?;
        let domain = format!(
            "files/{}",
            trust_network::Address::of(&serde_json::to_vec(&guest.pin)?)
        );
        let space = installation.scope(self.network.issuer, account.signer.id(), &domain)?;
        let lock = space.lock()?;
        let cache = installation.cache(self.options.quota.unwrap_or(512 << 20))?;
        if setup {
            permission.confirm(
                "Set up private library, protection key and empty share collection at the assigned IDS",
            )?;
            ensure!(worker.idle(), "worker lost");
            account.initialize()?;
        }
        let key = if visitor {
            None
        } else if offline {
            Some(account.offline(&space)?)
        } else {
            Some(account.current_key(&space)?)
        };
        let mut desk = Desk {
            permission: Permission::default(),
            _lock: lock,
            account,
            home: self.home.clone(),
            worker,
            recording: None,
            app: guest.pin.app.clone(),
            organizer,
            single: single.is_some(),
            picker,
            rows: vec![],
            space,
            cache,
            key,
            page: String::new(),
            filter: String::new(),
            library: vec![],
            shares: vec![],
            drafts: vec![],
            saved: vec![],
            received,
            selected: 0,
            skip: 0,
            offline,
            unavailable: false,
            checked: Default::default(),
        };
        desk.live()?;
        if let Some(pin) = single {
            desk.page = "library".into();
            desk.library
                .push(desk.account.selected(desk.secret()?, pin)?);
        } else {
            desk.page(if offline {
                "local"
            } else if visitor {
                "received"
            } else if organizer && !picker && !browse {
                "shares"
            } else {
                "library"
            })?;
        }
        Ok(desk)
    }
}

impl Desk {
    fn visitor(&self) -> bool {
        matches!(self.account.signer, FileSigner::Visitor(_))
    }

    fn request(&mut self, action: FileAction, target: Option<&Revision>) -> Result<()> {
        use FileAction as A;
        self.live()?;
        ensure!(self.organizer || !action.organizes(), "read only");
        ensure!(
            !self.visitor()
                || matches!(
                    action,
                    A::Received
                        | A::Local
                        | A::Next
                        | A::Previous
                        | A::Select
                        | A::Refresh
                        | A::Search
                        | A::Verify
                        | A::Download
                        | A::Remove
                        | A::Details
                        | A::Play
                ),
            "guest access denied"
        );
        ensure!(
            !self.single || matches!(action, A::Details | A::Play | A::Download),
            "selected file only"
        );
        ensure!(
            !self.picker
                || matches!(
                    action,
                    A::Select | A::Refresh | A::Next | A::Previous | A::Search
                ),
            "picker only"
        );
        ensure!(
            !self.offline
                || matches!(
                    action,
                    A::Local
                        | A::Shares
                        | A::Next
                        | A::Previous
                        | A::Select
                        | A::Refresh
                        | A::Search
                        | A::History
                        | A::Details
                )
                || self.page == "local"
                    && matches!(
                        action,
                        A::ImportFile | A::Folder | A::Remove | A::Verify | A::Play
                    ),
            "offline"
        );
        ensure!(
            !self.unavailable
                || matches!(
                    action,
                    A::Refresh
                        | A::Retry
                        | A::Reindex
                        | A::Local
                        | A::Shares
                        | A::Library
                        | A::Received
                ),
            "refresh first"
        );
        if action == A::Select {
            self.selected = self
                .rows
                .iter()
                .position(|(_, r)| Some(r) == target)
                .context("unknown row")?;
            return Ok(());
        }
        let row = match action {
            A::Details
            | A::Verify
            | A::Download
            | A::Remove
            | A::Play
            | A::Save
            | A::Replace
            | A::Retain
            | A::Share
            | A::Edit
            | A::Withdraw
            | A::Link => {
                let (index, revision) = self.rows.get(self.selected).context("select a row")?;
                ensure!(Some(revision) == target, "expired selection");
                Some(*index)
            }
            _ => {
                ensure!(target.is_none(), "unexpected selection");
                None
            }
        };
        match action {
            A::Library => return self.page("library"),
            A::Local => return self.page("local"),
            A::Shares => return self.page("shares"),
            A::Received => return self.page("received"),
            A::Next | A::Previous => {
                self.skip = if action == A::Next {
                    self.skip + PAGE
                } else {
                    self.skip.saturating_sub(PAGE)
                };
                self.selected = 0;
                return Ok(());
            }
            A::Refresh | A::Search | A::Details | A::Verify | A::Retry => (),
            A::Download if self.page != "local" => (),
            A::Play if self.page != "shares" => (),
            A::Link | A::Withdraw | A::Edit | A::Reindex | A::History if self.page == "shares" => {}
            A::Remove if self.page == "local" => (),
            A::OpenLink if self.page == "received" => (),
            A::Replace | A::Retain if self.page == "library" => (),
            A::Share | A::ImportFile | A::Folder
                if matches!(self.page.as_str(), "library" | "local") => {}
            A::Save if matches!(self.page.as_str(), "local" | "received") => (),
            A::CreateShare if self.page != "received" => (),
            _ => anyhow::bail!("action unavailable here"),
        }
        self.action(action, row)
    }

    fn snapshot(&mut self, settings: &mut Settings, guest: &mut Sandbox) -> Result<FilePage> {
        self.live()?;
        self.space.invalidate();
        let visible = self.visible();
        if self.skip >= visible.len() {
            self.skip = 0;
        }
        let mut entries = Vec::new();
        self.rows.clear();
        guest.revoke_all();
        for (i, label, status) in visible.iter().skip(self.skip).take(PAGE) {
            let revision = if self.page == "library" {
                settings.reference(&self.library[*i].pin)
            } else {
                Revision {
                    owner: DesktopContext::default(),
                    id: (*i + 1) as u64,
                    version: guest.generation(),
                    schema: ROW.into(),
                }
            };
            let target = guest.bind(revision.schema.clone(), revision.clone());
            self.rows.push((*i, revision));
            entries.push(app_runtime::Entry {
                target,
                label: format!("{label}   {status}"),
            });
        }
        if self.selected >= entries.len() {
            self.selected = 0;
        }
        let mut status = Vec::new();
        if self.unavailable {
            status.push("Current list unavailable or incomplete · reopen this page to retry");
        }
        if self.space.load::<shares::Pending>("publication")?.is_some() {
            status.push("Pending share permissions or removal · retry");
        }
        if self
            .space
            .load::<retention::Retention>("retention")?
            .is_some()
        {
            status.push("Pending block storage · retry");
        }
        if self.space.load::<Vec<library::Write>>("uploads")?.is_some() {
            status.push("Pending private saves · retry");
        }
        let location = match self.page.as_str() {
            "library" => FileLocation::Library,
            "local" => FileLocation::Local,
            "received" => FileLocation::Received,
            "shares" => FileLocation::Shares,
            _ => anyhow::bail!("unknown collection"),
        };
        Ok(FilePage {
            location,
            offline: self.offline,
            visitor: self.visitor(),
            count: visible.len().try_into()?,
            selected: entries.get(self.selected).map(|e| e.target.clone()),
            entries,
            status: status.join(" · "),
        })
    }
}

impl super::Desktop {
    pub(super) fn run_file_request(&mut self, instance: u64, request: FileRequest, keyboard: bool) {
        if self.page.instance != instance
            || !self
                .page
                .guest
                .as_ref()
                .is_some_and(|g| g.live() && g.waiting())
        {
            return;
        }
        // Returning to the alternate screen hides the trusted console. Keep
        // details, receipts and errors visible until the reader is finished.
        use FileAction::*;
        let mut review = !matches!(
            request.action,
            Play | Browse
                | Unlock
                | Library
                | Shares
                | Local
                | Received
                | Next
                | Previous
                | Select
                | Refresh
                | Search
                | Reindex
        );
        let step = match request.action {
            Play => Step::Play,
            Browse => Step::BrowseFiles,
            Unlock | Setup => Step::UnlockFiles,
            Select => Step::SelectFile,
            _ => Step::FileRequest,
        };
        let trace = self
            .library
            .action(self.page.guest.as_ref().map(|g| &g.pin), step)
            .with_page(self.page.instance);
        let action = request.action;
        let mut permission = Permission::for_request(self.playground, action);
        let result = self.file_operation(request, &trace, &mut permission);
        if self.inspector.is_some() {
            self.reconcile_storage();
        }
        if let Some(count) = permission.0 {
            for _ in 0..count.get() {
                self.log_permission(&format!("Files {action:?}"));
            }
        }
        match result {
            Ok((outcome, status)) => {
                trace.finish(status);
                self.send(false, super::Input::Reply(outcome));
            }
            Err(error) => {
                trace.finish(Observed::Unknown);
                report!("Unavailable · {error:#}");
                review = true;
                self.page.files = None;
                self.refuse("Unavailable");
            }
        }
        if keyboard && (review || !self.notice.is_empty()) {
            let _ = Question::Return.ask();
        }
    }

    fn file_operation(
        &mut self,
        request: FileRequest,
        trace: &Trace,
        permission: &mut Permission,
    ) -> Result<(super::Outcome, Observed)> {
        let mut status = Observed::Acknowledged;
        use super::policy::Verb;
        let config = self
            .library
            .work
            .as_mut()
            .and_then(|w| w.files.as_mut())
            .context("choose a network")?;
        let page = &mut self.page;
        let guest = page.guest.as_mut().context("closed application")?;
        let target = request
            .target
            .as_ref()
            .map(|item| {
                guest
                    .resolve(item)
                    .cloned()
                    .context("expired file reference")
            })
            .transpose()?;
        let original = page.invocation.as_ref().and_then(|v| v.original.as_ref());
        let picker = page
            .invocation
            .as_ref()
            .is_some_and(|v| v.action.verb == Verb::Pick);
        match request.action {
            FileAction::Browse => {
                ensure!(
                    target.is_none() && page.invocation.is_none() && page.files.is_none(),
                    "unexpected file request"
                );
                let desk = config.open(guest, request.action, None, false, permission, trace)?;
                guest.revoke_all();
                let mut entries = vec![];
                for personal in desk.library.iter().take(32) {
                    let revision = config.reference(&personal.pin);
                    entries.push(app_runtime::Entry {
                        target: guest.bind(SCHEMA.into(), revision),
                        label: format!("{} r{}", personal.entry.name, personal.pin.revision),
                    });
                }
                return Ok((super::Outcome::Entries(entries), status));
            }
            FileAction::Unlock | FileAction::Setup => {
                ensure!(
                    target.as_ref() == original && page.files.is_none(),
                    "mismatched file selection"
                );
                let selected = original
                    .map(|r| config.resolve(r).context("unknown file"))
                    .transpose()?;
                let desk =
                    config.open(guest, request.action, selected, picker, permission, trace)?;
                page.files = Some(Box::new(desk));
            }
            action => {
                let desk = page.files.as_mut().context("open library first")?;
                desk.account.network = desk.account.network.observed(trace);
                desk.permission = std::mem::take(permission);
                let result = desk.request(action, target.as_ref());
                *permission = std::mem::take(&mut desk.permission);
                if let Err(e) = result {
                    status = Observed::Unknown;
                    report!("Unavailable · {e:#}");
                    self.notice = "File request failed or declined";
                }
            }
        }
        let desk = page.files.as_mut().context("closed library")?;
        let snapshot = desk.snapshot(config, guest)?;
        if let Some(recording) = desk.recording.take() {
            ensure!(
                self.activity
                    .present(page, super::activity::Selection::File(recording)),
                "playback unavailable"
            );
        }
        Ok((super::Outcome::Files(snapshot), status))
    }
}

#[test]
fn playground_files_require_disposable_mode_and_a_safe_request() {
    use FileAction::*;
    for action in [Unlock, Setup, Browse, Play, Verify, Save, Download] {
        assert!(Permission::for_request(false, action).0.is_none());
        let auto = Permission::for_request(true, action);
        auto.confirm("Private file name").unwrap();
        assert_eq!(auto.0.unwrap().get(), 1);
    }
    for action in [
        Replace,
        Withdraw,
        Remove,
        Share,
        Link,
        OpenLink,
        CreateShare,
    ] {
        assert!(Permission::for_request(true, action).0.is_none());
    }
}
