use super::*;
use app_runtime::publications::{CitationTarget, PublicationForm, Selection};
use serde::{Deserialize, Serialize};
use trust_network::{
    publications::{Draft, Entry, Form, Reference, Review},
    resolution::Assignment,
};

#[derive(Serialize, Deserialize)]
struct Pending {
    network: Credential,
    record: Signed<Record>,
    assignment: Assignment,
    package: super::super::Pin,
}

impl Access<'_> {
    fn prepare(&self, selection: &Selection) -> Result<(Document, Draft)> {
        let destination = self.address(&selection.destination)?;
        ensure!(
            matches!(destination, Link::Address { .. })
                && destination.schema() == sdk::SCHEMA
                && destination.item().collection.subject == self.subject(),
            "select your own publication"
        );
        let mut document = Document {
            title: selection.title.clone(),
            description: selection.description.clone(),
            presentation: None,
            form: match selection.form {
                PublicationForm::Single => Form::Single,
                PublicationForm::Set => Form::Set,
                PublicationForm::OrderedList => Form::OrderedList,
                PublicationForm::Feed => Form::Feed,
            },
            entries: vec![],
        };
        for entry in &selection.entries {
            let mut references = vec![];
            for citation in &entry.references {
                let mut target = match &citation.target {
                    CitationTarget::Address(address) => self.address(address)?,
                    CitationTarget::Selected(item) => {
                        let r = self.page.resolve(item).context("expired selection")?;
                        ensure!(
                            r.owner == self.page.context && r.schema == item.schema,
                            "wrong context"
                        );
                        let pin = match item.schema.as_str() {
                            "text/plain" => self.work.notes.as_ref().context("notes")?.target(r)?,
                            super::super::files::SCHEMA => self
                                .work
                                .files
                                .as_ref()
                                .and_then(|s| s.resolve(r))
                                .context("file")?,
                            _ => anyhow::bail!("unsupported selection"),
                        };
                        Link::Revision(pin.clone())
                    }
                };
                if citation.following {
                    target = Link::Address {
                        item: target.item(),
                        schema: target.schema().into(),
                    };
                }
                let review = if citation.include_review {
                    Some(
                        self.page
                            .publications
                            .review
                            .clone()
                            .context("sign a review")?,
                    )
                } else {
                    None
                };
                references.push(Reference {
                    name: citation.name.clone(),
                    address: self.uri(target),
                    review,
                });
            }
            document.entries.push(Entry {
                id: entry.id.clone(),
                title: (!entry.title.is_empty()).then(|| entry.title.clone()),
                summary: (!entry.summary.is_empty()).then(|| entry.summary.clone()),
                references,
                tags: vec![],
                date: None,
                attribution: None,
            });
        }
        let draft = document.prepare(self.issuer().id, destination.item(), selection.expected)?;
        Ok((document, draft))
    }

    pub(super) fn foreign(&self, selection: &Selection) -> Result<bool> {
        let (document, _) = self.prepare(selection)?;
        for entry in document.entries {
            for r in entry.references {
                if self.address(&r.address)?.item().collection.subject != self.subject() {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    pub(super) fn preview_edit(&self, request: &Edit, rows: &mut Vec<String>) -> Result<()> {
        ensure!(!self.offline, "offline");
        match request {
            Edit::Submit(s) => {
                let (document, draft) = self.prepare(s)?;
                rows.push(format!(
                    "Sign one {:?} edition at {} expected r{} -> r{} ({})",
                    document.form,
                    self.uri(self.address(&s.destination)?),
                    s.expected,
                    draft.record.revision,
                    if draft.stream.is_some() {
                        "IDS stream"
                    } else {
                        "inline"
                    }
                ));
                rows.push(
                    "Audience: assigned IDS and permitted readers. Public release is separate."
                        .into(),
                );
                rows.push(
                    "References disclose relationships. No keys or reader grants travel with them."
                        .into(),
                );
                for entry in &document.entries {
                    for r in &entry.references {
                        let subject = self.address(&r.address)?.item().collection.subject;
                        if subject != self.subject() {
                            rows.push(format!(
                                "Identity linkage: this reference links you to {subject}"
                            ));
                        }
                    }
                }
                rows.push(serde_json::to_string(&document)?);
                rows.push(format!(
                    "Proposed record {}",
                    draft.approval(self.issuer())?
                ));
            }
            Edit::Reconcile => {
                let pending: Pending =
                    self.space.load("submission")?.context("no pending write")?;
                rows.push(format!(
                    "Check signed revision {} at the assigned IDS without resubmitting?",
                    self.uri(Link::Revision(self.pin(&pending)?))
                ));
                rows.push(pending.package.label());
            }
            Edit::Review(r) => {
                self.exact(&r.address)?;
                rows.push(format!(
                    "Verify {} via {} and sign review {:?}? Distribution is separate.",
                    r.address,
                    if r.public {
                        "public lookup"
                    } else {
                        "direct IDS"
                    },
                    r.text
                ));
            }
            Edit::Disclose(address) => {
                rows.push(format!(
                    "Look up the current placement of {} for review?",
                    self.uri(self.address(address)?)
                ));
            }
            Edit::Release(decision) => {
                let edition = self.exact(&decision.address)?;
                ensure!(
                    edition.schema == sdk::SCHEMA
                        && edition.item.collection.subject == self.subject(),
                    "wrong author"
                );
                rows.push(format!(
                    "Inspect {} at the IDS for public release? This only reads the exact edition.",
                    decision.address
                ));
            }
            Edit::Suspend(decision) => {
                let address = self.address(&decision.address)?;
                ensure!(
                    matches!(address, Link::Address { .. })
                        && address.schema() == sdk::SCHEMA
                        && address.item().collection.subject == self.subject(),
                    "wrong author"
                );
                rows.push(format!(
                    "Suspend public access to {} at sequence {}? Existing copies remain.",
                    self.uri(address),
                    decision.expected
                ));
            }
            Edit::Seed((address, directory)) => {
                rows.push(format!(
                    "Check the public decision for {} and relay its signed evidence to Directory {}?",
                    self.uri(self.address(address)?),
                    directory.parse::<Id>()?
                ));
            }
        }
        Ok(())
    }

    pub(super) fn pending(&self) -> bool {
        self.space
            .load::<Pending>("submission")
            .is_ok_and(|p| p.is_some())
    }

    fn pin(&self, p: &Pending) -> Result<Exact> {
        let item = p.record.body.item;
        ensure!(
            p.network == self.issuer()
                && item.collection.subject == self.subject()
                && item.collection.collection == p.assignment.collection,
            "wrong context"
        );
        Record::verify(&p.record, p.record.issuer, item, sdk::SCHEMA)
    }

    pub(super) fn edit(&self, request: Edit) -> Result<Reply> {
        let client = &self.client;
        let signer = client.signer;
        let text = match request {
            Edit::Submit(selection) => {
                ensure!(
                    self.space.load::<Pending>("submission")?.is_none(),
                    "unresolved submission"
                );
                let (_, draft) = self.prepare(&selection)?;
                let approved = draft.approval(self.issuer())?;
                let guest = self.page.guest.as_ref().context("worker lost")?;
                let accepted = client.submit(draft, approved, |record, assignment| {
                    ensure!(guest.live() && guest.waiting(), "worker lost");
                    signer.check()?;
                    self.space.save(
                        "submission",
                        &Pending {
                            network: self.issuer(),
                            record: record.clone(),
                            assignment: assignment.clone(),
                            package: guest.pin.clone(),
                        },
                    )
                })?;
                #[cfg(feature = "test-interrupt")]
                if std::env::var_os("TN_INTERRUPT_EDITION").is_some() {
                    std::process::exit(86);
                }
                self.space.remove("submission")?;
                format!(
                    "Signed edition accepted {}",
                    self.uri(Link::Revision(accepted))
                )
            }
            Edit::Reconcile => {
                let p: Pending = self.space.load("submission")?.context("no pending write")?;
                let pin = self.pin(&p)?;
                let stored = client
                    .network
                    .open_collection(signer, pin.item.collection)?
                    .client()
                    .inspect(pin.item, None)?;
                if stored.record == p.record {
                    self.space.remove("submission")?;
                    format!(
                        "Signed edition reconciled {}",
                        self.uri(Link::Revision(pin))
                    )
                } else {
                    ensure!(stored.record.body.revision >= pin.revision, "unconfirmed");
                    self.space.save(&format!("conflict/{}", pin.digest), &p)?;
                    self.space.remove("submission")?;
                    "Competing revision retained. Saved the submitted record privately.".into()
                }
            }
            Edit::Disclose(address) => {
                let (assignment, digest) =
                    client.placement(self.address(&address)?.item().collection)?;
                return Ok(Reply::Confirm(Request::Placement(
                    Box::new(assignment),
                    digest,
                )));
            }
            Edit::Review(r) => {
                let edition = self.exact(&r.address)?;
                if r.public {
                    self.observe(&Link::Revision(edition.clone()), None)?;
                } else {
                    let stored = client
                        .network
                        .open_collection(signer, edition.item.collection)?
                        .client()
                        .inspect(edition.item, Some(&edition.schema))?;
                    edition.verify(&stored.record, stored.resolution.body.credential)?;
                }
                return Ok(Reply::Review(
                    Review {
                        network: self.issuer().id,
                        edition,
                        text: r.text,
                    }
                    .sign(signer)?,
                ));
            }
            Edit::Release(d) => {
                let document = client.inspect_release(&self.exact(&d.address)?)?;
                return Ok(Reply::Confirm(Request::Release(Box::new((d, document)))));
            }
            Edit::Suspend(d) => {
                let proof = client.network.change_release(
                    signer,
                    &self.address(&d.address)?,
                    d.expected,
                    None,
                )?;
                format!("Suspended at sequence {}", proof.observation.body.sequence)
            }
            Edit::Seed((address, directory)) => {
                let target = self.address(&address)?;
                let directory = directory.parse::<Id>()?;
                let key = format!(
                    "seed/{}",
                    Address::of(&serde_json::to_vec(&(
                        directory,
                        target.item(),
                        target.schema()
                    ))?)
                );
                let current = self.observe(&target, None)?;
                let proof = match self.space.load(&key)? {
                    Some(prior) => {
                        sdk::pending_seed(prior, current, self.issuer(), &target, now()?)?
                    }
                    None => current,
                };
                self.space.save(&key, &proof)?;
                let digest = client.seed(directory, proof)?;
                self.space.remove(&key)?;
                format!("Seeded {digest}")
            }
        };
        Ok(Reply::Text(text))
    }
}
