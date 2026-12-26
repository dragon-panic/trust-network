//! Import only a caller-selected revision. A separate IDS record owns the
//! published bytes, with no private link, file name, grant or key.
use super::*;
use app_runtime::publications::{AcceptedWork, WorkSource, WriteWork};
use serde::{Deserialize, Serialize};
use trust_network::{
    public::Release,
    publications::{Draft, work},
    resources::{Content, Item},
};

const LIMIT: u64 = 128 << 20;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Slot {
    pub(super) entry_id: String,
    pub(super) name: String,
}

pub(in crate::desktop) struct Prepared {
    slot: Slot,
    source: String,
    preview: Option<String>,
    draft: Draft,
    stock: Option<streams::Stock>,
}

pub(in crate::desktop) struct Post {
    change: decisions::Change,
    accepted: AcceptedWork,
    text: String,
}

impl Post {
    pub(super) fn show(&self, a: &Access<'_>, rows: &mut Vec<String>) {
        rows.push("Work accepted.".into());
        self.change.show(a, rows);
        rows.push(self.text.clone());
    }

    pub(super) fn decline(mut self) -> AcceptedWork {
        self.accepted.status = "Work accepted. Public release declined".into();
        self.accepted
    }
}

impl Prepared {
    pub(super) fn show(&self, a: &Access<'_>, rows: &mut Vec<String>) -> Result<()> {
        let record = &self.draft.record;
        let bytes = match &record.content {
            Content::Value(bytes) => bytes.as_slice(),
            Content::MerkleV1 { root, .. } => {
                rows.push(format!("New encrypted root {root}"));
                self.draft.stream.as_deref().context("missing source")?
            }
            _ => anyhow::bail!("missing public layout"),
        };
        rows.push(format!("Sign a separate work at {} r{} from {}? The IDS can read this copy. Source permissions stay unchanged. Storage and public release are separate.",
            a.uri(Link::Address {item:record.item, schema:record.schema.clone()}), record.revision,self.source));
        if let Some(preview) = &self.preview {
            rows.extend(preview.lines().map(str::to_owned));
        }
        rows.push(describe(&record.schema, bytes)?);
        rows.push(format!(
            "Proposed record {}",
            self.draft.approval(a.issuer())?
        ));
        Ok(())
    }
}

pub(super) fn check_size(record: &Signed<Record>) -> Result<()> {
    ensure!(work::size(&record.body)? <= LIMIT, "work too large");
    Ok(())
}

pub(super) fn describe(schema: &str, bytes: &[u8]) -> Result<String> {
    let detail = match schema {
        work::POST => std::str::from_utf8(bytes)?.to_owned(),
        work::MARKDOWN => {
            let text = std::str::from_utf8(bytes)?;
            let preview: String = text.chars().take(2000).collect();
            if preview.len() < text.len() {
                format!("{preview} [preview ends here]")
            } else {
                preview
            }
        }
        work::JPEG | work::PNG => "Complete photo including any embedded metadata".into(),
        _ => "Complete original file including any embedded metadata".into(),
    };
    Ok(format!(
        "{schema} · {} bytes · SHA-256 {} · {detail}",
        bytes.len(),
        Address::of(bytes)
    ))
}

fn file_schema(name: &str) -> &'static str {
    match name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("md" | "markdown") => work::MARKDOWN,
        Some("jpg" | "jpeg") => work::JPEG,
        Some("png") => work::PNG,
        Some("webm") => work::WEBM,
        _ => work::FILE,
    }
}

