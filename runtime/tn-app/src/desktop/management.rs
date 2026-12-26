//! The CLI, System Manager and guest requests share one trusted host.
//! A pending decision identifies the exact release reviewed in this context.
pub(super) mod controls;
pub(super) mod infrastructure;
mod reviewed;
use super::{
    Desktop, Input, Outcome, PageKind,
    files::Settings,
    installed::{self, Automatic, Store, identity},
    permissions,
    policy::Principal,
    work::Work,
};
use anyhow::{Context, Result, bail, ensure};
use app_runtime::admission::{Declaration, Operation};
use local_storage::Space;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};
use tn_app::releases::{Application, Candidate, SCHEMA, Target, address, feeds, latest};
use trust_network::{Address, Id, Signer, agent::Persona, profiles, resources::Link};

pub const USAGE: &str = "tn app [--profile DIR] [--network NAME [--different] [--offline] [--supplier GUID] [--quota BYTES]] COMMAND
  list | permissions | storage | updates | check | evict
  browse PUBLICATION | inspect IDS_RELEASE | inspect sha256:DIGEST EXACT_IDS_RELEASE
  run-once TOKEN | install TOKEN [--copy-drafts] | launch DIGEST
  offload DIGEST | restore DIGEST | rollback DIGEST | delete DIGEST --all-personas
  feed SUBJECT_GUID | subscribe FEED [PUBLISHER_GUID ...] | unsubscribe FEED
  startup on|off | automatic DIGEST on|off";

#[derive(Serialize, Deserialize)]
struct Review {
    token: Id,
    principal: Principal,
    supplier: Option<Id>,
    target: String,
    digest: Address,
    selection: Option<Id>,
    expires: u64,
}

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

fn on(value: &str) -> Result<bool> {
    match value {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => bail!("expected on or off"),
    }
}

impl Work {
    pub(super) fn sources(&self) -> Result<(&Settings, &Persona, Space)> {
        let settings = self.files.as_ref().context("select a network")?;
        let signer = settings.signer.as_deref().context("select a persona")?;
        let space = self.store.scope(
            settings.network.issuer,
            signer.id(),
            "desktop/application-feeds",
        )?;
        Ok((settings, signer, space))
    }

    fn online(&self) -> Result<(&Settings, &Persona)> {
        let (settings, reader, _) = self.sources()?;
        ensure!(!settings.options.offline, "online verification required");
        reader.check()?;
        Ok((settings, reader))
    }
}

fn comparison(previous: &Declaration, next: &Declaration) -> Value {
    let old = permissions::review(previous);
    let new = permissions::review(next);
    let missing = |rows: &[Value], other: &[Value]| {
        rows.iter()
            .filter(|row| !other.iter().any(|o| row["operation"] == o["operation"]))
            .cloned()
            .collect::<Vec<_>>()
    };
    let changed = new
        .iter()
        .filter(|row| {
            old.iter()
                .any(|o| o["operation"] == row["operation"] && o != *row)
        })
        .collect::<Vec<_>>();
    json!({
        "added": missing(&new, &old), "removed": missing(&old, &new), "changed": changed,
        "old_features": [previous.features, previous.optional],
        "new_features": [next.features, next.optional],
        "expanded": installed::expands(previous, next),
        "compatible_drafts": previous.state == next.state,
    })
}

impl Desktop {
    fn work(&self) -> Result<&Work> {
        self.library
            .work
            .as_ref()
            .context("open a participant profile")
    }

