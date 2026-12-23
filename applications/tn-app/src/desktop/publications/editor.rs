use super::*;
use app_runtime::publications::{CitationTarget, PublicationForm, Selection};
use serde::{Deserialize, Serialize};
use trust_network::{
    publications::{Draft, Entry, Form, Reference, Review},
    resolution::Assignment,
    resources::Collection,
};

#[derive(Serialize, Deserialize)]
struct Pending {
    network: Credential,
    record: Signed<Record>,
    assignment: Assignment,
    package: super::super::Pin,
    #[serde(default)]
    work: Option<works::Slot>,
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

    fn placement_target(&self, address: &str) -> Result<Collection> {
        if address == sdk::work::COLLECTION {
            return Ok(Collection::named(self.subject(), sdk::work::COLLECTION));
        }
        Ok(self.address(address)?.item().collection)
    }

    fn can_release(&self, collection: Collection, schema: &str) -> bool {
        collection.subject == self.subject()
            && (schema == sdk::SCHEMA
                || (sdk::work::SCHEMAS.contains(&schema)
                    && collection == Collection::named(self.subject(), sdk::work::COLLECTION)))
    }

    fn last_work(&self) -> Result<(works::Slot, Exact)> {
        self.space.load("accepted-work")?.context("no recent work")
    }

