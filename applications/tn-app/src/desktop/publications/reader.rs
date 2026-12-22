use super::*;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::OpenOptions,
    os::unix::fs::OpenOptionsExt,
};
use trust_network::{
    agent::private::{Access as Key, Domain, Output},
    resources::{Collection, private::SCHEMA as SEALED},
};

pub(in crate::desktop) struct Refresh {
    q: app_runtime::publications::RefreshRequest,
    follow: sdk::Follow,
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
    pub(super) fn preview_refresh(&self, r: &Refresh, rows: &mut Vec<String>) -> Result<()> {
        ensure!(!self.offline, "offline");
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
            self.load_private::<sdk::Follow>(domain, key, sdk::FOLLOW)?
                == (follow.clone(), expected),
            "changed follow"
        );
        let mut history: History = self.space.load("history")?.unwrap_or_default();
        follow.remember_in(&mut history)?;
        self.space.save("history", &history)?;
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
                |_| anyhow::bail!("select a public supplier"),
            )?
        } else {
            c.refresh(&mut follow)?
        };
        if follow != prior {
            self.store_private(domain, key, expected, sdk::FOLLOW, &follow)?;
        }
        if let Some(selected) = change {
            self.document(
                selected.pin,
                selected.document,
                format!("{status}New entries {:?}", selected.new_entries),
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
                    Read::Historical(_) | Read::Extract(_) | Read::Group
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
                "Save {} and label {:?} privately in {}? Notify {}. Maximum mirror age {} seconds. No publisher lookup.",
                read(&s.address)?,
                s.label,
                s.collection,
                s.notify,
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
            Read::Group => "Group references in open editions locally? No target lookup.".into(),
            Read::Page(_) => anyhow::bail!("local page"),
        };
        rows.push(question);
        Ok(())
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
    fn load_private<T: DeserializeOwned>(
        &self,
        domain: Domain,
        key: Address,
        schema: &str,
    ) -> Result<(T, u64)> {
        let c = &self.client;
        let stored = c
            .network
            .open_collection(c.signer, domain.collection)?
            .client()
            .read(domain.collection.item(key), SEALED)?;
        let rev = stored.record.body.revision;
        let Output::Opened(bytes) = c.signer.private(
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
        let Output::Prepared(record) = c.signer.private(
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
        let record = c.signer.sign(*record)?;
        let mut route = c.network.open_collection(c.signer, domain.collection)?;
        let revision = route.revision();
        let result = route.client().submit(revision, record)?;
        Ok(result)
    }

    fn document(&self, pin: Exact, doc: Document, status: String) -> Result<Reply> {
        let text = format!(
            "{status} {} {}",
            self.uri(Link::Revision(pin.clone())),
            serde_json::to_string(&doc)?
        );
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
            Read::Direct(a) => {
                let (pin, doc) = c.open(&self.address(&a)?)?;
                self.document(pin, doc, "Direct edition".into())
            }
            Read::Public(q) => {
                let link = self.address(&q.address)?;
                ensure!(link.schema() == sdk::SCHEMA, "expected publication");
                let proof = self.observe(&link, directory(&q.directory, q.max_age)?)?;
                let observed = &proof.observation.body;
                let status = format!(
                    "Public sequence {} observed {}",
                    observed.sequence, observed.observed
                );
                let Some(stored) = proof.accepted else {
                    return Ok(Reply::Text(format!("Withdrawn {status}")));
                };
                let (pin, doc) = Document::open(
                    network,
                    &link,
                    stored.resolution.body.credential,
                    &stored.record,
                    |_| anyhow::bail!("select a public supplier"),
                )?;
                self.document(pin, doc, status)
            }
            Read::Save((a, id)) => self.save_copy(&a, &id),
            Read::Historical(a) => self.saved(&a, false),
            Read::Extract(a) => self.saved(&a, true),
            Read::Follow(s) => {
                let domain = self.domain(&s.collection)?;
                let mut follow = sdk::Follow::new(network, &self.uri(self.address(&s.address)?))?;
                follow.notify = s.notify;
                follow.max_age_seconds = s.max_age;
                if !s.label.is_empty() {
                    follow.labels.push(s.label);
                }
                let pin = self.store_private(domain, new_key()?, 0, sdk::FOLLOW, &follow)?;
                Ok(Reply::Text(format!("Private follow {}", pin.item.key)))
            }
            Read::Refresh(q) => {
                let domain = self.domain(&q.collection)?;
                let key = q.key.parse()?;
                let (follow, expected) =
                    self.load_private::<sdk::Follow>(domain, key, sdk::FOLLOW)?;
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
            Read::Group => self.group(),
            Read::Page(_) => anyhow::bail!("local page"),
        }
    }
}
