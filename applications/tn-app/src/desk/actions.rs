use super::*;
use crate::storage::{atomic, cache::Saved, picker::Review};
use library::{LIBRARY, Write as Job};
use std::collections::BTreeSet;
use trust_network::{Address, resources::Payload};

fn numbers(value: &str, limit: usize) -> Result<Vec<usize>> {
    let mut selected = vec![];
    for field in value.split_whitespace() {
        let n = field.parse::<usize>()?;
        ensure!(
            (1..=limit).contains(&n) && !selected.contains(&(n - 1)),
            "invalid choice"
        );
        selected.push(n - 1);
    }
    Ok(selected)
}
fn choose(entries: &[Entry]) -> Result<Vec<Entry>> {
    for (i, e) in entries.iter().enumerate() {
        println!(
            "{}  {} · {} · {} B · author {}",
            i + 1,
            e.name,
            e.stream.mime(),
            e.stream.length(),
            e.stream.author.issuer.id
        );
    }
    let picks = numbers(
        &input("Members in order (numbers separated by spaces)")?,
        entries.len(),
    )?;
    ensure!(!picks.is_empty(), "no selection");
    Ok(picks.into_iter().map(|i| entries[i].clone()).collect())
}
fn audience(doc: &mut Description) -> Result<()> {
    let choice =
        input("Reader GUIDs separated by spaces, or anyone for a forwardable secret link")?;
    doc.transferable = choice == "anyone";
    doc.readers.clear();
    if doc.transferable {
        println!(
            "Anyone receiving this file may forward it. Access ends at expiry or withdrawal. Saved keys cannot be recalled."
        );
    } else {
        for text in choice.split_whitespace() {
            let id = text.parse()?;
            ensure!(!doc.readers.contains(&id), "duplicate reader");
            doc.readers.push(id);
        }
        ensure!(!doc.readers.is_empty(), "choose a reader");
    }
    let seconds = input("Access lifetime in seconds (blank 604800)")?;
    let seconds = if seconds.is_empty() {
        604800
    } else {
        seconds.parse()?
    };
    ensure!(
        (1..=31_536_000).contains(&seconds),
        "choose a lifetime of at most one year"
    );
    doc.through = shares::now()?
        .checked_add(seconds)
        .context("expiry overflow")?;
    Ok(())
}