    fn report(&self, candidate: &Candidate, store: &Store) -> Result<Value> {
        let d = &candidate.declaration;
        let app = candidate.application();
        let proof = &candidate.evidence;
        let installed = store.state.find(app);
        let current = installed.map(|s| s.active.candidate()).transpose()?;
        let changes = current
            .as_ref()
            .map(|old| proof.lineage.changes_since(&old.evidence.lineage))
            .transpose();
        let mut row = json!({
            "app": d.app, "network": app.network.to_string(), "subject": app.subject.to_string(),
            "signer": Address::from_bytes(d.publisher).to_string(),
            "publisher": proof.pin.item.collection.subject.to_string(),
            "version": d.release, "sequence": d.sequence, "interface": d.interface, "state": d.state,
            "bundle_bytes": candidate.envelope.bundle.length, "encoding": candidate.envelope.encoding,
            "digest": candidate.envelope.bundle.sha256.to_string(), "exact": candidate.exact(),
            "record_address": address(app.network, latest(proof.pin.item, SCHEMA)),
            "operator_reviewed": installed::eligible(candidate).is_ok(),
            "compatible": d.compatible(&self.features(), &Operation::DESKTOP),
            "description": d.description, "requests": permissions::review(d),
            "features": d.features, "optional": d.optional, "offers": d.offers,
            "key_revision": proof.lineage.history.body.changes.len() + 1,
            "current_key_revision": proof.lineage.current.body.revision,
            "key_changes": changes.as_ref().ok(), "continuity_conflict": changes.is_err(),
            "sequence_conflict": store.state.conflict(app),
            "installed": current.as_ref().map(|c| c.envelope.bundle.sha256.to_string()),
            "offline": false, "automatic": false, "private_bytes": 0, "rules": [],
        });
        if let Some(s) = installed {
            let p = self.principal();
            row["automatic"] = json!(s.automatic.is_some());
            if let Some(rule) = s.automatic.as_ref().filter(|r| r.principal == p) {
                row["automatic_supplier"] = json!(rule.supplier.id.to_string());
            }
            row["private_bytes"] = json!(s.active.usage(&p)?);
            row["rules"] = json!(
                self.library
                    .rules
                    .for_release(&p, &s.active.pin)?
                    .iter()
                    .map(|r| r.details())
                    .collect::<Vec<_>>()
            );
            row["previous"] = json!(
                s.previous
                    .as_ref()
                    .map(|v| v.pin.release_digest().to_string())
            );
            let old = current.unwrap();
            row["installed_version"] = json!(old.declaration.release);
            row["installed_sequence"] = json!(old.declaration.sequence);
            row["retained"] = json!(s.active.local.is_some());
            row["previous_retained"] =
                json!(s.previous.as_ref().is_some_and(|v| v.local.is_some()));
            row["offline"] = json!(s.active.local.is_some() && store.open(&s.active).is_ok());
            row["comparison"] = comparison(&old.declaration, d);
        }
        Ok(row)
    }

    pub(super) fn installed_reports(&self) -> Result<Vec<Value>> {
        if !self.work()?.has_installations() {
            return Ok(vec![]);
        }
        let work = self.work()?;
        let store = work.installations()?;
        work.usage.installations(&store.state, &self.principal());
        store
            .state
            .entries
            .iter()
            .map(|s| self.report(&s.active.candidate()?, &store))
            .collect()
    }

    pub(super) fn inspect_release(&self, uri: &str, evidence: Option<&str>) -> Result<Value> {
        let work = self.work()?;
        let (settings, reader) = work.online()?;
        let target = Target::parse(settings.network.issuer.id, uri, evidence)?;
        let candidate = Candidate::resolve(&settings.network, reader, &target)?;
        reader.check()?;
        let mut store = work.installations()?;
        store.state.observe(&candidate);
        store.save_observations()?;
        let decision = Review {
            token: Id::new()?,
            principal: self.principal(),
            supplier: settings.options.suppliers.first().copied(),
            target: candidate.exact(),
            digest: candidate.envelope.bundle.sha256,
            selection: store.state.generation,
            expires: now()? + 300,
        };
        let mut report = self.report(&candidate, &store)?;
        report["token"] = json!(decision.token.to_string());
        report["supplier"] = json!(decision.supplier.map(|s| s.to_string()));
        store.space.save("pending", &decision)?;
        Ok(report)
    }

