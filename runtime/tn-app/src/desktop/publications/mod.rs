//! One instance proposes a publication operation. Resolve its selections
//! locally and bind the answer to the exact preview still on screen.
mod composer;
pub(super) use composer::{Gesture, spanish};
mod decisions;
mod discovery;
mod editor;
mod feed;
mod reader;
mod streams;
mod works;
use super::{Desktop, Input, Outcome, Page, files, work::Work};
use crate::storage::Space;
use anyhow::{Context, Result, ensure};
use app_runtime::publications::{EditionRequest as Edit, ReadingRequest as Read};
use std::path::Path;
use trust_network::{
    Address, Credential, Id, Signed, Signer,
    activity::{Operation, Outcome as Observed, Recipient, Rule, Scope, Trace},
    agent::Persona,
    profiles,
    public::{History, Proof},
    publications::{self as sdk, Client, Document},
    resources::{Exact, Item, Link, Record, address::ResourceAddress},
};

#[derive(Default)]
pub(super) struct Session {
    review: Option<Signed<Record>>,
    pages: Vec<String>,
    selection: Option<Exact>,
    named: Option<files::Named>,
    choice_base: u32,
    first: usize,
    visible: usize,
    opened: Vec<(Exact, Document)>,
}

pub(super) enum Request {
    Edit(Edit),
    Personal(Box<feed::Post>),
    SignWork(Box<works::Prepared>),
    Post(Box<works::Post>),
    OpenWork(Box<reader::OpenWork>),
    Club(Box<trust_network::community::Issue>),
    Read(Read),
    Discovery(Box<discovery::Discovery>),
    Stream(Box<streams::Stream>),
    Retain(Box<streams::Retention>),
    Release(Box<streams::Preview>),
    Suspend(Box<decisions::Change>),
    Linked(Edit),
    EditApproved(Edit),
    Refresh(Box<reader::Refresh>),
}

impl Request {
    fn operation(&self) -> Option<Operation> {
        Some(match self {
            Self::Read(Read::Refresh(_)) | Self::Refresh(_) => Operation::Refresh,
            Self::Read(Read::Historical(_)) => Operation::Historical,
            Self::Read(Read::Follow(_)) => Operation::Follow,
            Self::Read(Read::Public(_)) => Operation::ReadPublic,
            Self::Read(Read::OpenReference(_)) => Operation::OpenReference,
            Self::OpenWork(work) if work.max_age.is_none() => Operation::Historical,
            Self::OpenWork(_) => Operation::ReadPublic,
            Self::Personal(post) => post.operation(),
            Self::Edit(Edit::SetupFeed(_)) => Operation::CheckPublication,
            Self::Edit(Edit::Disclose(address)) if composer::reveal(address).is_some() => {
                Operation::CheckPublication
            }
            Self::Edit(Edit::Work(_)) | Self::SignWork(_) => Operation::SaveWork,
            Self::Edit(Edit::Submit(_))
            | Self::Linked(_)
            | Self::EditApproved(_)
            | Self::Stream(_) => Operation::SaveEdition,
            Self::Edit(Edit::Review(_)) => Operation::ReviewTarget,
            Self::Edit(Edit::Reconcile) => Operation::CheckPublication,
            Self::Edit(Edit::Disclose(_)) | Self::Discovery(_) => Operation::DisclosePlacement,
            Self::Edit(Edit::Release(_) | Edit::Suspend(_))
            | Self::Post(_)
            | Self::Release(_)
            | Self::Suspend(_) => Operation::Release,
            _ => return None,
        })
    }
}

pub(super) struct Prompt {
    trace: Trace,
    instance: u64,
    request: Request,
    rows: Vec<String>,
    spanish: Option<Vec<String>>,
}