impl Access<'_> {
    fn work_item(&self, w: &WriteWork) -> Result<Item> {
        let link = self.address(&w.destination)?;
        ensure!(
            matches!(link, Link::Address { .. })
                && link.schema() == sdk::SCHEMA
                && link.item().collection.subject == self.subject(),
            "choose your publications collection"
        );
        work::item(link.item(), &w.entry_id, &w.name)
    }

    fn source(&self, token: &app_runtime::Item) -> Result<&Exact> {
        let revision = self.page.resolve(token).context("expired selection")?;
        ensure!(
            revision.owner == self.page.context && token.schema == revision.schema,
            "wrong context"
        );
        match revision.schema.as_str() {
            "text/plain" => {
                ensure!(
                    self.page.guest.as_ref().is_some_and(
                        |guest| guest.permits(app_runtime::admission::Operation::ReadText)
                    ),
                    "undeclared text read"
                );
                self.work.notes.as_ref().context("notes")?.target(revision)
            }
            super::super::files::SCHEMA => self
                .work
                .files
                .as_ref()
                .and_then(|f| f.resolve(revision))
                .context("file"),
            _ => anyhow::bail!("unsupported selection"),
        }
    }

    pub(super) fn preview_work(&self, w: &WriteWork, rows: &mut Vec<String>) -> Result<()> {
        let item = self.work_item(w)?;
        rows.push(format!("Entry {} · reference {}", w.entry_id, w.name));
        match &w.source {
            WorkSource::Text(text) => {
                let draft = work::prepare(item, w.expected, work::POST, text.as_bytes().to_vec())?;
                rows.push("Save this post? The provider can read it.".into());
                if w.publish.is_some() {
                    rows.push("Check feed and work server locations before saving.".into());
                    rows.push("You approve publishing separately.".into());
                } else {
                    rows.push("This save does not publish the post.".into());
                }
                rows.push(format!(
                    "Sign post {} r{} for the assigned IDS?",
                    self.uri(Link::Address {
                        item,
                        schema: work::POST.into()
                    }),
                    draft.record.revision
                ));
                rows.push(text.clone());
                if w.publish.is_some_and(|expected| expected > 0) {
                    rows.push("After acceptance, check the current release with the public authorities for review.".into());
                }
                rows.push(format!(
                    "Proposed record {}",
                    draft.approval(self.issuer())?
                ));
            }
            WorkSource::Selected(token) | WorkSource::Rendition(token) => {
                ensure!(w.publish.is_none(), "review this copy first");
                let pin = self.source(token)?;
                if matches!(&w.source, WorkSource::Rendition(_)) {
                    ensure!(
                        token.schema == super::super::files::SCHEMA,
                        "choose a photograph"
                    );
                    app_runtime::helper::Helper::Decoder.check()?;
                    rows.push("Flatten a JPEG or PNG to visible pixels on white, up to 960 x 720. The new PNG omits original metadata.".into());
                }
                rows.push(format!("Read the selected original {} and prepare a separate copy for review? Check any predecessor at the IDS. No write.", self.uri(Link::Revision(pin.clone()))));
                if token.schema == super::super::files::SCHEMA {
                    let files = self.work.files.as_ref().context("Files")?;
                    ensure!(
                        self.supplier().is_some(),
                        "select a supplier for public files"
                    );
                    rows.push(format!("Unlock this file and allow zero-price block requests to {:?}. Filename and private keys remain local.",files.options.suppliers));
                }
            }
        }
        Ok(())
    }

    pub(super) fn write_work(&self, w: WriteWork) -> Result<Reply> {
        let item = self.work_item(&w)?;
        let flatten = matches!(&w.source, WorkSource::Rendition(_));
        let slot = Slot {
            entry_id: w.entry_id,
            name: w.name,
        };
        match w.source {
            WorkSource::Text(text) => {
                let draft = work::prepare(item, w.expected, work::POST, text.as_bytes().to_vec())?;
                let (pin, assignment) = self.submit_record(draft, None, Some(slot.clone()))?;
                let mut accepted =
                    self.accepted(slot, pin.clone(), "Work accepted. Release is separate");
                if let Some(expected) = w.publish {
                    let Ok(change) = self.publication(
                        assignment,
                        expected,
                        Release {
                            pin,
                            material: None,
                        },
                    ) else {
                        accepted.status = "Work accepted. Public decision could not be verified. No release requested.".into();
                        return Ok(Reply::Work(accepted));
                    };
                    return Ok(Reply::Confirm(Request::Post(Box::new(Post {
                        accepted,
                        change,
                        text,
                    }))));
                }
                Ok(Reply::Work(accepted))
            }
            WorkSource::Selected(token) | WorkSource::Rendition(token) => {
                let pin = self.source(&token)?;
                let (label, schema, bytes) = if token.schema == "text/plain" {
                    let revision = self.page.resolve(&token).context("expired selection")?;
                    let package = &self.page.guest.as_ref().context("expired publisher")?.pin;
                    let op = crate::desktop::Operation {
                        package: package.clone(),
                        context: self.page.context,
                        instance: self.page.instance,
                        resource: revision.clone(),
                        verb: "read",
                    };
                    let ticket = self.library.rules.ticket(self.library.key(&op)?)?;
                    let trace = self
                        .library
                        .action(Some(package), trust_network::activity::Operation::Read)
                        .with_page(self.page.instance);
                    let text = self
                        .work
                        .notes
                        .as_ref()
                        .context("notes")?
                        .read(package, revision, &trace, &ticket)?;
                    ("Note".to_owned(), work::POST, text.into_bytes())
                } else {
                    let (name, bytes) = self
                        .work
                        .files
                        .as_ref()
                        .context("Files")?
                        .copy_for_publication(pin)?;
                    let schema = file_schema(&name);
                    (name, schema, bytes)
                };
                ensure!(bytes.len() as u64 <= LIMIT, "work too large");
                let (schema, bytes, preview) = if flatten {
                    ensure!(
                        matches!(schema, work::JPEG | work::PNG),
                        "choose a photograph"
                    );
                    let (png, preview) = crate::media::rendition(&bytes, schema == work::PNG)?;
                    (work::PNG, png, Some(preview))
                } else {
                    (schema, bytes, None)
                };
                let mut draft = work::prepare(item, w.expected, schema, bytes)?;
                let stock = if draft.stream.is_some() {
                    Some(self.build_stock(&mut draft)?)
                } else {
                    None
                };
                let source = format!("{label} · {}", self.uri(Link::Revision(pin.clone())));
                Ok(Reply::Confirm(Request::SignWork(Box::new(Prepared {
                    slot,
                    source,
                    preview,
                    draft,
                    stock,
                }))))
            }
        }
    }

    pub(super) fn sign_work(&self, prepared: Prepared) -> Result<Reply> {
        let (pin, _) =
            self.submit_record(prepared.draft, prepared.stock, Some(prepared.slot.clone()))?;
        Ok(Reply::Work(self.accepted(
            prepared.slot,
            pin,
            "Work accepted. Release is separate",
        )))
    }

    pub(super) fn accepted(&self, slot: Slot, pin: Exact, status: &str) -> AcceptedWork {
        AcceptedWork {
            entry_id: slot.entry_id,
            name: slot.name,
            revision: pin.revision,
            address: self.uri(Link::Revision(pin)),
            status: status.into(),
        }
    }

    pub(super) fn publish_post(&self, mut post: Post) -> Result<Reply> {
        post.accepted.status = match self.decide(post.change) {
            Ok(sequence) => format!("Post public at sequence {sequence}"),
            Err(e) if e.is::<decisions::PlacementUnavailable>() => {
                post.accepted.status = "Post saved. No release sent. Use Release or restore exact edition with the saved address.".into();
                return Ok(Reply::Unreleased(post.accepted));
            }
            Err(e) => return Err(e),
        };
        Ok(Reply::Work(post.accepted))
    }
}