    fn consume(&self, token: Id) -> Result<(Target, Store)> {
        let work = self.work()?;
        let (settings, _) = work.online()?;
        let store = work.installations()?;
        let decision: Review = store
            .space
            .load("pending")?
            .context("inspect the release again")?;
        ensure!(
            decision.token == token
                && decision.principal == self.principal()
                && decision.supplier == settings.options.suppliers.first().copied()
                && now()? < decision.expires,
            "stale review or changed context"
        );
        store.space.remove("pending")?;
        ensure!(
            decision.selection == store.state.generation,
            "installation changed"
        );
        let target = Target::parse(
            settings.network.issuer.id,
            &format!("sha256:{}", decision.digest),
            Some(&decision.target),
        )?;
        Ok((target, store))
    }

    /// Recheck the exact public record and operator policy, even on a cache hit.
    fn admit(
        &mut self,
        mut store: Store,
        target: Target,
        once: bool,
        transfer: bool,
        automatic: bool,
    ) -> Result<Option<Value>> {
        let work = self.work()?;
        let (settings, reader) = work.online()?;
        let network = &settings.network;
        let candidate = Candidate::resolve(network, reader, &target)?;
        ensure!(
            candidate
                .declaration
                .compatible(&self.features(), &Operation::DESKTOP),
            "unsupported requirements"
        );
        let supplier = *settings
            .options
            .suppliers
            .first()
            .context("select an Archive supplier")?;
        let peer = network.locate(supplier, profiles::ARCHIVE)?.credential;
        let app = candidate.application();
        let rule = automatic.then(|| Automatic {
            principal: self.principal(),
            supplier: peer,
        });
        if let Some(rule) = &rule {
            ensure!(
                store.state.find(app).and_then(|s| s.automatic.as_ref()) == Some(rule),
                "automatic update context changed"
            );
        }
        let old = store.state.find(app);
        if let Some(old) = old {
            ensure!(
                old.active.evidence.network == network.issuer,
                "network key changed"
            );
        }
        installed::eligible(&candidate)?;
        let (bytes, proof) = candidate.fetch(network, reader, peer, &store.cache)?;
        let mut checked = installed::reviewed(bytes.clone())?;
        reader.check()?;
        if once {
            let lineage = old.and_then(|s| s.active.pin.lineage).unwrap_or(Id::new()?);
            checked.pin = checked.pin.participant(lineage).run_once();
            checked.session = Some(store.lease(app)?.shared_lock()?);
            drop(store);
            let pin = checked.pin.clone();
            let guest = self.start_guest(checked, vec![], None)?;
            self.open(PageKind::Installed, &[]);
            self.page.release = pin.app;
            self.library.admission(&guest, self.page.instance);
            self.page.guest = Some(guest);
            self.page.refresh();
            self.notice =
                "Run once. Unsaved drafts disappear on exit. Approved service writes remain.";
            return Ok(None);
        }
        // Check the actual world, imports, and runtime policy before pinning.
        drop(app_runtime::worker::Worker::reviewed(&bytes)?);
        reader.check()?;
        let pin = store.install(candidate, &bytes, proof, transfer, rule.as_ref())?;
        self.work()?
            .usage
            .installations(&store.state, &self.principal());
        self.reconcile_storage();
        self.library.rules.reset();
        Ok(Some(
            json!({"digest":pin.release_digest().to_string(), "offline":true}),
        ))
    }