    pub(super) fn preview_edit(&self, request: &Edit, rows: &mut Vec<String>) -> Result<()> {
        ensure!(!self.offline, "offline");
        match request {
            Edit::SetupFeed(destination) => self.preview_setup(destination, rows)?,
            Edit::Work(w) => self.preview_work(w, rows)?,
            Edit::Submit(s) => {
                let (document, draft) = self.prepare(s)?;
                let home =
                    draft.record.item == sdk::home(self.issuer().id, self.subject()).link.item();
                rows.push(
                    match (home, &document.form) {
                        (true, Form::Feed) => "Your personal feed",
                        (true, _) => "Your home publication",
                        _ => "Your publication at the selected address",
                    }
                    .into(),
                );
                rows.push("Saving does not publish this edition.".into());
                let pack = draft.stream.is_some() && self.supplier().is_some();
                let action = if pack { "Prepare" } else { "Sign" };
                rows.push(format!(
                    "{action} one {:?} edition at {} expected r{} -> r{} ({})",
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
                rows.push("The provider and permitted readers can read it.".into());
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
                if pack {
                    rows.push("Check any predecessor at the IDS and prepare a new encrypted Merkle tree locally? Signing, storage and public release are separate.".into());
                } else {
                    rows.push(format!(
                        "Proposed record {}",
                        draft.approval(self.issuer())?
                    ));
                }
            }
            Edit::Reconcile => {
                let Some((_, pending)) = self.unresolved()? else {
                    if self.decision_pending() {
                        return self.preview_check(rows);
                    }
                    let (slot, pin) = self.last_work()?;
                    rows.push(format!("Recover the last locally accepted work {} for {} / {} into this draft? This may replace its reference. No public status check.", self.uri(Link::Revision(pin)), slot.entry_id, slot.name));
                    return Ok(());
                };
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
            Edit::Disclose(address) if composer::reveal(address).is_some() => {
                let app = &self.page.guest.as_ref().context("inactive")?.pin.app;
                rows.insert(0, format!("Show your permanent feed link in {app}?"));
                rows.insert(
                    1,
                    composer::name(&composer::reveal(address).context("unknown feed")?)?.into(),
                );
                rows.push(
                    format!("{app} can display the link for this persona. Nothing is sent to other people. Cancelling keeps the link out of this reply."),
                );
            }
            Edit::Disclose(address) => {
                rows.push(format!(
                    "Check whether anyone can find the server for {address} (collection {})?",
                    self.placement_target(address)?.collection
                ));
            }
            Edit::Release(decision) => {
                let edition = self.exact(&decision.address)?;
                ensure!(
                    self.can_release(edition.item.collection, &edition.schema),
                    "wrong publication collection"
                );
                rows.push(format!(
                    "Inspect {} at the IDS and check the public assignment and decision? For a streamed selection, look up the selected Archive {}. No upload.",
                    decision.address, self.supplier().map(|id| id.to_string()).as_deref().unwrap_or("(none)")
                ));
            }
            Edit::Suspend(decision) => {
                let address = self.address(&decision.address)?;
                ensure!(
                    self.can_release(address.item().collection, address.schema()),
                    "wrong publication collection"
                );
                rows.push(format!(
                    "Inspect the public version of {} at sequence {}? Suspension requires separate approval.",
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

    fn unresolved(&self) -> Result<Option<(&'static str, Pending)>> {
        for journal in ["work-submission", "submission"] {
            if let Some(pending) = self.space.load(journal)? {
                return Ok(Some((journal, pending)));
            }
        }
        Ok(None)
    }

    pub(super) fn pending(&self) -> bool {
        self.unresolved().is_ok_and(|p| p.is_some()) || self.decision_pending()
    }

    fn pin(&self, p: &Pending) -> Result<Exact> {
        let item = p.record.body.item;
        ensure!(
            p.network == self.issuer()
                && item.collection.subject == self.subject()
                && item.collection.collection == p.assignment.collection,
            "wrong context"
        );
        Record::verify(&p.record, p.record.issuer, item, &p.record.body.schema)
    }

    pub(super) fn edit(&self, request: Edit) -> Result<Reply> {
        let client = &self.client;
        let signer = client.signer;
        let text = match request {
            Edit::SetupFeed(destination) => return self.setup(destination),
            Edit::Work(w) if w.publish.is_some() => {
                ensure!(
                    self.space.load::<Pending>("work-submission")?.is_none(),
                    "unresolved work"
                );
                let publication = self.address(&w.destination)?.item().collection;
                let works = Collection::named(self.subject(), sdk::work::COLLECTION);
                return self.discover(&[publication, works], discovery::Next::Post(w));
            }
            Edit::Work(w) => return self.write_work(w),
            Edit::Submit(selection) => {
                ensure!(
                    self.space.load::<Pending>("submission")?.is_none(),
                    "unresolved submission"
                );
                let (_, draft) = self.prepare(&selection)?;
                if draft.stream.is_some() && self.supplier().is_some() {
                    return self.pack(draft);
                }
                return self.submit(draft, None);
            }
            Edit::Reconcile => {
                let Some((journal, p)) = self.unresolved()? else {
                    if self.decision_pending() {
                        return self.check_decision();
                    }
                    let (slot, pin) = self.last_work()?;
                    return Ok(Reply::Work(self.accepted(
                        slot,
                        pin,
                        "Recovered accepted work. Public status unchecked",
                    )));
                };
                let pin = self.pin(&p)?;
                let stored = client
                    .network
                    .open_collection(signer, pin.item.collection)?
                    .client()
                    .inspect(pin.item, None)?;
                if stored.record == p.record {
                    if let Some(slot) = &p.work {
                        self.space.save("accepted-work", &(slot, &pin))?;
                    } else {
                        let draft = Draft {
                            record: p.record.body,
                            stream: None,
                        };
                        let approval = draft.approval(self.issuer())?;
                        self.space
                            .save("accepted-edition", &(approval, &pin, &p.assignment))?;
                    }
                    self.space.remove(journal)?;
                    if let Some(slot) = p.work {
                        return Ok(Reply::Work(self.accepted(
                            slot,
                            pin,
                            "Work reconciled. Check public release separately",
                        )));
                    }
                    format!(
                        "Signed edition reconciled {}",
                        self.uri(Link::Revision(pin))
                    )
                } else {
                    ensure!(stored.record.body.revision >= pin.revision, "unconfirmed");
                    self.space.save(&format!("conflict/{}", pin.digest), &p)?;
                    self.space.remove(journal)?;
                    "Competing revision retained. Saved the submitted record privately.".into()
                }
            }
            Edit::Disclose(address) if composer::reveal(&address).is_some() => {
                let destination = composer::reveal(&address).context("unknown feed")?;
                return Ok(Reply::Address(self.uri(self.destination(&destination)?)));
            }
            Edit::Disclose(address) => {
                return self.discover(
                    &[self.placement_target(&address)?],
                    discovery::Next::Settings,
                );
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
                return self.inspect_release(d);
            }
            Edit::Suspend(d) => {
                return self.inspect_suspension(self.address(&d.address)?, d.expected);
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

    pub(super) fn submit(&self, draft: Draft, stock: Option<streams::Stock>) -> Result<Reply> {
        let (accepted, _) = self.submit_record(draft, stock, None)?;
        Ok(Reply::Text(format!(
            "Signed edition accepted {}",
            self.uri(Link::Revision(accepted))
        )))
    }

    pub(super) fn submit_record(
        &self,
        draft: Draft,
        stock: Option<streams::Stock>,
        work: Option<works::Slot>,
    ) -> Result<(Exact, Assignment)> {
        self.submit_at(draft, stock, work, None)
    }

    pub(super) fn submit_at(
        &self,
        draft: Draft,
        stock: Option<streams::Stock>,
        work: Option<works::Slot>,
        expected: Option<&Assignment>,
    ) -> Result<(Exact, Assignment)> {
        let journal = if work.is_some() {
            "work-submission"
        } else {
            "submission"
        };
        ensure!(
            self.space.load::<Pending>(journal)?.is_none(),
            "unresolved submission"
        );
        let client = &self.client;
        let signer = client.signer;
        let approved = draft.approval(self.issuer())?;
        let guest = self.page.guest.as_ref().context("worker lost")?;
        let mut placement = None;
        let accepted = client.submit(draft, approved, |record, assignment| {
            ensure!(
                expected.is_none_or(|a| a == assignment),
                "publication provider changed"
            );
            placement = Some(assignment.clone());
            ensure!(guest.live() && guest.waiting(), "worker lost");
            signer.check()?;
            if let Some(stock) = stock {
                stock.save(&self.space, record.reference()?)?;
            }
            self.space.save(
                journal,
                &Pending {
                    work: work.clone(),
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
        let placement = placement.context("missing assignment")?;
        if let Some(slot) = work {
            self.space.save("accepted-work", &(slot, &accepted))?;
        } else {
            self.space
                .save("accepted-edition", &(approved, &accepted, &placement))?;
        }
        self.space.remove(journal)?;
        Ok((accepted, placement))
    }
}