impl Prompt {
    pub(super) fn playground_permission(&self) -> Option<&'static str> {
        match &self.request {
            Request::Read(Read::Extract(_)) => None,
            Request::Read(Read::Save(_)) => Some("Save publication copy"),
            Request::Read(Read::Follow(_) | Read::Mark(_)) => Some("Update reading list"),
            Request::Read(_) | Request::Refresh(_) | Request::OpenWork(_) => {
                Some("Read publication")
            }
            Request::Edit(Edit::SetupFeed(_)) => Some("Set up feed"),
            Request::Edit(Edit::Disclose(_)) | Request::Discovery(_) => {
                Some("Review or disclose placement")
            }
            Request::Edit(Edit::Work(_) | Edit::Submit(_))
            | Request::SignWork(_)
            | Request::EditApproved(Edit::Submit(_))
            | Request::Stream(_) => Some("Save publication"),
            // The initial public gesture goes straight to SaveWork. A
            // second SaveWork review means the feed destination changed.
            Request::Personal(post) if post.operation() == Operation::SaveWork => None,
            Request::Personal(_)
            | Request::Post(_)
            | Request::Release(_)
            | Request::Edit(Edit::Release(_)) => Some("Publish on sample network"),
            _ => None,
        }
    }

    pub(super) fn localized(&self, language: &str) -> Option<(&[String], &'static str)> {
        let spanish = self.spanish.as_deref()?;
        Some(if language == "es" {
            (spanish, "es")
        } else {
            (&self.rows, "en")
        })
    }

    pub(super) fn directory(&self) -> bool {
        match &self.request {
            Request::Refresh(r) => r.q.public && !r.q.directory.is_empty(),
            Request::Read(Read::Public(q)) => !q.directory.is_empty(),
            _ => false,
        }
    }
    fn decision(&self, allowed: bool) {
        let (operation, scope) = match &self.request {
            Request::Personal(post) if post.operation() == Operation::SaveEdition => {
                self.trace.permission(
                    Operation::SaveEdition,
                    Scope::Session,
                    Rule::Confirmation,
                    allowed,
                );
                (Operation::Release, Scope::Session)
            }
            Request::Read(Read::Refresh(_)) => (Operation::OpenFollow, Scope::Session),
            Request::Refresh(r) => (Operation::Refresh, Scope::item(r.follow.source)),
            r => match r.operation() {
                Some(op) => (op, Scope::Session),
                None => return,
            },
        };
        self.trace
            .permission(operation, scope, Rule::Confirmation, allowed);
        if !allowed {
            self.trace.finish(Observed::Refused);
        }
    }
}

struct Access<'a> {
    client: Client<'a, Persona>,
    offline: bool,
    space: Space,
    work: &'a Work,
    library: &'a super::Library,
    page: &'a Page,
    export: Option<&'a Path>,
}

enum Reply {
    DiscoveryFailed,
    Configured,
    Named(files::Named),
    Present(super::activity::Selection, String),
    Work(app_runtime::publications::AcceptedWork),
    Unreleased(app_runtime::publications::AcceptedWork),
    Article(String),
    Address(String),
    Text(String),
    Confirm(Request),
    Review(Signed<Record>),
    Document(Exact, Document, String),
}