    fn local_change(
        &mut self,
        command: &str,
        digest: Address,
        args: &[&str],
    ) -> Result<Option<Value>> {
        let mut store = self.work()?.installations()?;
        let entry = store
            .state
            .entries
            .iter()
            .find(|s| s.active.pin.release_digest() == digest)
            .context("no such selected release")?;
        let pin = entry.active.pin.clone();
        match (command, args) {
            ("launch", []) => {
                ensure!(
                    entry.active.local.is_some(),
                    "restore this application first"
                );
                drop(store);
                self.launch(pin.clone(), PageKind::Installed);
                ensure!(
                    self.page.guest.as_ref().is_some_and(|g| g.pin == pin),
                    "launch refused"
                );
                return Ok(None);
            }
            ("restore", []) => {
                ensure!(entry.active.local.is_none(), "already installed");
                let target = Target {
                    link: Link::Revision(entry.active.evidence.pin.clone()),
                    digest: Some(digest),
                };
                return self.admit(store, target, false, true, false);
            }
            ("rollback", []) => {
                let previous = entry.previous.as_ref().context("no previous release")?;
                let previous = store.open(previous)?;
                ensure!(
                    previous
                        .declaration
                        .compatible(&self.features(), &Operation::DESKTOP),
                    "incompatible release"
                );
            }
            _ => (),
        }
        let _exclusive = store.lease(identity(&pin))?.lock()?;
        let selected = store.state.active(&pin)?;
        match (command, args) {
            ("offload", []) => {
                selected.automatic = None;
                selected.active.local = None;
                if let Some(old) = &mut selected.previous {
                    old.local = None;
                }
            }
            ("automatic", [value]) => {
                ensure!(selected.active.local.is_some(), "restore first");
                selected.automatic = if on(value)? {
                    let (settings, _) = self.work()?.online()?;
                    ensure!(
                        settings.network.issuer == selected.active.evidence.network,
                        "choose the application network"
                    );
                    let id = *settings
                        .options
                        .suppliers
                        .first()
                        .context("select an Archive supplier")?;
                    Some(Automatic {
                        principal: self.principal(),
                        supplier: settings.network.locate(id, profiles::ARCHIVE)?.credential,
                    })
                } else {
                    None
                };
            }
            ("rollback", []) => {
                std::mem::swap(
                    &mut selected.active,
                    selected.previous.as_mut().context("no rollback")?,
                );
                selected.automatic = None;
            }
            ("delete", ["--all-personas"]) => {
                self.profile.forget_application(&pin)?;
                self.library.rules.forget_application(&pin)?;
                store.state.entries.retain(|s| s.active.pin != pin);
            }
            _ => bail!(USAGE),
        }
        store.save()?;
        store.collect()?;
        self.work()?
            .usage
            .installations(&store.state, &self.principal());
        self.reconcile_storage();
        self.library.rules.reset();
        Ok(Some(json!({"action":command,"digest":digest.to_string()})))
    }

    pub(super) fn refresh_releases(&mut self, startup: bool) -> Result<Value> {
        let work = self.work()?;
        let (settings, reader, space) = work.sources()?;
        ensure!(!settings.options.offline, "offline");
        let network = &settings.network;
        let report = feeds::check(&space, network, reader, startup)?;
        if startup && !report.startup {
            return Ok(Value::Null);
        }
        let mut automatic = vec![];
        let mut store = work.installations()?;
        let mut activate = vec![];
        for a in &report.announcements {
            // One apparently healthy recommendation must not mask another
            // observation of a conflicting edition for this application.
            if a.older
                || report.announcements.iter().any(|other| {
                    other.application == a.application
                        && (other.stale
                            || other.suspended
                            || other.conflict
                            || store
                                .state
                                .contradicts(a.application, other.sequence, other.digest))
                })
            {
                continue;
            }
            if let Some(entry) = store.state.find(a.application)
                && entry.automatic.as_ref().is_some_and(|rule| {
                    rule.principal == self.principal()
                        && Some(&rule.supplier.id) == settings.options.suppliers.first()
                })
                && !store.state.conflict(a.application)
                && a.sequence > store.state.newest(a.application)
                && let Ok(old) = entry.active.candidate()
                && let Ok(candidate) = a.evidence.inspect(network.issuer)
                && candidate
                    .evidence
                    .lineage
                    .changes_since(&old.evidence.lineage)
                    .is_ok()
                && old.declaration.state == candidate.declaration.state
                && !installed::expands(&old.declaration, &candidate.declaration)
            {
                activate.push(Target::parse(
                    network.issuer.id,
                    &format!("sha256:{}", a.digest),
                    Some(&a.exact),
                )?);
            }
        }
        let mut result = serde_json::to_value(&report)?;
        drop(store);
        for target in activate {
            if let Ok(Some(installed)) =
                self.admit(self.work()?.installations()?, target, false, true, true)
            {
                automatic.push(installed);
            }
        }
        store = self.work()?.installations()?;
        for a in &report.announcements {
            let candidate = a.evidence.inspect(a.evidence.network)?;
            store.state.observe(&candidate);
        }
        store.save_observations()?;
        result["activated"] = json!(automatic);
        Ok(result)
    }

