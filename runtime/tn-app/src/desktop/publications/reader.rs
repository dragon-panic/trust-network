use super::super::activity::Selection;
use super::*;
use crate::media;
use sdk::work::{JPEG, PNG, WEBM};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::OpenOptions,
    os::unix::fs::OpenOptionsExt,
};
use trust_network::{
    activity::{Category, Claim, Direction, Evidence},
    agent::private::{Access as Key, Domain, Output},
    resources::{Collection, private::SCHEMA as SEALED},
};

pub(super) fn references(doc: &Document) -> impl Iterator<Item = (&sdk::Entry, &sdk::Reference)> {
    doc.entries
        .iter()
        .flat_map(|e| e.references.iter().map(move |r| (e, r)))
}

pub(in crate::desktop) struct OpenWork {
    proof: Proof,
    pin: Exact,
    pub(super) max_age: Option<u64>,
}

pub(in crate::desktop) struct Refresh {
    pub(super) q: app_runtime::publications::RefreshRequest,
    pub(super) follow: sdk::Follow,
    expected: u64,
}

fn directory(id: &str, age: u64) -> Result<Option<(Id, u64)>> {
    Ok(if id.is_empty() {
        None
    } else {
        Some((id.parse::<Id>()?, age))
    })
}

impl Access<'_> {
    fn choice(&self, number: u32) -> Result<usize> {
        let session = &self.page.publications;
        let i = number
            .checked_sub(session.choice_base + 1)
            .context("stale reference")? as usize;
        ensure!(i < session.visible, "missing reference");
        Ok(session.first + i)
    }

    fn files(&self) -> Result<&files::Settings> {
        self.work.files.as_ref().context("Files unavailable")
    }

    pub(super) fn open_club(&self, issue: trust_network::community::Issue) -> Result<Reply> {
        let target = Link::Revision(issue.pin.clone());
        Ok(Reply::Named(self.files()?.named(&target, Some(issue))?))
    }

    fn preview_named(&self, address: &str, rows: &mut Vec<String>) -> Result<()> {
        if let Some(id) = self.files()?.options.community {
            rows.push(format!("Check your current membership at desk {id} for {}? This discloses your interest. No key request.", self.uri(self.address(address)?)));
            return Ok(());
        }
        let path = self
            .files()?
            .options
            .private_link
            .as_ref()
            .context("choose a named link")?;
        rows.push(format!("Use the protected link {path:?} to open {} as this persona? The IDS sees your request. Verify authors and show member names to this reader. No file downloads.", self.uri(self.address(address)?)));
        Ok(())
    }

    fn member_schema(member: &files::Member) -> &'static str {
        match member.mime {
            "video/webm" => WEBM,
            "text/plain" => sdk::work::MARKDOWN,
            _ => sdk::work::FILE,
        }
    }

    fn preview_member(
        &self,
        list: &files::Named,
        choice: u32,
        rows: &mut Vec<String>,
    ) -> Result<()> {
        if let Some(issue) = &list.issue {
            rows.push(files::terms(&issue.policy));
            rows.push("Check membership and obtain the exact program key again.".into());
        }
        let member = list
            .members
            .get(self.choice(choice)?)
            .context("missing row")?;
        let action = self.action(Self::member_schema(member), member.size)?;
        let files = self.files()?;
        ensure!(!files.options.suppliers.is_empty(), "choose a supplier");
        rows.push(format!(
            "{action}? {} · {} bytes · verified author {} · signed record {}",
            member.name,
            member.size,
            member.author.issuer.id,
            member.author.reference()?
        ));
        rows.push(format!(
            "Recheck {} and {} at the IDS. Allow zero-price delivery from {:?}.",
            if list.issue.is_some() {
                "the desk grant"
            } else {
                "your named grant"
            },
            self.uri(Link::Revision(list.pin.clone())),
            files.options.suppliers
        ));
        Ok(())
    }

    fn reference(&self, number: u32) -> Result<(&Exact, &sdk::Entry, &sdk::Reference)> {
        let session = &self.page.publications;
        let (pin, doc) = session
            .opened
            .iter()
            .find(|(pin, _)| Some(pin) == session.selection.as_ref())
            .context("open the publication first")?;
        let (entry, r) = references(doc)
            .nth(self.choice(number)?)
            .context("missing reference")?;
        Ok((pin, entry, r))
    }

    fn action(&self, schema: &str, size: u64) -> Result<String> {
        let action = if self.export.is_none()
            && matches!(schema, sdk::work::POST | sdk::work::MARKDOWN)
        {
            "Display text in this reader".to_owned()
        } else if self.export.is_none() && matches!(schema, JPEG | PNG | WEBM) {
            media::Player::check_installation()?;
            if schema == WEBM {
                ensure!(
                    (1..=media::MAX_RECORDING).contains(&size),
                    "unsupported recording size"
                );
                "Play this verified recording, resume and save position for this persona".to_owned()
            } else {
                ensure!(
                    (1..=media::MAX_PHOTO).contains(&size),
                    "unsupported photograph size"
                );
                "Show this photograph in a separate window".to_owned()
            }
        } else {
            format!(
                "Save original bytes to new file {:?}",
                self.export.context("choose an export path")?
            )
        };
        Ok(action)
    }

    pub(super) fn preview_open(&self, work: &OpenWork, rows: &mut Vec<String>) -> Result<()> {
        let stored = work.proof.accepted.as_ref().context("no work")?;
        let size = sdk::work::size(&stored.record.body)?;
        let address = self.uri(Link::Revision(work.pin.clone()));
        let action = self.action(&work.pin.schema, size)?;
        rows.push(format!(
            "{action}? Verified author {} · {address} · {size} bytes",
            work.pin.item.collection.subject
        ));
        if work.max_age.is_none() {
            rows.push(
                "Historical copy only. Current public status unknown. No supplier access.".into(),
            );
        } else if work.pin.schema != sdk::work::POST {
            rows.push(format!(
                "Disclose block requests to zero-price Archive {}",
                self.supplier().context("select a supplier")?
            ));
        }
        Ok(())
    }

    pub(super) fn open_work(&self, work: OpenWork) -> Result<Reply> {
        let pin = work.pin;
        work.proof.verify(
            self.issuer(),
            &Link::Revision(pin.clone()),
            match work.max_age {
                Some(max_age) => trust_network::public::Reliance::Cached {
                    now: now()?,
                    max_age,
                },
                None => trust_network::public::Reliance::Historical,
            },
        )?;
        let stored = work.proof.accepted.as_ref().context("missing work")?;
        works::check_size(&stored.record)?;
        let bytes =
            if let trust_network::resources::Content::Value(bytes) = &stored.record.body.content {
                bytes.clone()
            } else if work.max_age.is_none() {
                let mut bytes = Vec::new();
                sdk::copy_public(
                    self.issuer(),
                    &pin,
                    &work.proof,
                    |hash| self.block(hash),
                    &mut bytes,
                )?;
                bytes
            } else {
                self.public_bytes(&work.proof)?
            };
        self.render(&pin.schema, &pin, &stored.record, bytes)
    }

    fn render(
        &self,
        schema: &str,
        pin: &Exact,
        author: &Signed<Record>,
        bytes: Vec<u8>,
    ) -> Result<Reply> {
        if self.export.is_none() && matches!(schema, sdk::work::POST | sdk::work::MARKDOWN) {
            let text = std::str::from_utf8(&bytes)?;
            let safe: String = text
                .chars()
                .map(|c| if c.is_control() && c != '\n' { ' ' } else { c })
                .collect();
            if schema == sdk::work::POST && pin.schema == sdk::work::POST {
                return Ok(Reply::Article(safe));
            }
            return Ok(Reply::Article(format!(
                "{safe} · {}",
                self.uri(Link::Revision(pin.clone()))
            )));
        }
        if self.export.is_none() {
            let (media, status) = match schema {
                WEBM => {
                    let seconds = media::recording_length(&bytes)?;
                    let position = tn_app::position::Position::open(
                        &self.work.store,
                        self.issuer(),
                        self.subject(),
                        author,
                        seconds,
                    )?;
                    let status = format!(
                        "Verified recording · {seconds} s · starting at {} s",
                        position.current()
                    );
                    (
                        Selection::Publication(Box::new(media::Recording {
                            file: media::sealed_file(&bytes)?,
                            position,
                        })),
                        status,
                    )
                }
                JPEG | PNG => {
                    let plane = media::photo(&bytes, schema == PNG)?;
                    let status = format!("Decoded RGB pixels {}", Address::of(&plane[8..]));
                    (Selection::Photo(media::sealed_file(&plane)?), status)
                }
                _ => anyhow::bail!("select an export path"),
            };
            return Ok(Reply::Present(media, status));
        }
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(self.export.context("choose an export path")?)?;
        std::io::Write::write_all(&mut file, &bytes)?;
        file.sync_all()?;
        Ok(Reply::Text(format!(
            "Saved verified work {}",
            self.uri(Link::Revision(pin.clone()))
        )))
    }

    pub(super) fn preview_refresh(&self, r: &Refresh, rows: &mut Vec<String>) -> Result<()> {
        ensure!(!self.offline, "offline");
        if r.q.public {
            self.preview_supplier(rows);
        }
        let target = Link::Address {
            item: r.follow.source,
            schema: sdk::SCHEMA.into(),
        };
        let via = if !r.q.public {
            "the assigned IDS".into()
        } else if r.q.directory.is_empty() {
            "the public authorities".into()
        } else {
            format!(
                "Directory {} (maximum age {} seconds)",
                r.q.directory.parse::<Id>()?,
                r.follow.max_age_seconds
            )
        };
        rows.push(format!(
            "Disclose {} to {via} and update private follow {}/{} at r{}?",
            self.uri(target),
            r.q.collection,
            r.q.key,
            r.expected
        ));
        Ok(())
    }

    pub(super) fn refresh(&self, r: Refresh) -> Result<Reply> {
        let Refresh {
            q,
            mut follow,
            expected,
        } = r;
        let c = &self.client;
        let domain = self.domain(&q.collection)?;
        let key = q.key.parse()?;
        ensure!(
            self.open_follow(domain, key)? == (follow.clone(), expected),
            "changed follow"
        );
        self.update_history(follow.source, |history| follow.remember_in(history))?;
        let prior = follow.clone();
        let mut status = String::new();
        let change = if q.public {
            let target = Link::Address {
                item: follow.source,
                schema: sdk::SCHEMA.into(),
            };
            let supplier = directory(&q.directory, follow.max_age_seconds)?;
            let proof = self.observe(&target, supplier)?;
            status = format!(
                "{} sequence {} ",
                if proof.accepted.is_some() {
                    "Public"
                } else {
                    "Withdrawn"
                },
                proof.observation.body.sequence
            );
            follow.refresh_public(
                self.issuer(),
                &proof,
                now()?,
                supplier.map_or(trust_network::public::WINDOW, |(_, age)| age),
                |_| self.public_bytes(&proof),
            )?
        } else {
            let signer = c.signer.observed(c.network.trace());
            Client {
                network: c.network,
                signer: &signer,
            }
            .refresh(&mut follow)?
        };
        if follow != prior {
            self.write_follow(domain, key, expected, &follow)?;
        }
        if let Some(selected) = change {
            self.document(
                selected.pin,
                selected.document,
                format!("{status}\nNew entries {:?}", selected.new_entries),
            )
        } else {
            Ok(Reply::Text(format!("{status}No new entries")))
        }
    }

    pub(super) fn preview_read(&self, request: &Read, rows: &mut Vec<String>) -> Result<()> {
        ensure!(
            !self.offline
                || matches!(
                    request,
                    Read::Historical(_) | Read::Extract(_) | Read::Group | Read::ReturnToList
                ),
            "offline"
        );
        let read = |addr: &str| self.address(addr).map(|l| self.uri(l));
        let dir = |directory: &str| {
            if directory.is_empty() {
                "fresh from the authorities".into()
            } else {
                format!("via Directory {directory}")
            }
        };
        let question = match request {
            Read::OpenReference(i) => {
                if let Some(list) = &self.page.publications.named {
                    return self.preview_member(list, *i, rows);
                }
                let (pin, entry, r) = self.reference(*i)?;
                let target = self.address(&r.address)?;
                if target.schema() == files::SHARE {
                    rows.push(format!(
                        "{} / {} from {}",
                        entry.id,
                        r.name,
                        self.uri(Link::Revision(pin.clone()))
                    ));
                    return self.preview_named(&r.address, rows);
                }
                if target.schema() == sdk::SCHEMA {
                    self.preview_supplier(rows);
                }
                format!(
                    "Check public access for {} from {}? Query {} at the authorities. A listing alone gives no access.",
                    feed::label(entry, r),
                    self.uri(Link::Revision(pin.clone())),
                    read(&r.address)?
                )
            }
            Read::Direct(a) if self.address(a)?.schema() == files::SHARE => {
                return self.preview_named(a, rows);
            }
            Read::Direct(a) => format!(
                "Open {} at the assigned IDS? This identifies you to the provider.",
                read(a)?
            ),
            Read::Public(q) => format!(
                "Request {} {} (mirror age limit {} seconds)? This discloses your interest.",
                read(&q.address)?,
                dir(&q.directory),
                q.max_age
            ),
            Read::Save((a, supplier)) => {
                let access = if supplier.is_empty() {
                    "No Archive access".into()
                } else {
                    format!("Disclose block requests to zero-price Archive {supplier}")
                };
                format!("Request a fresh public proof for {a} and save a local copy? {access}")
            }
            Read::Historical(a) => {
                format!("Verify saved {a} locally? This cannot check withdrawal.")
            }
            Read::Extract(a) => format!(
                "Write verified plaintext of {a} to new file {:?}?",
                self.export.context("choose an export path")?
            ),
            Read::Follow(s) => format!(
                "Save {} and label {:?} privately in {}? {} Maximum mirror age {} seconds. No publisher lookup or automatic updates.",
                read(&s.address)?,
                s.label,
                s.collection,
                if s.notify {
                    "Show new entries when you refresh."
                } else {
                    "Refresh quietly."
                },
                s.max_age
            ),
            Read::Refresh(q) => format!(
                "Open private follow {}/{} to review its source?",
                q.collection, q.key
            ),
            Read::Mark(m) => format!(
                "Mark entry {:?} of {} read in {}/{}?",
                m.entry_id,
                read(&m.address)?,
                m.collection,
                if m.key.is_empty() { "new item" } else { &m.key }
            ),
            Read::ReadingState((collection, key)) => {
                format!("Read private state {collection}/{key}?")
            }
            Read::ReturnToList => "Show the last opened edition locally? No fresh lookup.".into(),
            Read::Group => "Group references in open editions locally? No target lookup.".into(),
            Read::Page(_) => anyhow::bail!("local page"),
        };
        if let Read::Public(q) = request
            && self.address(&q.address)?.schema() == sdk::SCHEMA
        {
            self.preview_supplier(rows);
        }
        rows.push(question);
        Ok(())
    }

    fn preview_supplier(&self, rows: &mut Vec<String>) {
        rows.push(match self.supplier() {
            Some(id) => format!("For a streamed selection disclose its block requests to zero-price Archive {id}. No target reads."),
            None => "Inline only. No Archive or target reads.".into(),
        });
    }

    fn domain(&self, id: &str) -> Result<Domain> {
        Ok(Domain {
            issuer: self.issuer(),
            collection: Collection {
                subject: self.subject(),
                collection: id.parse()?,
            },
        })
    }
    fn open_follow(&self, domain: Domain, key: Address) -> Result<(sdk::Follow, u64)> {
        let attempt = self.client.network.trace().attempt(
            Operation::OpenFollow,
            Recipient::Local,
            Scope::item(domain.collection.item(key)),
        );
        let result = self.load_private(domain, key, sdk::FOLLOW);
        if result.is_ok() {
            attempt.access(Direction::In, Category::Record);
            attempt.finish(Observed::Acknowledged);
        } else {
            attempt.finish(Observed::LocalFailure);
        }
        result
    }

    fn write_follow(
        &self,
        domain: Domain,
        key: Address,
        expected: u64,
        value: &sdk::Follow,
    ) -> Result<Exact> {
        let attempt = self.client.network.trace().attempt(
            Operation::UpdateFollow,
            Recipient::Local,
            Scope::item(domain.collection.item(key)),
        );
        let result = self.store_private(domain, key, expected, sdk::FOLLOW, value);
        attempt.finish(if result.is_ok() {
            Observed::Acknowledged
        } else {
            Observed::Unknown
        });
        result
    }

    fn load_private<T: DeserializeOwned>(
        &self,
        domain: Domain,
        key: Address,
        schema: &str,
    ) -> Result<(T, u64)> {
        let c = &self.client;
        let signer = c.signer.observed(c.network.trace());
        let stored = c
            .network
            .open_collection(&signer, domain.collection)?
            .client()
            .read(domain.collection.item(key), SEALED)?;
        let rev = stored.record.body.revision;
        let Output::Opened(bytes) = c.signer.private_observed(
            c.network.trace(),
            domain,
            Key::Read {
                stored: Box::new(stored),
                schema: schema.into(),
            },
        )?
        else {
            anyhow::bail!("private value unavailable")
        };
        Ok((serde_json::from_slice(&bytes)?, rev))
    }
    fn store_private(
        &self,
        domain: Domain,
        key: Address,
        expected: u64,
        schema: &str,
        value: &impl Serialize,
    ) -> Result<Exact> {
        let c = &self.client;
        let Output::Prepared(record) = c.signer.private_observed(
            c.network.trace(),
            domain,
            Key::Seal {
                key,
                expected,
                schema: schema.into(),
                value: serde_json::to_vec(value)?,
            },
        )?
        else {
            anyhow::bail!("private write unavailable")
        };
        let signer = c.signer.observed(c.network.trace());
        let record = signer.sign(*record)?;
        let mut route = c.network.open_collection(&signer, domain.collection)?;
        let revision = route.revision();
        let result = route.client().submit(revision, record)?;
        Ok(result)
    }

    fn document(&self, pin: Exact, doc: Document, status: String) -> Result<Reply> {
        use std::fmt::Write;
        if doc.form == sdk::Form::Feed && !doc.entries.is_empty() && references(&doc).all(|(e,r)| {
            feed::post_title(e,r).is_some() && matches!(self.address(&r.address),Ok(Link::Revision(p)) if p.schema==sdk::work::POST)
        }) {
            let title = format!("{} · Newest first\n{status}",doc.title);
            return Ok(Reply::Document(pin,doc,title));
        }
        let mut text = format!(
            "{status}\n{} · {:?}\n{}\n",
            doc.title, doc.form, doc.description
        );
        for entry in &doc.entries {
            write!(
                text,
                "\n{} · {}",
                entry.id,
                entry.title.as_deref().unwrap_or_default()
            )?;
            if let Some(summary) = &entry.summary {
                write!(text, " · {summary}")?;
            }
            for r in &entry.references {
                let target = self.address(&r.address)?;
                write!(
                    text,
                    "\n  {} · {} · {}",
                    r.name,
                    target.schema(),
                    if matches!(target, Link::Revision(_)) {
                        "exact"
                    } else {
                        "following"
                    }
                )?;
                if let Some(review) = &r.review {
                    let signed =
                        sdk::Review::verify(review, review.issuer, self.issuer().id, &target)?;
                    write!(
                        text,
                        "\n  Review signed by key {} · {}",
                        Address::of(&review.issuer.key),
                        signed.text
                    )?;
                }
            }
        }
        write!(
            text,
            "\nEdition {}\n",
            self.uri(Link::Revision(pin.clone()))
        )?;
        for (entry, r) in references(&doc) {
            writeln!(text, "{} / {} · {}", entry.id, r.name, r.address)?;
        }
        Ok(Reply::Document(pin, doc, text))
    }

    fn save_copy(&self, a: &str, id: &str) -> Result<Reply> {
        let pin = self.exact(a)?;
        let proof = self.observe(&Link::Revision(pin.clone()), None)?;
        let c = &self.client;
        let mut supplier = if id.is_empty() {
            None
        } else {
            let peer = c.network.locate(id.parse()?, profiles::ARCHIVE)?.credential;
            Some(trust_network::archive::open(c.network, c.signer, peer)?)
        };
        sdk::copy_public(
            self.issuer(),
            &pin,
            &proof,
            |hash| {
                let bytes = supplier.as_mut().context("select an Archive")?.buy(hash)?;
                self.space.save(&format!("block/{hash}"), &bytes)?;
                Ok(bytes)
            },
            std::io::sink(),
        )?;
        self.space.save(&format!("proof/{}", pin.digest), &proof)?;
        Ok(Reply::Text(format!("Saved verified copy {a}")))
    }
    fn saved(&self, a: &str, extract: bool) -> Result<Reply> {
        let pin = self.exact(a)?;
        let proof: Proof = self
            .space
            .load(&format!("proof/{}", pin.digest))?
            .context("missing proof")?;
        if !extract && sdk::work::SCHEMAS.contains(&pin.schema.as_str()) {
            proof.verify(
                self.issuer(),
                &Link::Revision(pin.clone()),
                trust_network::public::Reliance::Historical,
            )?;
            works::check_size(&proof.accepted.as_ref().context("missing work")?.record)?;
            return Ok(Reply::Confirm(Request::OpenWork(Box::new(OpenWork {
                proof,
                pin,
                max_age: None,
            }))));
        }
        let read = |hash: Address| {
            self.space
                .load(&format!("block/{hash}"))?
                .context("missing block")
        };
        sdk::copy_public(self.issuer(), &pin, &proof, read, std::io::sink())?;
        if extract {
            let file = OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o600)
                .open(self.export.context("no output")?)?;
            sdk::copy_public(self.issuer(), &pin, &proof, read, &file)?;
            file.sync_all()?;
            return Ok(Reply::Text("Extracted verified plaintext".into()));
        }
        if pin.schema == sdk::SCHEMA {
            let stored = proof.accepted.as_ref().context("missing document")?;
            let (_, doc) = Document::open(
                self.issuer().id,
                &Link::Revision(pin.clone()),
                stored.resolution.body.credential,
                &stored.record,
                |_| {
                    let mut bytes = vec![];
                    sdk::copy_public(self.issuer(), &pin, &proof, read, &mut bytes)?;
                    Ok(bytes)
                },
            )?;
            return self.document(pin, doc, "Historical copy".into());
        }
        Ok(Reply::Text(format!("Verified historical acceptance {a}")))
    }

    fn group(&self) -> Result<Reply> {
        // Group only identical addresses. A following link cannot establish
        // that two different pinned editions refer to the same cut.
        let mut groups = BTreeMap::<String, BTreeSet<String>>::new();
        let mut reviews = BTreeSet::new();
        for (pin, doc) in &self.page.publications.opened {
            for entry in &doc.entries {
                for reference in &entry.references {
                    let uri = self.uri(self.address(&reference.address)?);
                    groups
                        .entry(uri)
                        .or_default()
                        .insert(format!("{} {}", pin.digest, entry.id));
                    if let Some(review) = &reference.review {
                        reviews.insert(Address::of(&serde_json::to_vec(review)?).to_string());
                    }
                }
            }
        }
        Ok(Reply::Text(format!(
            "{} distinct targets, {} signed reviews {}",
            groups.len(),
            reviews.len(),
            serde_json::to_string(&groups)?
        )))
    }

    pub(super) fn read(&self, r: Read) -> Result<Reply> {
        let c = &self.client;
        let network = self.issuer().id;
        let new_key = || -> Result<_> { Ok(Address::of(&crypto::random::<32>()?)) };
        match r {
            Read::OpenReference(i) => {
                if let Some(list) = &self.page.publications.named {
                    let index = self.choice(i)?;
                    let member = list.members.get(index).context("missing row")?;
                    let bytes = self.files()?.fetch_named(list, index)?;
                    return self.render(
                        Self::member_schema(member),
                        &list.pin,
                        &member.author,
                        bytes,
                    );
                }
                let (_, _, r) = self.reference(i)?;
                if self.address(&r.address)?.schema() == files::SHARE {
                    return self.read(Read::Direct(r.address.clone()));
                }
                self.read(Read::Public(app_runtime::publications::Lookup {
                    address: r.address.clone(),
                    directory: String::new(),
                    max_age: 0,
                }))
            }
            Read::Direct(a) => {
                let target = self.address(&a)?;
                if target.schema() == files::SHARE {
                    if let Some(desk) = self.files()?.options.community {
                        let client =
                            trust_network::community::Client::locate(c.network, c.signer, desk)?;
                        return Ok(Reply::Confirm(Request::Club(Box::new(
                            client.inspect(&target)?,
                        ))));
                    }
                    return Ok(Reply::Named(self.files()?.named(&target, None)?));
                }
                let (pin, doc) = c.open(&target)?;
                self.document(pin, doc, "Direct edition".into())
            }
            Read::Public(q) => {
                let link = self.address(&q.address)?;
                ensure!(
                    link.schema() == sdk::SCHEMA || sdk::work::SCHEMAS.contains(&link.schema()),
                    "expected publication or work"
                );
                let proof = self.observe(&link, directory(&q.directory, q.max_age)?)?;
                let observed = &proof.observation.body;
                let status = format!(
                    "Public sequence {} observed {}",
                    observed.sequence, observed.observed
                );
                let Some(stored) = &proof.accepted else {
                    return Ok(Reply::Text(format!("Withdrawn {status}")));
                };
                if link.schema() != sdk::SCHEMA {
                    works::check_size(&stored.record)?;
                    let pin = observed.release.as_ref().context("no work")?.pin.clone();
                    return Ok(Reply::Confirm(Request::OpenWork(Box::new(OpenWork {
                        proof,
                        pin,
                        max_age: Some(if q.directory.is_empty() {
                            trust_network::public::WINDOW
                        } else {
                            q.max_age
                        }),
                    }))));
                }
                let (pin, doc) = Document::open(
                    network,
                    &link,
                    stored.resolution.body.credential,
                    &stored.record,
                    |_| self.public_bytes(&proof),
                )?;
                self.document(pin, doc, status)
            }
            Read::Save((a, id)) => self.save_copy(&a, &id),
            Read::Historical(a) => {
                let pin = self.exact(&a)?;
                let attempt = c.network.trace().attempt(
                    Operation::VerifyCopy,
                    Recipient::Local,
                    Scope::item(pin.item),
                );
                let result = self.saved(&a, false);
                if result.is_ok() {
                    attempt.access(Direction::In, Category::Record);
                    attempt.trust(Claim::Record, Evidence::Acceptance);
                    attempt.inspected(&pin);
                    attempt.finish(Observed::Acknowledged);
                } else {
                    attempt.finish(Observed::LocalFailure);
                }
                result
            }
            Read::Extract(a) => self.saved(&a, true),
            Read::Follow(s) => {
                let domain = self.domain(&s.collection)?;
                let mut follow = sdk::Follow::new(network, &self.uri(self.address(&s.address)?))?;
                follow.notify = s.notify;
                follow.max_age_seconds = s.max_age;
                if !s.label.is_empty() {
                    follow.labels.push(s.label);
                }
                let pin = self.write_follow(domain, new_key()?, 0, &follow)?;
                Ok(Reply::Text(format!("Private follow {}", pin.item.key)))
            }
            Read::Refresh(q) => {
                let domain = self.domain(&q.collection)?;
                let key = q.key.parse()?;
                let (follow, expected) = self.open_follow(domain, key)?;
                ensure!(follow.network == network, "wrong network");
                Ok(Reply::Confirm(Request::Refresh(Box::new(Refresh {
                    q,
                    follow,
                    expected,
                }))))
            }
            Read::Mark(m) => {
                let domain = self.domain(&m.collection)?;
                let address = self.address(&m.address)?;
                let (source, _) = self
                    .page
                    .publications
                    .opened
                    .iter()
                    .find(|(pin, doc)| {
                        address.matches(pin) && doc.entries.iter().any(|e| e.id == m.entry_id)
                    })
                    .context("open the entry first")?;
                let (key, mut reading, expected) = if m.key.is_empty() {
                    (new_key()?, sdk::Reading::default(), 0)
                } else {
                    let key = m.key.parse()?;
                    let (reading, revision) = self.load_private(domain, key, sdk::READING)?;
                    (key, reading, revision)
                };
                reading.read.insert(sdk::Introduction {
                    network,
                    source: source.item,
                    entry: m.entry_id,
                });
                let pin = self.store_private(domain, key, expected, sdk::READING, &reading)?;
                Ok(Reply::Text(format!("Reading state {}", pin.item.key)))
            }
            Read::ReadingState((collection, key)) => {
                let (reading, revision) = self.load_private::<sdk::Reading>(
                    self.domain(&collection)?,
                    key.parse()?,
                    sdk::READING,
                )?;
                Ok(Reply::Text(format!(
                    "Reading r{revision} {}",
                    serde_json::to_string(&reading)?
                )))
            }
            Read::ReturnToList => {
                let (pin, doc) = self
                    .page
                    .publications
                    .opened
                    .last()
                    .context("no open edition")?;
                self.document(
                    pin.clone(),
                    doc.clone(),
                    "Previously opened edition. No fresh lookup.".into(),
                )
            }
            Read::Group => self.group(),
            Read::Page(_) => anyhow::bail!("local page"),
        }
    }
}