impl Desktop {
    fn publications(&self) -> Result<Access<'_>> {
        let work = self.library.work.as_ref().context("choose a network")?;
        let settings = work.files.as_ref().context("select a persona")?;
        let signer = settings.signer.as_deref().context("visitor")?;
        let guest = self.page.guest.as_ref().context("no guest")?;
        ensure!(
            guest.live() && guest.waiting() && self.page.context == self.context,
            "inactive"
        );
        let network = &settings.network;
        Ok(Access {
            client: Client { network, signer },
            offline: settings.options.offline,
            space: work
                .store
                .scope(network.issuer, signer.id(), "desktop/publications-v1")?,
            work,
            page: &self.page,
            library: &self.library,
            export: self.export.as_deref(),
        })
    }

    pub(super) fn propose_edition(&mut self, edit: Edit, gesture: Option<Gesture>) {
        let Edit::Work(w) = edit else {
            return self.propose_publication(Request::Edit(edit));
        };
        if !w.entry_id.is_empty() {
            return self.propose_publication(Request::Edit(Edit::Work(w)));
        }
        let build = || -> Result<_> {
            let a = self.publications()?;
            let post = a.composer(w, gesture.context("missing public action")?)?;
            let direct = post.direct(&a)?;
            let request = Request::Personal(Box::new(post));
            let rows = a.preview(&request)?;
            Ok((request, rows, direct))
        };
        let Ok((request, rows, direct)) = build() else {
            self.refuse("Denied");
            self.notice = "Post unavailable. Check the selected feed and draft.";
            return;
        };
        // The participant has already chosen the host's explicit public
        // action. Recovery or a changed destination gets a new review.
        if !direct {
            return self.propose_publication(request);
        }
        let trace = self
            .library
            .action(
                self.page.guest.as_ref().map(|g| &g.pin),
                Operation::SaveWork,
            )
            .with_page(self.page.instance);
        self.accept_publication(Prompt {
            trace,
            instance: self.page.instance,
            request,
            rows,
            spanish: None,
        });
    }

    pub(super) fn propose_publication(&mut self, request: Request) {
        if let Request::Read(Read::Page(page)) = request {
            return self.show_publication_page(page, None);
        }
        let trace = request
            .operation()
            .zip(self.page.guest.as_ref())
            .map(|(op, guest)| {
                self.library
                    .action(Some(&guest.pin), op)
                    .with_page(self.page.instance)
            })
            .unwrap_or_default();
        self.continue_publication(request, trace);
    }

    // A refresh has separate approvals for opening the private value and
    // disclosing the target. Both belong to the same initiating action.
    fn continue_publication(&mut self, request: Request, trace: Trace) {
        let hint = match &request {
            Request::Edit(Edit::Review(_)) => "Review needs an exact revision in Target address",
            Request::Edit(Edit::Release(_)) => "Use your exact revision in Public decision address",
            Request::Edit(Edit::Submit(s)) if s.title.trim().is_empty() => {
                "Enter a Title before Preview edition"
            }
            Request::Edit(Edit::Work(w)) if w.entry_id.is_empty() => {
                "Enter a post and select a network"
            }
            Request::Edit(Edit::Work(w))
                if !trust_network::resources::relation_name(&w.entry_id)
                    || !trust_network::resources::relation_name(&w.name) =>
            {
                "Entry ID and Reference name need 1-64 letters, digits or ._-"
            }
            Request::Edit(Edit::Work(_)) => {
                "Check Destination (home), Post and Expected work revision"
            }
            Request::Edit(Edit::Reconcile) => "No submission available to check in this profile",
            _ => "Unavailable",
        };
        let build = || -> Result<_> {
            let a = self.publications()?;
            let request = match request {
                Request::Edit(Edit::Work(w)) if w.entry_id.is_empty() => {
                    anyhow::bail!("missing public action")
                }
                Request::Edit(Edit::Submit(s)) if a.foreign(&s)? => {
                    Request::Linked(Edit::Submit(s))
                }
                r => r,
            };
            let rows = a.preview(&request)?;
            let spanish = a.spanish_review(&request);
            Ok((request, rows, spanish))
        };
        let Ok((request, rows, spanish)) = build() else {
            trace.finish(Observed::LocalFailure);
            self.refuse("Unavailable");
            self.notice = hint;
            return;
        };
        let prompt = Prompt {
            trace,
            instance: self.page.instance,
            request,
            rows: rows.clone(),
            spanish,
        };
        self.review_publication(prompt, rows);
    }

    fn show_publication_page(&mut self, n: u32, article: Option<&Trace>) {
        let pages = &self.page.publications.pages;
        let Some(part) = n.checked_sub(1).and_then(|i| pages.get(i as usize)) else {
            return self.refuse("Unavailable");
        };
        let text = if pages.len() > 1 {
            format!("Page {n}/{}\n{part}", pages.len())
        } else {
            part.clone()
        };
        let session = &mut self.page.publications;
        let Some(base) = session
            .choice_base
            .checked_add(session.visible as u32)
            .filter(|b| *b <= u32::MAX - 1008)
        else {
            return self.refuse("Reopen Reader");
        };
        session.choice_base = base;
        session.visible = 0;
        session.first = (n as usize - 1) * 8;
        let outcome = if let Some(list) = &session.named {
            let choices: Vec<_> = list
                .members
                .iter()
                .skip(session.first)
                .take(8)
                .enumerate()
                .map(|(i, m)| app_runtime::Shortcut {
                    id: base + i as u32 + 1,
                    label: m.name.clone(),
                })
                .collect();
            session.visible = choices.len();
            Outcome::Edition((text, choices))
        } else if let Some((_, doc)) = session
            .opened
            .iter()
            .find(|(pin, _)| Some(pin) == session.selection.as_ref())
        {
            let choices: Vec<_> = reader::references(doc)
                .skip(session.first)
                .take(8)
                .enumerate()
                .map(|(i, (entry, r))| app_runtime::Shortcut {
                    id: base + i as u32 + 1,
                    label: feed::label(entry, r),
                })
                .collect();
            session.visible = choices.len();
            Outcome::Edition((text, choices))
        } else {
            Outcome::Content(text)
        };
        let recipient = self
            .page
            .guest
            .as_ref()
            .map(|g| super::observe::guest(&g.pin));
        self.send_checked(false, Input::Reply(outcome), || {
            if let Some((trace, guest)) = article.zip(recipient) {
                trace.handoff(guest, trust_network::activity::Category::Text);
            }
        });
    }

    pub(super) fn decline_publication(&mut self, prompt: Prompt) {
        prompt.decision(false);
        if prompt.instance == self.page.instance
            && let Request::Post(post) = prompt.request
        {
            self.send(false, Input::Reply(Outcome::Work(post.decline())));
        } else if let Request::Personal(post) = &prompt.request {
            self.send(
                false,
                Input::Reply(Outcome::Content(post.cancelled().into())),
            );
        } else if matches!(prompt.request, Request::Discovery(_)) {
            self.refuse("Denied");
            self.notice = "Cancelled. No locations shared or content published.";
        } else {
            self.refuse("Denied");
        }
    }

    pub(super) fn accept_publication(&mut self, prompt: Prompt) {
        if self.page.instance != prompt.instance {
            prompt.decision(false);
            return self.refuse("Denied");
        }
        prompt.decision(true);
        let trace = prompt.trace;
        let result = self.watch_activity("Publication request", |desk| -> Result<Reply> {
            let mut a = desk.publications()?;
            let network;
            if trace.enabled() {
                network = a.client.network.observed(&trace);
                a.client.network = &network;
            }
            let _lock = a.space.lock()?;
            a.client.signer.check_observed(&trace)?;
            ensure!(
                a.preview(&prompt.request)? == prompt.rows
                    && a.spanish_review(&prompt.request) == prompt.spanish,
                "changed proposal"
            );
            match prompt.request {
                Request::Edit(edit) => a.edit(edit),
                Request::Personal(post) => a.personal(*post),
                Request::SignWork(prepared) => a.sign_work(*prepared),
                Request::Post(post) => a.publish_post(*post),
                Request::OpenWork(work) => a.open_work(*work),
                Request::Club(issue) => a.open_club(*issue),
                Request::Read(read) => a.read(read),
                Request::Linked(edit) => Ok(Reply::Confirm(Request::EditApproved(edit))),
                Request::EditApproved(edit) => a.edit(edit),
                Request::Stream(stream) => a.submit(stream.draft, Some(stream.stock)),
                Request::Retain(job) => a.retain(*job),
                Request::Release(preview) => a.release(*preview),
                Request::Suspend(change) => a.suspend(*change),
                Request::Refresh(r) => a.refresh(*r),
                Request::Discovery(plan) => a.make_discoverable(*plan),
            }
        });
        let mut selection = None;
        let mut named = None;
        let mut choice_pages = 0;
        let article = matches!(result, Ok(Reply::Article(_)));
        let text = match result {
            Ok(Reply::Configured) => {
                trace.finish(Observed::Acknowledged);
                self.page.focus = 0;
                self.send(false, Input::Reply(Outcome::Completed(None)));
                return;
            }
            Ok(Reply::DiscoveryFailed) => {
                trace.finish(Observed::Unknown);
                self.refuse("Failed");
                self.notice = "Some locations may be public. Nothing published. Retry to check.";
                return;
            }
            Ok(Reply::Unreleased(accepted)) => {
                trace.finish(Observed::LocalFailure);
                self.notice = "Post saved. No release sent. Retry with the saved address";
                self.send(false, Input::Reply(Outcome::Work(accepted)));
                return;
            }
            Ok(Reply::Address(value)) => {
                trace.finish(Observed::Acknowledged);
                self.send(false, Input::Reply(Outcome::Address(value)));
                return;
            }
            Ok(Reply::Work(accepted)) => {
                self.page.focus = 0;
                trace.finish(Observed::Acknowledged);
                self.send(false, Input::Reply(Outcome::Work(accepted)));
                return;
            }
            Ok(Reply::Confirm(next)) => return self.continue_publication(next, trace),
            Ok(Reply::Review(signed)) => {
                self.page.publications.review = Some(signed);
                "Signed review ready for this exact revision".into()
            }
            Ok(Reply::Named(list)) => {
                let status = format!(
                    "{} {} · r{} · publisher {} · expires {}",
                    if list.issue.is_some() {
                        "Club program"
                    } else {
                        "Named share"
                    },
                    list.title,
                    list.pin.revision,
                    list.pin.item.collection.subject,
                    list.through
                );
                choice_pages = list.members.len().div_ceil(8);
                named = Some(list);
                status
            }
            Ok(Reply::Document(pin, doc, status)) => {
                let session = &mut self.page.publications;
                choice_pages = reader::references(&doc).count().div_ceil(8);
                selection = Some(pin.clone());
                session.opened.retain(|(p, _)| p != &pin);
                if session.opened.len() >= 8 {
                    session.opened.remove(0);
                }
                session.opened.push((pin, doc));
                status
            }
            Ok(Reply::Present(media, status)) => {
                if !self.activity.present(&self.page, media) {
                    trace.finish(Observed::LocalFailure);
                    return self.refuse("Failed");
                }
                status
            }
            Ok(Reply::Text(status) | Reply::Article(status)) => status,
            Err(error) => {
                if let Some(missing) = error.downcast_ref::<decisions::PlacementUnavailable>() {
                    trace.finish(Observed::LocalFailure);
                    self.refuse("Failed");
                    self.notice = if missing.0 {
                        "Post location unavailable. No release sent"
                    } else {
                        "Publication location unavailable. No release sent"
                    };
                    return;
                }
                trace.finish(Observed::Unknown);
                let pending = self.publications().is_ok_and(|a| a.pending());
                if pending {
                    self.refuse("Indeterminate");
                    self.notice = "Unconfirmed. Check the last submission before retrying";
                } else {
                    self.refuse("Failed");
                }
                return;
            }
        };
        // Bound each reply independently of a streamed selection. Turning a
        // page only visits text already released to this instance.
        let session = &mut self.page.publications;
        session.selection = selection;
        session.named = named;
        session.pages.clear();
        let mut part = String::new();
        // Leave room for line breaks, UTF-8 boundaries, the page counter,
        // navigation and eight actions in a 64-control guest frame.
        let mut breaks = 0;
        for c in text.chars() {
            if part.len() >= 768 || breaks >= 6 {
                breaks = 0;
                session.pages.push(std::mem::take(&mut part));
            }
            breaks += usize::from(c == '\n');
            part.push(c);
        }
        session.pages.push(part);
        while session.pages.len() < choice_pages {
            session.pages.push("More references".into());
        }
        self.show_publication_page(1, article.then_some(&trace));
        trace.finish(Observed::Acknowledged);
    }
}