    pub(super) fn application_command(&mut self, args: &[&str]) -> Result<Option<Value>> {
        let work = self.work()?;
        let out = match args {
            ["list" | "permissions" | "storage"] => json!(self.installed_reports()?),
            ["inspect", uri, evidence @ ..] if evidence.len() <= 1 => {
                self.inspect_release(uri, evidence.first().copied())?
            }
            ["evict"] => {
                let store = work.installations()?;
                store.collect()?;
                store.cache.evict_unpinned()?;
                json!({"evicted":"unpinned"})
            }
            ["check"] => self.refresh_releases(false)?,
            ["browse", uri] => {
                let (settings, reader) = work.online()?;
                let network = settings.network.issuer.id;
                let paths = feeds::browse(&settings.network, reader, uri)?;
                reader.check()?;
                let entries = paths.into_iter().filter(|p| p.target.schema() == SCHEMA)
                    .map(|p| json!({
                        "curator": p.directory.item.collection.subject.to_string(),
                        "catalog": address(network, Link::Revision(p.directory)),
                        "entry": p.entry, "reference": p.reference, "summary": p.summary.as_deref(),
                        "target": address(network, p.target),
                        "review": p.review.map(|r| json!({
                            "reviewer":r.reviewer.to_string(), "text":r.text, "digest":r.digest.to_string(),
                            "exact":address(network, Link::Revision(r.edition)),
                        })),
                    })).collect::<Vec<_>>();
                json!({"source": uri, "entries": entries})
            }
            ["feed", subject] => {
                let (s, reader) = work.online()?;
                json!({"feed":feeds::descriptor(&s.network, reader, Application {
                    network:s.network.issuer.id, subject:subject.parse()?
                })?})
            }
            ["subscribe" | "unsubscribe" | "updates" | "startup", ..] => {
                let (settings, _, space) = work.sources()?;
                let network = settings.network.issuer;
                match args {
                    ["subscribe", uri, rest @ ..] => {
                        let publishers = rest
                            .iter()
                            .map(|v| v.parse())
                            .collect::<Result<Vec<Id>>>()?;
                        feeds::subscribe(&space, network, uri, &publishers)?;
                    }
                    ["unsubscribe", uri] => feeds::unsubscribe(&space, network, uri)?,
                    ["startup", value] => feeds::startup(&space, network, on(value)?)?,
                    ["updates"] => (),
                    _ => bail!(USAGE),
                }
                serde_json::to_value(feeds::report(&space, network)?)?
            }
            ["run-once" | "install", token] | ["install", token, "--copy-drafts"] => {
                let (target, store) = self.consume(token.parse()?)?;
                return self.admit(store, target, args[0] == "run-once", args.len() == 3, false);
            }
            [
                cmd @ ("offload" | "restore" | "delete" | "automatic" | "rollback" | "launch"),
                hash,
                rest @ ..,
            ] => {
                return self.local_change(cmd, hash.parse()?, rest);
            }
            _ => bail!(USAGE),
        };
        Ok(Some(out))
    }
}
