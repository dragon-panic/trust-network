//! One instance proposes a publication operation. Resolve its selections
//! locally and bind the answer to the exact preview still on screen.
mod editor;
mod reader;
use super::{Desktop, Input, Outcome, Page, work::Work};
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
    opened: Vec<(Exact, Document)>,
}

pub(super) enum Request {
    Edit(Edit),
    Read(Read),
    Placement(Box<trust_network::resolution::Assignment>, Address),
    Release(Box<(app_runtime::publications::Decision, Document)>),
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
            format!("Page {n}/{} {part}", pages.len())
        } else {
            part.clone()
        };
        self.send(false, Input::Reply(Outcome::Content(text)));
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
                Request::Read(read) => a.read(read),
                Request::Linked(edit) => Ok(Reply::Confirm(Request::EditApproved(edit))),
                Request::EditApproved(edit) => a.edit(edit),
                Request::Release(preview) => {
                    let (decision, _) = *preview;
                    let proof = a
                        .client
                        .release(a.exact(&decision.address)?, decision.expected)?;
                    Ok(Reply::Text(format!(
                        "Public release sequence {}",
                        proof.observation.body.sequence
                    )))
                }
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
        let session = &mut self.page.publications;
        let text = match result {
            Ok(Reply::Confirm(next)) => return self.propose_publication(next),
            Ok(Reply::Review(signed)) => {
                session.review = Some(signed);
                "Signed review ready for this exact revision".into()
            }
            Ok(Reply::Document(pin, doc, status)) => {
                if !session.opened.iter().any(|(p, _)| p == &pin) {
                    if session.opened.len() >= 8 {
                        session.opened.remove(0);
                    }
                    session.opened.push((pin, doc));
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
        session.pages.clear();
        let mut part = String::new();
        for c in text.chars() {
            if part.len() >= 768 {
                session.pages.push(std::mem::take(&mut part));
            }
            part.push(c);
        }
        session.pages.push(part);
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
            Request::Release(preview) => {
                let (decision, document) = preview.as_ref();
                rows.push(format!(
                    "Release or restore {} to everyone after sequence {}?",
                    decision.address, decision.expected
                ));
                rows.push("All references become public. Copies may survive withdrawal.".into());
                rows.push(serde_json::to_string(document)?);
            }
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