impl Access<'_> {
    fn issuer(&self) -> Credential {
        self.client.network.issuer
    }
    fn subject(&self) -> Id {
        self.client.signer.id()
    }
    fn address(&self, address: &str) -> Result<Link> {
        if address == "home" {
            Ok(sdk::home(self.issuer().id, self.subject()).link)
        } else {
            sdk::select(self.issuer().id, address)
        }
    }
    fn uri(&self, link: Link) -> String {
        ResourceAddress {
            network: Some(self.issuer().id),
            link,
        }
        .to_string()
    }
    fn exact(&self, address: &str) -> Result<Exact> {
        let Link::Revision(pin) = self.address(address)? else {
            anyhow::bail!("exact address required")
        };
        Ok(pin)
    }
    fn preview(&self, request: &Request) -> Result<Vec<String>> {
        let guest = self.page.guest.as_ref().context("inactive")?;
        let mut rows = vec![
            guest.pin.label(),
            format!(
                "Network {} key {}",
                self.issuer().id,
                Address::of(&self.issuer().key)
            ),
            format!("Persona {}", self.subject()),
        ];
        match request {
            Request::Edit(edit) | Request::EditApproved(edit) => {
                self.preview_edit(edit, &mut rows)?
            }
            Request::Linked(edit) => {
                rows.push("Disclose references to other identities in this proposal? Signing requires a separate decision.".into());
                self.preview_edit(edit, &mut rows)?;
            }
            Request::Personal(post) => post.show(self, &mut rows)?,
            Request::SignWork(prepared) => prepared.show(self, &mut rows)?,
            Request::Post(post) => post.show(self, &mut rows),
            Request::OpenWork(work) => self.preview_open(work, &mut rows)?,
            Request::Club(issue) => {
                ensure!(
                    !self.offline && issue.policy.through >= now()?,
                    "expired program"
                );
                rows.push(files::terms(&issue.policy));
                rows.push(format!("Request a key for {} and reveal the protected titles to this reader? No member downloads.",self.uri(Link::Revision(issue.pin.clone()))));
            }
            Request::Stream(stream) => stream.preview(self, &mut rows)?,
            Request::Retain(job) => job.preview(&mut rows)?,
            Request::Release(preview) => preview.show(self, &mut rows)?,
            Request::Suspend(change) => change.show(self, &mut rows),
            Request::Refresh(r) => self.preview_refresh(r, &mut rows)?,

            Request::Read(read) => self.preview_read(read, &mut rows)?,
            Request::Discovery(plan) => plan.show(&mut rows),
        }
        Ok(rows
            .into_iter()
            .map(|row| row.escape_default().to_string())
            .collect())
    }

    fn observe(&self, link: &Link, directory: Option<(Id, u64)>) -> Result<Proof> {
        ensure!(!self.offline, "offline");
        let ticket = directory
            .map(|_| {
                self.library
                    .directory_ticket(&self.page.guest.as_ref().context("expired reader")?.pin)
            })
            .transpose()?;
        let network = self.client.network;
        let signer = self.client.signer.observed(network.trace());
        let observation = Client {
            network,
            signer: &signer,
        }
        .observe(link, directory)?;
        if let Some(t) = ticket {
            t.check(None)?;
        }
        self.update_history(link.item(), |history| observation.accept(history, now()?))
    }

    fn update_history<T>(
        &self,
        item: Item,
        update: impl FnOnce(&mut History) -> Result<T>,
    ) -> Result<T> {
        let attempt = self.client.network.trace().attempt(
            Operation::CheckHistory,
            Recipient::Local,
            Scope::item(item),
        );
        let result = (|| {
            let mut history: History = self.space.load("history")?.unwrap_or_default();
            let value = update(&mut history)?;
            self.space.save("history", &history)?;
            Ok(value)
        })();
        attempt.finish(if result.is_ok() {
            Observed::Acknowledged
        } else {
            Observed::LocalFailure
        });
        result
    }
}
fn now() -> Result<u64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::{Home, Overlay};

    #[test]
    fn reflow_restarts_review_of_the_same_disclosure_and_restores_the_original() {
        let mut desk = Desktop::new(Home::None);
        desk.graphical = true;
        let rows = vec!["Original".to_string(); 7];
        let translated = vec!["Canal personal (predeterminado)".to_string(); 7];
        let prompt = Prompt {
            trace: Trace::default(),
            instance: desk.page.instance,
            request: Request::Edit(Edit::Disclose("home-link".into())),
            rows: rows.clone(),
            spanish: Some(translated.clone()),
        };
        desk.review_publication(prompt, rows.clone());
        let Some(Overlay::Dialog(dialog)) = &mut desk.overlay else {
            panic!("missing review")
        };
        dialog.focus = 6;
        assert!(dialog.reviewed(7));
        assert!(dialog.reflow("es", "en-US", true));
        assert_eq!(dialog.language, "es");
        assert_eq!(dialog.rows, translated);
        assert_eq!(dialog.focus, 0);
        assert!(!dialog.reviewed(7));
        dialog.focus = 6;
        assert!(!dialog.reflow("fr", "es-ES", true));
        assert_eq!(dialog.language, "en");
        assert_eq!(dialog.rows, rows);
        assert_eq!(dialog.focus, 0);
    }
}