fn describe(doc: &Description) {
    println!(
        "{} · {} · tags {} · through {}",
        doc.title,
        doc.description,
        doc.tags.join(", "),
        doc.through
    );
    println!(
        "Audience {}",
        if doc.transferable {
            "Anyone with the link".into()
        } else {
            doc.readers
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" ")
        }
    );
    for m in &doc.members {
        detail(m)
    }
}
fn detail(e: &Entry) {
    println!(
        "{} · author {} · {} · {} bytes · {}",
        e.name,
        e.stream.author.issuer.id,
        e.stream.mime(),
        e.stream.length(),
        e.stream
            .root
            .as_ref()
            .map(|r| format!("root {}", r.root))
            .unwrap_or_else(|| "direct IDS".into())
    );
}
fn ticket(path: &Path) -> Result<Ticket> {
    use std::io::Read;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags((rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32)
        .open(path)?;
    let m = file.metadata()?;
    ensure!(
        m.mode() & 0o077 == 0 && m.is_file() && m.nlink() == 1 && m.len() <= 8192,
        "expected a small owner-only link file"
    );
    Ok(serde_json::from_reader(file.take(8193))?)
}

impl Desk {
    fn import(&mut self, folder: bool) -> Result<()> {
        println!(
            "{} · persona {} · read-only selection, no upload",
            self.app,
            self.account.signer.id()
        );
        let mut paths = vec![];
        if folder {
            paths.push(PathBuf::from(input("Choose folder")?));
        } else {
            loop {
                let path = input("Choose file (blank to finish)")?;
                if path.is_empty() {
                    break;
                }
                paths.push(PathBuf::from(path));
            }
        }
        ensure!(
            !paths.is_empty() && paths.iter().all(|p| !p.as_os_str().is_empty()),
            "cancelled"
        );
        let mut review = Review::choose(&paths, folder, std::slice::from_ref(&self.home))?;
        for (i, c) in review.files.iter().enumerate() {
            println!("{}  {} · {} B", i + 1, c.label, c.size());
        }
        for skipped in &review.skipped {
            println!("Skipped {skipped}");
        }
        println!("{} files, {} bytes", review.files.len(), review.total);
        let excluded: BTreeSet<_> = numbers(
            &input("Exclude numbers (blank for none)")?,
            review.files.len(),
        )?
        .into_iter()
        .collect();
        loop {
            let edit = input("Rename with NUMBER SPACE NAME (blank to finish)")?;
            if edit.is_empty() {
                break;
            }
            let (number, name) = edit.split_once(' ').context("expected a number and name")?;
            ensure!(safe_name(name), "invalid name");
            let index = numbers(number, review.files.len())?;
            review.files[*index.first().context("missing number")?].label = name.into();
        }
        for (i, f) in review.files.iter().enumerate() {
            if !excluded.contains(&i) {
                ensure!(
                    safe_name(&f.label),
                    "rename row {} to at most 180 bytes before capture",
                    i + 1
                );
                println!("Capture {} · {} B", f.label, f.size());
            }
        }
        self.approve("Snapshot these files into private working space")?;
        let snapshots = review.capture(&excluded)?;
        self.live()?;
        ensure!(!snapshots.is_empty(), "empty selection");
        let start = self.drafts.len();
        for file in snapshots {
            let id = self.space.draft(&file.bytes)?;
            let draft = Draft {
                id,
                name: file.name.clone(),
                bytes: file.bytes.len() as u64,
            };
            self.drafts.push(draft);
        }
        self.space.save("drafts", &self.drafts)?;
        self.page("local")?;
        if !self.offline {
            let batch = self.drafts[start..].to_vec();
            self.save_batch(&batch, None)?;
        }
        Ok(())
    }
    pub(super) fn draft(&mut self, id: Id) -> Result<Vec<u8>> {
        let handle = self.space.bind(id)?;
        self.space.read(handle)
    }
    fn uploads(&self) -> Result<Vec<Job>> {
        Ok(self.space.load("uploads")?.unwrap_or_default())
    }
    fn save_batch(&mut self, drafts: &[Draft], edit: Option<&Personal>) -> Result<()> {
        ensure!(
            !self.offline && self.uploads()?.is_empty(),
            "offline or earlier save pending"
        );
        let mut known: Vec<(Payload, Personal)> = self.space.load("matches")?.unwrap_or_default();
        let current = self.account.library(self.secret()?)?;
        known.retain(|(_, e)| current.iter().any(|row| row.pin == e.pin));
        if let Some(old) = edit {
            ensure!(
                current.iter().any(|entry| entry.pin == old.pin),
                "competing revision, refresh before replacing"
            );
        }
        let mut batch = vec![];
        let mut seen = vec![];
        for d in drafts {
            let mut bytes = self.draft(d.id)?;
            let fp = Payload::of(&bytes);
            crypto::wipe(&mut bytes);
            let mime = library::format(&d.name).1;
            let compatible = known
                .iter()
                .filter(|(p, e)| *p == fp && e.entry.stream.mime() == mime)
                .min_by_key(|(_, e)| e.entry.name != d.name)
                .map(|(_, e)| e);
            let matching = seen.contains(&(fp, mime));
            print!("{} · {} bytes · ", d.name, d.bytes);
            if let Some(existing) = compatible {
                println!(
                    "reuse {} by {}",
                    existing.entry.name, existing.entry.stream.author.issuer.id
                );
            } else if matching {
                println!("reuse earlier selection");
            } else if known.iter().any(|(p, _)| *p == fp) || seen.iter().any(|(p, _)| *p == fp) {
                println!("same bytes, different MIME type · new {mime} stream");
            } else {
                println!("new private {mime} stream");
            }
            seen.push((fp, mime));
            batch.push((d, fp, mime, compatible));
        }
        self.approve(&format!(
            "Save to private IDS {} · {} files · zero price · no audience change",
            self.account.collection(LIBRARY).collection,
            drafts.len()
        ))?;
        let mut jobs: Vec<Job> = vec![];
        for (d, fp, mime, existing) in batch {
            let equivalent = existing.map(|p| &p.entry).or_else(|| {
                jobs.iter()
                    .find(|j| j.fingerprint == fp && j.entry.stream.mime() == mime)
                    .map(|j| &j.entry)
            });
            let job = if let Some(original) = equivalent {
                if edit.is_none() && original.name == d.name {
                    println!("Reused {} · same name and content", d.name);
                    continue;
                }
                let mut entry = original.clone();
                entry.id = edit.map_or(Id::new()?, |e| e.entry.id);
                entry.name = d.name.clone();
                Job {
                    record: None,
                    staged: None,
                    description: None,
                    entry,
                    fingerprint: fp,
                    index: edit.map_or(
                        self.account.collection(LIBRARY).item(library::address()?),
                        |p| p.pin.item,
                    ),
                    revision: edit.map_or(1, |p| p.pin.revision + 1),
                }
            } else {
                let mut source = self.draft(d.id)?;
                ensure!(Payload::of(&source) == fp, "draft changed");
                let proposal =
                    self.account
                        .prepare(&mut self.space, d.name.clone(), &source, None, edit);
                crypto::wipe(&mut source);
                proposal?
            };
            jobs.push(job);
            self.space.save("uploads", &jobs)?;
        }
        self.retry_uploads(jobs)
    }
    fn retry_uploads(&mut self, mut jobs: Vec<Job>) -> Result<()> {
        let mut i = 0;
        while i < jobs.len() {
            self.live()?;
            let result = (|| -> Result<()> {
                let secret = self.key.as_ref().context("locked")?;
                self.account.upload(&mut self.space, &mut jobs[i], secret)?;
                self.space.save("uploads", &jobs)?;
                self.live()?;
                let job = &jobs[i];
                let proposal = job
                    .description
                    .as_ref()
                    .context("missing file description")?;
                if job.revision > 1 {
                    ensure!(
                        self.account.competing(proposal)?.is_none(),
                        "competing file revision"
                    );
                }
                let pin = self.account.submit(proposal)?;
                let mut matches: Vec<(Payload, Personal)> =
                    self.space.load("matches")?.unwrap_or_default();
                matches.retain(|(_, e)| e.pin.item != pin.item);
                matches.push((
                    job.fingerprint,
                    Personal {
                        pin: pin.clone(),
                        entry: job.entry.clone(),
                    },
                ));
                self.space.save("matches", &matches)?;
                println!(
                    "Saved {} · r{} · {}",
                    job.entry.name, pin.revision, pin.digest
                );
                Ok(())
            })();
            match result {
                Ok(()) => {
                    let finished = jobs.remove(i);
                    self.space.save("uploads", &jobs)?;
                    if let Some(id) = finished.staged {
                        self.space.remove(&id.to_string())?;
                    }
                }
                Err(error) => {
                    let job = &jobs[i];
                    if let Some(proposal) = &job.description
                        && let Ok(Some(pin)) = self.account.competing(proposal)
                    {
                        println!(
                            "Conflict for {} · IDS is at r{} {} · choose a new replacement",
                            job.entry.name, pin.revision, pin.digest
                        );
                        let obsolete = jobs.remove(i);
                        self.space.save("uploads", &jobs)?;
                        if let Some(id) = obsolete.staged {
                            self.space.remove(&id.to_string())?;
                        }
                    } else {
                        println!("Pending {} · {error:#}", job.entry.name);
                        i += 1;
                    }
                }
            }
        }
        if jobs.is_empty() {
            self.space.remove("uploads")?;
        }
        self.page("library")
    }

    fn available(&mut self) -> Result<Vec<Entry>> {
        self.library = self.account.library(self.secret()?)?;
        let mut entries = self
            .library
            .iter()
            .map(|e| e.entry.clone())
            .collect::<Vec<_>>();
        let shares = self.account.shares(self.secret()?)?;
        for entry in self
            .saved
            .iter()
            .map(|s| &s.2)
            .chain(shares.iter().flat_map(|p| &p.doc.members))
        {
            if !entries
                .iter()
                .any(|e| e.id == entry.id && e.data == entry.data)
            {
                entries.push(entry.clone());
            }
        }
        Ok(entries)
    }
    fn publish(&mut self, prior: Option<Published>, members: Vec<Entry>) -> Result<()> {
        ensure!(
            !self.offline && self.space.load::<shares::Pending>("publication")?.is_none(),
            "offline or publication pending"
        );
        let mut doc = if let Some(p) = &prior {
            p.doc.clone()
        } else {
            Description {
                title: String::new(),
                description: String::new(),
                tags: vec![],
                members,
                readers: vec![],
                transferable: false,
                through: 0,
            }
        };
        let title = input("Title (blank keeps the current title)")?;
        if !title.is_empty() {
            doc.title = title;
        }
        let description = input("Description (blank keeps it, - clears it)")?;
        if !description.is_empty() {
            doc.description = if description == "-" {
                String::new()
            } else {
                description
            };
        }
        let tags = input("Tags separated by spaces (blank keeps them, - clears them)")?;
        if !tags.is_empty() {
            doc.tags = if tags == "-" {
                vec![]
            } else {
                tags.split_whitespace().map(String::from).collect()
            };
        }
        if prior.is_some() && input("Replace or reorder members [yes/no]")? == "yes" {
            let mut all = doc.members.clone();
            for entry in self.available()? {
                if !all.iter().any(|e| e.id == entry.id && e.data == entry.data) {
                    all.push(entry);
                }
            }
            doc.members = choose(&all)?;
        }
        let change =
            prior.is_none() || input("Change readers and rotate the share key [yes/no]")? == "yes";
        if change {
            audience(&mut doc)?;
        }
        if let Some(p) = &prior {
            println!("Current revision {}", p.pin.revision);
            describe(&p.doc);
        }
        println!(
            "Proposed publication · reuse {} streams · no new storage purchase",
            doc.members.len()
        );
        describe(&doc);
        ensure!(
            doc.members.iter().all(|m| m.stream.root.is_some()),
            "select retain in the private library before sharing a direct file"
        );
        self.approve("Publish this description and ordered membership")?;
        if change {
            self.approve(
                "Authorize only the listed readers for this item, with key release separate",
            )?;
        }
        let job = self
            .account
            .publish(self.secret()?, prior.as_ref(), Some(doc), change)?;
        self.commit(job)
    }
    fn commit(&mut self, job: shares::Pending) -> Result<()> {
        self.space.save("publication", &job)?;
        self.live()?;
        if job.record.body.revision > 1
            && let Ok(Some(pin)) = self.account.competing(&job.record)
        {
            self.space.remove("publication")?;
            self.page("shares")?;
            anyhow::bail!(
                "competing share revision {} {} · review before editing",
                pin.revision,
                pin.digest
            );
        }
        let pin = self.account.dispatch(&self.space, &job)?;
        println!("Accepted share revision {} · {}", pin.revision, pin.digest);
        self.page("shares")
    }
    fn issue(&mut self, i: usize) -> Result<()> {
        let p = &self.shares[i];
        ensure!(
            p.active()? && self.space.load::<shares::Pending>("publication")?.is_none(),
            "expired or pending publication"
        );
        let current = self
            .account
            .network
            .open_collection(&self.account.signer, p.pin.item.collection)?
            .client()
            .read(p.pin.item, library::SHARE)?;
        ensure!(library::exact(&current)? == p.pin, "share changed, refresh");
        self.account.check_provider(p)?;
        let kind = input("Link type (exact or following)")?;
        ensure!(
            matches!(kind.as_str(), "exact" | "following"),
            "invalid link type"
        );
        let path = std::path::absolute(input("New owner-only link file")?)?;
        describe(&p.doc);
        self.approve(&format!(
            "Release the key for {} r{} in this private {kind} link",
            p.doc.title, p.pin.revision
        ))?;
        atomic(
            &path,
            &serde_json::to_vec(&p.link(self.account.network.issuer.id, kind == "exact"))?,
            false,
        )?;
        println!("Private link saved");
        Ok(())
    }

    fn fetch(&mut self, i: usize) -> Result<(Exact, Entry, Vec<u8>)> {
        let (pin, entry) = match self.page.as_str() {
            "received" => {
                let (t, p, d) = self.received.as_ref().context("select a link")?;
                self.approve(&format!(
                    "Read {} r{} · zero-price delivery from selected suppliers",
                    d.members[i].name, p.revision
                ))?;
                let (current, doc) = t.read(&self.account.network, &self.account.signer)?;
                ensure!(&current == p, "share changed, refresh");
                (current, doc.members[i].clone())
            }
            "local" => {
                ensure!(
                    i < self.saved.len(),
                    "a draft is private work, save it to IDS first"
                );
                let (id, p, e) = &self.saved[i];
                self.approve(&format!(
                    "Open offline {} r{} without checking current state",
                    e.name, p.revision
                ))?;
                let (saved, bytes) = self.cache.open::<Entry>(&self.space, *id)?;
                ensure!(*p == saved.revision, "offline revision changed");
                return Ok((saved.revision, saved.details, bytes));
            }
            "library" => {
                let p = &self.library[i];
                self.approve(&format!(
                    "Read private {} r{} · zero-price delivery",
                    p.entry.name, p.pin.revision
                ))?;
                let stored = self
                    .account
                    .network
                    .open_collection(&self.account.signer, p.pin.item.collection)?
                    .client()
                    .read(p.pin.item, &p.pin.schema)?;
                ensure!(library::exact(&stored)? == p.pin, "private entry changed");
                let bytes = self.account.read_private(&p.entry, &self.cache)?;
                return Ok((p.pin.clone(), p.entry.clone(), bytes));
            }
            "shares" => {
                let p = &self.shares[i];
                let mut entries = choose(&p.doc.members)?;
                ensure!(entries.len() == 1, "select a single member");
                let entry = entries.remove(0);
                self.approve(&format!(
                    "Read {} from {} r{} at zero price",
                    entry.name, p.doc.title, p.pin.revision
                ))?;
                let original = self
                    .account
                    .network
                    .open_collection(&self.account.signer, p.pin.item.collection)?
                    .client()
                    .read(p.pin.item, library::SHARE)?;
                ensure!(
                    library::exact(&original)? == p.pin,
                    "share changed, refresh"
                );
                (p.pin.clone(), entry)
            }
            _ => anyhow::bail!("unavailable"),
        };
        let bytes = entry.stream.retrieve(
            &self.account.network,
            &self.account.signer,
            &self.account.suppliers,
            &self.cache,
        )?;
        Ok((pin, entry, bytes))
    }
    pub(super) fn action(&mut self, cmd: &str, index: Option<usize>) -> Result<()> {
        let i = index.unwrap_or(0);
        match cmd {
            "refresh" | "reindex" => {
                self.filter.clear();
                self.refresh()?;
            }
            "search" => {
                self.filter = input("Search names, descriptions, authors, tags or type")?;
                self.skip = 0;
                self.selected = 0;
            }
            "history" => {
                for pin in self
                    .space
                    .load::<Vec<Exact>>("history")?
                    .unwrap_or_default()
                {
                    println!("{} r{} {}", pin.item.key, pin.revision, pin.digest);
                }
            }
            "details" => match self.page.as_str() {
                "shares" => {
                    println!("Publisher {}", self.account.signer.id());
                    describe(&self.shares[i].doc);
                }
                "received" => {
                    let (_, pin, doc) = self.received.as_ref().context("missing link")?;
                    println!("Publisher {}", pin.item.collection.subject);
                    describe(doc);
                }
                "library" => detail(&self.library[i].entry),
                "local" if i < self.saved.len() => detail(&self.saved[i].2),
                "local" => {
                    let d = &self.drafts[i - self.saved.len()];
                    println!("Local draft {} · {} B", d.name, d.bytes);
                }
                _ => anyhow::bail!("no selection"),
            },
            "folder" | "import" => self.import(cmd == "folder")?,
            "retain" => self.retain(i)?,
            "retry" => {
                ensure!(!self.offline, "restart online to retry");
                self.approve("Retry outstanding signed operations without changing terms")?;
                if let Some(job) = self.space.load("publication")? {
                    self.commit(job)?;
                } else if let Some(job) = self.space.load("retention")? {
                    self.finish_storage(job)?;
                } else {
                    self.retry_uploads(self.uploads()?)?;
                }
            }
            "replace" => {
                let prior = self.library[i].clone();
                for (k, d) in self.drafts.iter().enumerate() {
                    println!("{}  {}", k + 1, d.name);
                }
                let n = numbers(&input("Replace with draft number")?, self.drafts.len())?;
                ensure!(n.len() == 1, "select one draft");
                let draft = self.drafts[n[0]].clone();
                println!("Replace {} r{}", prior.entry.name, prior.pin.revision);
                self.save_batch(&[draft], Some(&prior))?;
            }
            "new" => {
                let entries = choose(&self.available()?)?;
                self.publish(None, entries)?;
            }
            "share" => {
                let entry = if self.page == "library" {
                    self.library[i].entry.clone()
                } else {
                    self.saved.get(i).context("save the draft first")?.2.clone()
                };
                self.publish(None, vec![entry])?;
            }
            "edit" => self.publish(Some(self.shares[i].clone()), vec![])?,
            "stop" => {
                let prior = &self.shares[i];
                describe(&prior.doc);
                self.approve(&format!(
                    "Withdraw access and retire {} r{}. Existing keys and downloads can survive.",
                    prior.doc.title, prior.pin.revision
                ))?;
                let job = self
                    .account
                    .publish(self.secret()?, Some(prior), None, true)?;
                self.commit(job)?;
            }
            "link" => self.issue(i)?,
            "open" => {
                self.received = None;
                let t = ticket(Path::new(&input("Private link file")?))?;
                self.approve("Open the selected IDS share, without downloading its members")?;
                let (pin, doc) = t.read(&self.account.network, &self.account.signer)?;
                println!(
                    "Publisher {} · {} · r{}",
                    pin.item.collection.subject, doc.title, pin.revision
                );
                self.received = Some((t, pin, doc));
                self.selected = 0;
                self.skip = 0;
            }
            "save" if self.page == "local" && i >= self.saved.len() => {
                let draft = self.drafts[i - self.saved.len()].clone();
                self.save_batch(&[draft], None)?;
            }
            "remove" => {
                self.approve("Remove only this local copy")?;
                if i < self.saved.len() {
                    self.cache.release(&self.space, self.saved[i].0)?;
                } else {
                    let d = self.drafts.remove(i - self.saved.len());
                    self.space.save("drafts", &self.drafts)?;
                    self.space.remove(&d.id.to_string())?;
                }
                self.local()?;
            }
            "check" | "download" | "play" | "save" => {
                let (pin, entry, sealed) = self.fetch(i)?;
                let mut bytes = entry.stream.open(&sealed)?;
                self.live()?;
                match cmd {
                    "download" => {
                        self.approve(&format!(
                            "Keep {} r{} offline in {} only",
                            entry.name, pin.revision, self.app
                        ))?;
                        let id = Id::for_obligation(Address::of(&serde_json::to_vec(&(
                            pin.digest, entry.id,
                        ))?));
                        self.cache.pin(
                            &self.space,
                            id,
                            &Saved {
                                revision: pin,
                                payload: entry.stream.payload()?,
                                details: entry,
                            },
                            &sealed,
                        )?;
                        println!("Download verified · {} bytes", bytes.len());
                        self.local()?;
                    }
                    "save" => {
                        ensure!(
                            !self.offline && self.uploads()?.is_empty(),
                            "offline or pending save"
                        );
                        self.approve(&format!(
                            "Save {} as a new private IDS file in {} · zero price",
                            entry.name,
                            self.account.collection(LIBRARY).collection
                        ))?;
                        let job = self.account.prepare(
                            &mut self.space,
                            entry.name,
                            &sealed,
                            Some(entry.stream),
                            None,
                        )?;
                        self.space.save("uploads", &vec![job])?;
                        self.retry_uploads(self.uploads()?)?;
                    }
                    "play" => {
                        ensure!(entry.stream.mime() == "video/webm", "unsupported format");
                        let seconds =
                            input("Recording length in whole seconds (1 to 40)")?.parse()?;
                        self.approve(&format!(
                            "Play verified {} r{} with the restricted decoder",
                            entry.name, pin.revision
                        ))?;
                        play(self, &bytes, seconds)?;
                    }
                    _ => {
                        if self.page == "shares" {
                            self.checked.insert((pin.digest, entry.id));
                        }
                        if self.page == "library" {
                            let mut known: Vec<(Payload, Personal)> =
                                self.space.load("matches")?.unwrap_or_default();
                            known.retain(|(_, e)| e.pin.item != pin.item);
                            known.push((Payload::of(&bytes), self.library[i].clone()));
                            self.space.save("matches", &known)?;
                        }
                        println!("Available · verified {} bytes", bytes.len());
                    }
                }
                crypto::wipe(&mut bytes);
            }
            _ => anyhow::bail!("unavailable action"),
        }
        Ok(())
    }
}

fn play(desk: &Desk, bytes: &[u8], seconds: u32) -> Result<()> {
    use crate::media::{self, Update};
    use rustix::fs::{MemfdFlags, SealFlags, fcntl_add_seals, memfd_create};
    ensure!(
        (1..=40).contains(&seconds) && bytes.len() <= 64 << 20,
        "unsupported duration or size"
    );
    // A crash before the presenter starts must not leave a plaintext file.
    let mut file = fs::File::from(memfd_create(
        "recording",
        MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING,
    )?);
    file.write_all(bytes)?;
    fcntl_add_seals(
        &file,
        SealFlags::WRITE | SealFlags::GROW | SealFlags::SHRINK | SealFlags::SEAL,
    )?;
    let entry = media::Entry::sealed(&file, seconds);
    let mut player = media::Player::launch(&entry, None)?;
    let mut last_check = std::time::Instant::now();
    loop {
        ensure!(desk.worker.idle(), "worker lost");
        if last_check.elapsed() >= std::time::Duration::from_secs(1) {
            desk.live()?;
            last_check = std::time::Instant::now();
        }
        match player
            .poll(seconds)
            .context("unsupported format or unavailable playback")?
        {
            Some(Update::Playing(_)) => {
                if !player.started {
                    println!("Playing verified recording");
                    player.started = true;
                }
            }
            Some(Update::Ended) => {
                println!("Playback complete");
                return Ok(());
            }
            Some(Update::Closed) => return Ok(()),
            _ => std::thread::sleep(std::time::Duration::from_millis(10)),
        }
    }
}

pub(super) fn guest(
    mut worker: Worker,
    network: Authority,
    cache: Local,
    suppliers: &[Id],
    path: &Path,
    installation: &Installation,
    offline: bool,
) -> Result<()> {
    let link = ticket(path)?;
    let buyer = link
        .bearer()?
        .context("named link requires its reader persona")?;
    let space = installation.scope(network.issuer, buyer.id(), "Files")?;
    let _lock = space.lock()?;
    if offline {
        confirm("Open the saved copy for this guest without requesting a fresh share")?;
        let saved = cache.list::<Entry>(&space)?;
        ensure!(!saved.is_empty(), "no offline copy for this guest");
        for (i, (_, item)) in saved.iter().enumerate() {
            println!(
                "{}  {} · offline r{}",
                i + 1,
                item.details.name,
                item.revision.revision
            );
        }
        let choice = numbers(&input("Which number to verify")?, saved.len())?;
        ensure!(
            choice.len() == 1 && worker.idle(),
            "select one offline copy"
        );
        let (item, bytes) = cache.open::<Entry>(&space, saved[choice[0]].0)?;
        let mut plain = item.details.stream.open(&bytes)?;
        println!(
            "Verified offline r{} · {} bytes",
            item.revision.revision,
            plain.len()
        );
        crypto::wipe(&mut plain);
        return Ok(());
    }
    confirm("Use this transferable link to request one IDS share without a personal account")?;
    let (pin, doc) = link.read(&network, &buyer)?;
    println!(
        "Publisher {} · {} r{} · expires {}",
        pin.item.collection.subject, doc.title, pin.revision, doc.through
    );
    let entries = doc
        .members
        .iter()
        .enumerate()
        .map(|(i, m)| Row {
            handle: i as u64 + 1,
            label: m.name.clone(),
            status: m.stream.mime().into(),
        })
        .collect::<Vec<_>>();
    let view: Option<View> = worker.call(
        &serde_json::json!({"page":"received","entries":entries,"selected":null,"activation":null}),
    )?;
    let view = view.context("no guest view")?;
    ensure!(view.rows.len() == entries.len(), "invalid guest view");
    for (i, row) in view.rows.iter().enumerate() {
        ensure!(
            row == &format!("{}   {}", entries[i].label, entries[i].status),
            "invalid guest view"
        );
        println!("{}  {}", i + 1, row);
    }
    let indices = numbers(&input("Which number to download")?, entries.len())?;
    ensure!(indices.len() == 1, "select one member");
    let i = indices[0];
    let activation:Option<View>=worker.call(&serde_json::json!({"page":"received","entries":entries,"selected":entries[i].handle,"activation":"download"}))?;
    ensure!(
        activation.context("no guest activation")?.invoke
            == Some(("download".into(), Some(entries[i].handle))),
        "incorrect guest activation"
    );
    confirm(&format!(
        "Keep {} r{} offline for this link · zero-price Archive only",
        entries[i].label, pin.revision
    ))?;
    ensure!(
        worker.idle() && link.read(&network, &buyer)?.0 == pin,
        "share or worker changed"
    );
    let entry = doc.members[i].clone();
    let bytes = entry.stream.retrieve(&network, &buyer, suppliers, &cache)?;
    let mut data = entry.stream.open(&bytes)?;
    ensure!(worker.idle(), "worker lost");
    cache.pin(
        &space,
        Id::for_obligation(Address::of(&serde_json::to_vec(&(pin.digest, entry.id))?)),
        &Saved {
            revision: pin,
            payload: entry.stream.payload()?,
            details: entry,
        },
        &bytes,
    )?;
    println!("Download verified · {} bytes", data.len());
    crypto::wipe(&mut data);
    Ok(())
}
