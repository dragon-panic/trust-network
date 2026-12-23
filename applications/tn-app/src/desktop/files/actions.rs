use super::*;
use crate::storage::{atomic, cache::Saved, picker::Review};
use library::{LIBRARY, Write as Job};
use std::collections::BTreeSet;
use trust_network::{Address, community, resources::Payload};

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
        report!(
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
fn audience(desk: &Desk, doc: &mut Description) -> Result<()> {
    let choice = input(
        "Up to 8 named reader GUIDs (fixed list), anyone for a forwardable secret link, or community",
    )?;
    doc.transferable = choice == "anyone";
    doc.readers.clear();
    doc.community = None;
    if choice == "community" {
        let id = input("Community desk GUID")?.parse()?;
        desk.approve(&format!("Disclose your identity to desk {id} to verify authority to publish for the club and check your share placement"))?;
        let account = &desk.account;
        let client = community::Client::locate(&account.network, &account.signer, id)?;
        let status = client.status(None)?;
        let club = status.club;
        if club.authority != account.signer.credential() {
            let seat = community::Seat::verify(
                status.seat.as_ref().context("club editor required")?,
                club,
            )?;
            ensure!(
                seat.editor
                    && seat.through >= shares::now()?
                    && seat.person == account.signer.credential(),
                "club editor required"
            );
        }
        let route = account
            .network
            .open_collection(&account.signer, account.collection(library::SHARES))?;
        let provider = route
            .resolution()
            .body
            .assignment
            .as_ref()
            .context("missing placement")?
            .locator
            .ids;
        let history = match input("Back issues for future members (yes/no)")?.as_str() {
            "yes" => community::History::IncludeEarlier,
            "no" => community::History::SinceJoining,
            _ => anyhow::bail!("choose a back issue policy"),
        };
        doc.community = Some(community::Policy {
            club,
            provider,
            assignment: route.revision(),
            history,
            through: 0,
        });
        doc.readers.push(id);
    } else if doc.transferable {
        report!(
            "Anyone receiving this file may forward it. Access ends at expiry or withdrawal. Saved keys cannot be recalled."
        );
    } else {
        for text in choice.split_whitespace() {
            let id = text.parse()?;
            ensure!(!doc.readers.contains(&id), "duplicate reader");
            doc.readers.push(id);
        }
        ensure!(
            (1..=8).contains(&doc.readers.len()),
            "choose 1 to 8 named readers"
        );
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
    if let Some(policy) = &mut doc.community {
        policy.through = doc.through;
    }
    Ok(())
}

fn describe(doc: &Description) {
    report!(
        "{} · {} · tags {} · through {}",
        doc.title,
        doc.description,
        doc.tags.join(", "),
        doc.through
    );
    report!(
        "Audience {}",
        if let Some(policy) = &doc.community {
            shares::terms(policy)
        } else if doc.transferable {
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
    report!(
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
pub(super) fn ticket(path: &Path) -> Result<Ticket> {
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
        report!(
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
            report!("{}  {} · {} B", i + 1, c.label, c.size());
        }
        for skipped in &review.skipped {
            report!("Skipped {skipped}");
        }
        report!("{} files, {} bytes", review.files.len(), review.total);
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
                report!("Capture {} · {} B", f.label, f.size());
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
            super::output(format_args!("{} · {} bytes · ", d.name, d.bytes));
            if let Some(existing) = compatible {
                report!(
                    "reuse {} by {}",
                    existing.entry.name,
                    existing.entry.stream.author.issuer.id
                );
            } else if matching {
                report!("reuse earlier selection");
            } else if known.iter().any(|(p, _)| *p == fp) || seen.iter().any(|(p, _)| *p == fp) {
                report!("same bytes, different MIME type · new {mime} stream");
            } else {
                report!("new private {mime} stream");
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
                    report!("Reused {} · same name and content", d.name);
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
                report!(
                    "Saved {} · r{} · {}",
                    job.entry.name,
                    pin.revision,
                    pin.digest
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
                        report!(
                            "Conflict for {} · IDS is at r{} {} · choose a new replacement",
                            job.entry.name,
                            pin.revision,
                            pin.digest
                        );
                        let obsolete = jobs.remove(i);
                        self.space.save("uploads", &jobs)?;
                        if let Some(id) = obsolete.staged {
                            self.space.remove(&id.to_string())?;
                        }
                    } else {
                        report!("Pending {} · {error:#}", job.entry.name);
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
                community: None,
                title: String::new(),
                description: String::new(),
                tags: vec![],
                members,
                readers: vec![],
                transferable: false,
                through: 0,
            }
        };
        report!("Share limits · 16 files · 8 named readers · 32 KiB encrypted description");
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
        ensure!(
            (1..=16).contains(&doc.members.len()),
            "choose 1 to 16 files"
        );
        let change = prior.is_none()
            || doc.community.is_some()
            || input("Change readers and rotate the share key [yes/no]")? == "yes";
        if change {
            audience(self, &mut doc)?;
        }
        if let Some(p) = &prior {
            report!("Current revision {}", p.pin.revision);
            describe(&p.doc);
        }
        report!(
            "Proposed publication · reuse {} streams · no new storage purchase",
            doc.members.len()
        );
        describe(&doc);
        ensure!(
            doc.members.iter().all(|m| m.stream.root.is_some()),
            "select retain in the private library before sharing a direct file"
        );
        self.approve("Publish this description and ordered membership")?;
        if doc.community.is_some() {
            self.approve("Grant this desk access to the encrypted playlist only. Use Save link to release the fresh key separately")?;
        } else if change {
            if doc.transferable {
                self.approve("Authorize the link holder for this item. Anyone with the link can pass it on. Key release is separate")?;
            } else {
                let readers = doc
                    .readers
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                self.approve(&format!(
                    "Authorize only the listed readers for this item, with key release separate. Readers {readers}. Cancelling here leaves this change unpublished"
                ))?;
            }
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
        report!("Accepted share revision {} · {}", pin.revision, pin.digest);
        self.page("shares")?;
        // The refreshed list is in item order. Save link must operate on
        // the revision just reviewed, even when it falls on a later page.
        if let Some(index) = self.shares.iter().position(|share| share.pin == pin) {
            self.selected = index % PAGE;
            self.skip = index - self.selected;
        }
        Ok(())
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
        if let Some(policy) = &p.doc.community {
            describe(&p.doc);
            self.approve(&format!("Entrust the key for {} r{} to the desk and publish for this club? The desk and authorized readers can keep copies after withdrawal. {}", p.doc.title,p.pin.revision,shares::terms(policy)))?;
            p.publish_to_club(&self.account)?;
            report!("Community issue confirmed");
            report!(
                "Exact program {}",
                p.address(self.account.network.issuer.id, true)
            );
            report!(
                "Following program {}",
                p.address(self.account.network.issuer.id, false)
            );
            return Ok(());
        }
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
        let link = p.link(self.account.network.issuer.id, kind == "exact")?;
        atomic(&path, &serde_json::to_vec(&link)?, false)?;
        report!("Private link saved");
        report!("Share address for a listing (no key) {}", link.address);
        Ok(())
    }

    // These rows come from an authenticated description. A later fetch
    // still checks that the exact revision is current before reading bytes.
    fn check_playback(&self, i: usize) -> Result<()> {
        let entry = match self.page.as_str() {
            "library" => self.library.get(i).map(|p| &p.entry),
            "local" => self.saved.get(i).map(|s| &s.2),
            "received" => self
                .received
                .as_ref()
                .and_then(|(_, _, doc)| doc.members.get(i)),
            _ => None,
        }
        .context("select a saved recording")?;
        ensure!(entry.stream.mime() == "video/webm", "unsupported format");
        ensure!(
            (1..=crate::media::MAX_RECORDING).contains(&entry.stream.length()),
            "unsupported recording size"
        );
        crate::media::Player::check_installation().context("playback unavailable")
    }

    fn prepare_recording(&self, entry: &Entry, pin: &Exact, bytes: &[u8]) -> Result<Recording> {
        ensure!(entry.stream.mime() == "video/webm", "unsupported format");
        let seconds = crate::media::recording_length(bytes).context("unsupported recording")?;
        let position = tn_app::position::Position::open(
            &Installation::open(&self.home.join("app-host"))?,
            self.account.network.issuer,
            self.account.signer.id(),
            &entry.stream.author,
            seconds,
        )?;
        let start = match position.current() {
            0 => String::new(),
            at => format!("Resume at {at} s · "),
        };
        self.approve(&format!(
            "{start}Play verified {} r{} · {seconds} s · save position locally for this persona",
            entry.name, pin.revision
        ))?;
        Ok(Recording {
            file: crate::media::sealed_file(bytes)?,
            position,
        })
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
    pub(super) fn action(&mut self, cmd: FileAction, index: Option<usize>) -> Result<()> {
        let i = index.unwrap_or(0);
        match cmd {
            FileAction::Refresh | FileAction::Reindex => {
                self.filter.clear();
                self.refresh()?;
            }
            FileAction::Search => {
                self.filter = input("Search names, descriptions, authors, tags or type")?;
                self.skip = 0;
                self.selected = 0;
            }
            FileAction::History => {
                for pin in self
                    .space
                    .load::<Vec<Exact>>("history")?
                    .unwrap_or_default()
                {
                    report!("{} r{} {}", pin.item.key, pin.revision, pin.digest);
                }
            }
            FileAction::Details => match self.page.as_str() {
                "shares" => {
                    report!("Publisher {}", self.account.signer.id());
                    describe(&self.shares[i].doc);
                }
                "received" => {
                    let (_, pin, doc) = self.received.as_ref().context("missing link")?;
                    report!("Publisher {}", pin.item.collection.subject);
                    describe(doc);
                }
                "library" => detail(&self.library[i].entry),
                "local" if i < self.saved.len() => detail(&self.saved[i].2),
                "local" => {
                    let d = &self.drafts[i - self.saved.len()];
                    report!("Local draft {} · {} B", d.name, d.bytes);
                }
                _ => anyhow::bail!("no selection"),
            },
            FileAction::Folder | FileAction::ImportFile => {
                self.import(cmd == FileAction::Folder)?
            }
            FileAction::Retain => self.retain(i)?,
            FileAction::Retry => {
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
            FileAction::Replace => {
                let prior = self.library[i].clone();
                for (k, d) in self.drafts.iter().enumerate() {
                    report!("{}  {}", k + 1, d.name);
                }
                let n = numbers(&input("Replace with draft number")?, self.drafts.len())?;
                ensure!(n.len() == 1, "select one draft");
                let draft = self.drafts[n[0]].clone();
                report!("Replace {} r{}", prior.entry.name, prior.pin.revision);
                self.save_batch(&[draft], Some(&prior))?;
            }
            FileAction::CreateShare => {
                let entries = choose(&self.available()?)?;
                self.publish(None, entries)?;
            }
            FileAction::Share => {
                let entry = if self.page == "library" {
                    self.library[i].entry.clone()
                } else {
                    self.saved.get(i).context("save the draft first")?.2.clone()
                };
                self.publish(None, vec![entry])?;
            }
            FileAction::Edit => self.publish(Some(self.shares[i].clone()), vec![])?,
            FileAction::Withdraw => {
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
            FileAction::Link => self.issue(i)?,
            FileAction::OpenLink => {
                self.received = None;
                let path = input("Private link file (or community)")?;
                let t = if path == "community" {
                    let desk = input("Community desk GUID")?.parse()?;
                    let address = input("Program address")?;
                    let network = &self.account.network;
                    let target = trust_network::publications::select(network.issuer.id, &address)?;
                    ensure!(target.schema() == library::SHARE, "expected a program");
                    self.approve(&format!(
                        "Check your membership for {address} at desk {desk}"
                    ))?;
                    let issue = community::Client::locate(network, &self.account.signer, desk)?
                        .inspect(&target)?;
                    self.approve(&format!(
                        "Request a key and open the titles without downloading members? {}",
                        shares::terms(&issue.policy)
                    ))?;
                    AccessLink::Community(Box::new(issue))
                } else {
                    let ticket = ticket(Path::new(&path))?;
                    self.approve("Open the selected IDS share, without downloading its members")?;
                    AccessLink::Personal(ticket)
                };
                let (pin, doc) = t.read(&self.account.network, &self.account.signer)?;
                report!(
                    "Publisher {} · {} · r{}",
                    pin.item.collection.subject,
                    doc.title,
                    pin.revision
                );
                self.received = Some((t, pin, doc));
                self.selected = 0;
                self.skip = 0;
            }
            FileAction::Save if self.page == "local" && i >= self.saved.len() => {
                let draft = self.drafts[i - self.saved.len()].clone();
                self.save_batch(&[draft], None)?;
            }
            FileAction::Remove => {
                self.approve("Remove only this local copy")?;
                if i < self.saved.len() {
                    self.cache.release(&self.space, self.saved[i].0)?;
                } else {
                    let d = self.drafts.remove(i - self.saved.len());
                    self.space.save("drafts", &self.drafts)?;
                    self.space.remove(&d.id.to_string())?;
                }
                self.local()?;
                report!("Local copy removed");
            }
            FileAction::Verify | FileAction::Download | FileAction::Play | FileAction::Save => {
                if cmd == FileAction::Play {
                    self.check_playback(i)?;
                }
                let (pin, entry, sealed) = self.fetch(i)?;
                let mut bytes = entry.stream.open(&sealed)?;
                self.live()?;
                match cmd {
                    FileAction::Download => {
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
                        report!("Download verified · {} bytes", bytes.len());
                        self.local()?;
                    }
                    FileAction::Save => {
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
                    FileAction::Play => {
                        let recording = self.prepare_recording(&entry, &pin, &bytes);
                        crypto::wipe(&mut bytes);
                        self.recording = Some(Box::new(recording?));
                        return Ok(());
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
                        report!("Available · verified {} bytes", bytes.len());
                    }
                }
                crypto::wipe(&mut bytes);
            }
            _ => anyhow::bail!("unavailable action"),
        }
        Ok(())
    }
}
