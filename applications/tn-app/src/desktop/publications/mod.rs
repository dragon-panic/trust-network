//! One instance proposes a publication operation. Resolve its selections
//! locally and bind the answer to the exact preview still on screen.
mod decisions;
mod editor;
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
    agent::Persona,
    profiles,
    public::{History, Proof},
    publications::{self as sdk, Client, Document},
    resources::{Exact, Link, Record, address::ResourceAddress},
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
    SignWork(Box<works::Prepared>),
    Post(Box<works::Post>),
    OpenWork(Box<reader::OpenWork>),
    Club(Box<trust_network::community::Issue>),
    Read(Read),
    Placement(Box<trust_network::resolution::Assignment>, Address),
    Stream(Box<streams::Stream>),
    Retain(Box<streams::Retention>),
    Release(Box<streams::Preview>),
    Linked(Edit),
    EditApproved(Edit),
    Refresh(Box<reader::Refresh>),
}

pub(super) struct Prompt {
    instance: u64,
    request: Request,
    rows: Vec<String>,
}

struct Access<'a> {
    client: Client<'a, Persona>,
    offline: bool,
    space: Space,
    work: &'a Work,
    page: &'a Page,
    export: Option<&'a Path>,
}

enum Reply {
    Named(files::Named),
    Present(super::activity::Selection, String),
    Work(app_runtime::publications::AcceptedWork),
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
            export: self.export.as_deref(),
        })
    }

    pub(super) fn propose_publication(&mut self, request: Request) {
        if let Request::Read(Read::Page(page)) = request {
            return self.show_publication_page(page);
        }
        let build = || -> Result<_> {
            let a = self.publications()?;
            let request = match request {
                Request::Edit(Edit::Submit(s)) if a.foreign(&s)? => {
                    Request::Linked(Edit::Submit(s))
                }
                r => r,
            };
            let rows = a.preview(&request)?;
            Ok((request, rows))
        };
        let Ok((request, rows)) = build() else {
            return self.refuse("Unavailable");
        };
        let prompt = Prompt {
            instance: self.page.instance,
            request,
            rows: rows.clone(),
        };
        self.review_publication(prompt, rows);
    }

    fn show_publication_page(&mut self, n: u32) {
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
                    label: format!("{} / {}", entry.id, r.name),
                })
                .collect();
            session.visible = choices.len();
            Outcome::Edition((text, choices))
        } else {
            Outcome::Content(text)
        };
        self.send(false, Input::Reply(outcome));
    }

    pub(super) fn decline_publication(&mut self, prompt: Prompt) {
        if prompt.instance == self.page.instance
            && let Request::Post(post) = prompt.request
        {
            self.send(false, Input::Reply(Outcome::Work(post.decline())));
        } else {
            self.refuse("Denied");
        }
    }

    pub(super) fn accept_publication(&mut self, prompt: Prompt) {
        if self.page.instance != prompt.instance {
            return self.refuse("Denied");
        }
        let run = || -> Result<Reply> {
            let a = self.publications()?;
            let _lock = a.space.lock()?;
            a.client.signer.check()?;
            ensure!(
                a.preview(&prompt.request)? == prompt.rows,
                "changed proposal"
            );
            match prompt.request {
                Request::Edit(edit) => a.edit(edit),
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
                Request::Refresh(r) => a.refresh(*r),
                Request::Placement(assignment, digest) => {
                    a.client.disclose(
                        trust_network::resources::Collection {
                            subject: a.subject(),
                            collection: assignment.collection,
                        },
                        digest,
                    )?;
                    Ok(Reply::Text("Placement disclosed".into()))
                }
            }
        };
        let result = run();
        let mut selection = None;
        let mut named = None;
        let mut choice_pages = 0;
        let text = match result {
            Ok(Reply::Work(accepted)) => {
                self.send(false, Input::Reply(Outcome::Work(accepted)));
                return;
            }
            Ok(Reply::Confirm(next)) => return self.propose_publication(next),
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
                    return self.refuse("Failed");
                }
                status
            }
            Ok(Reply::Text(status)) => status,
            Err(_) => {
                let pending = self.publications().is_ok_and(|a| a.pending());
                return self.refuse(if pending { "Indeterminate" } else { "Failed" });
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
        self.show_publication_page(1);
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
            Request::SignWork(prepared) => prepared.show(self, &mut rows)?,
            Request::Post(post) => post.show(&mut rows),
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
            Request::Release(preview) => preview.show(&mut rows)?,
            Request::Refresh(r) => self.preview_refresh(r, &mut rows)?,

            Request::Read(read) => self.preview_read(read, &mut rows)?,
            Request::Placement(assignment, _) => {
                rows.extend([
                    "Disclose this collection and its locator to the public?".into(),
                    format!(
                        "Collection {} assignment r{}",
                        assignment.collection, assignment.revision
                    ),
                    format!(
                        "Provider {} key {}",
                        assignment.locator.ids.id,
                        Address::of(&assignment.locator.ids.key)
                    ),
                    format!("Contact {:?}", assignment.locator.access_point),
                ]);
            }
        }
        Ok(rows
            .into_iter()
            .map(|row| row.escape_default().to_string())
            .collect())
    }

    fn observe(&self, link: &Link, directory: Option<(Id, u64)>) -> Result<Proof> {
        ensure!(!self.offline, "offline");
        let observation = self.client.observe(link, directory)?;
        let mut history: History = self.space.load("history")?.unwrap_or_default();
        let proof = observation.accept(&mut history, now()?)?;
        self.space.save("history", &history)?;
        Ok(proof)
    }
}
fn now() -> Result<u64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs())
}
