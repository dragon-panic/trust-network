//! Check both signed histories before moving any local reference.
use super::*;
use std::collections::BTreeMap;
use trust_network::{
    agent::secrets::{Backup, Operation as Secret, Outcome as Answer},
    resources::{
        Link,
        address::ResourceAddress,
        transfer::{MAX_REVISIONS, Package},
    },
};

#[derive(Subcommand)]
pub enum Archive {
    /// Encrypt only this vault's keyring with an independent backup passphrase.
    Backup { name: String, file: PathBuf },
    /// Bind the protected keys to a complete signed history.
    Export { name: String, file: PathBuf },
    /// Recover keys only, under a new alias and local passphrase.
    RestoreKeys {
        name: String,
        file: PathBuf,
        #[arg(long)]
        fingerprint: Address,
    },
    /// Restore the live entries into an unlocked empty vault.
    Restore {
        name: String,
        file: PathBuf,
        #[arg(long)]
        fingerprint: Address,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    keys: Backup,
    history: Option<Package>,
}

fn history(s: &Session, state: &State) -> Result<Package> {
    ensure!(state.pending.is_empty(), "resolve pending edits first");
    let c = state.domain.collection;
    let mut route = s.network.open_collection(&s.signer, c)?;
    let assignment = route
        .resolution()
        .body
        .assignment
        .clone()
        .context("missing assignment")?;
    let package = route.client().export(c, &assignment, None)?;
    let latest: BTreeMap<_, _> = package
        .records
        .iter()
        .map(|r| (r.record.body.item.key.to_string(), r))
        .collect();
    for (id, (revision, pin)) in &state.seen {
        let stored = latest.get(id).context("missing prior evidence")?;
        let body = &stored.record.body;
        ensure!(
            body.revision >= *revision
                && match pin {
                    Some(d) => body.revision > *revision || *d == stored.record.reference()?,
                    None => body.content == Content::Removed,
                },
            "older or conflicting checkpoint"
        );
    }
    Ok(package)
}
fn heads(package: &Package) -> BTreeMap<Address, &Stored> {
    let mut values: BTreeMap<_, _> = package
        .records
        .iter()
        .map(|r| (r.record.body.item.key, r))
        .collect();
    values.retain(|_, v| v.record.body.content != Content::Removed);
    values
}
pub(super) fn cutoff(s: &Session, state: &State) -> Result<Value> {
    let package = history(s, state)?;
    Ok(
        json!({"cutoff":package.checkpoint.body.revision,"checkpoint":package.checkpoint.reference()?.to_string(),"live":heads(&package).len(),"limit":MAX_REVISIONS}),
    )
}

pub(super) fn archive(home: &Home, pin: &Pin, dir: &Path, action: &Archive) -> Result<Value> {
    let agent = home.agent();
    let s = Session::open(home, Some(pin))?;
    let (name, file, expected) = match action {
        Archive::Backup { name, file } | Archive::Export { name, file } => {
            ensure!(!file.try_exists()?, "existing destination");
            let state: State = load(&dir.join(label(name)?))?;
            state.verify(pin)?;
            ensure!(state.domain.collection.subject == pin.subject, "owner only");
            let history = matches!(action, Archive::Export { .. })
                .then(|| history(&s, &state))
                .transpose()?;
            let checkpoint = history
                .as_ref()
                .map(|p| p.checkpoint.reference())
                .transpose()?;
            let Answer::Backup(keys) =
                agent.secrets(state.domain, Secret::Backup { checkpoint })?
            else {
                anyhow::bail!("expected protected keys")
            };
            let result = json!({"fingerprint":keys.fingerprint()?.to_string(),"data":history.is_some(),"cutoff":history.as_ref().map(|p|p.checkpoint.body.revision)});
            save_transfer(
                file.clone(),
                &File {
                    keys: *keys,
                    history,
                },
            )?;
            return Ok(result);
        }
        Archive::RestoreKeys {
            name,
            file,
            fingerprint,
        }
        | Archive::Restore {
            name,
            file,
            fingerprint,
        } => (name, file, *fingerprint),
    };
    let path = dir.join(label(name)?);
    let File {
        keys,
        history: source,
    } = load(file)?;
    ensure!(keys.fingerprint()? == expected, "unexpected fingerprint");
    let domain = keys.domain;
    let op = |keys| Secret::Restore {
        backup: Box::new(keys),
        fingerprint: expected,
    };
    if matches!(action, Archive::RestoreKeys { .. }) {
        ensure!(
            source.is_none()
                && keys.checkpoint.is_none()
                && !path.try_exists()?
                && domain.issuer == pin.issuer
                && domain.collection.subject == pin.subject,
            "expected a key-only backup in this context and an unused name"
        );
        let Answer::Status { version, .. } = agent.secrets(domain, op(keys))? else {
            anyhow::bail!("expected vault status")
        };
        let state = State {
            retired_to: None,
            domain,
            writer: Some(s.signer.credential()),
            version,
            cache: false,
            host: None,
            cursor: None,
            records: vec![],
            pending: vec![],
            seen: Default::default(),
        };
        save(&path, &state, false)?;
        return Ok(json!({"data":false,"keys_restored":true,"version":version}));
    }
    let package = source.context("key-only backup has no entries")?;
    ensure!(
        Some(package.checkpoint.reference()?) == keys.checkpoint,
        "different checkpoint"
    );
    package.verify(
        domain.issuer,
        domain.collection,
        &package.checkpoint.body.source,
    )?;
    let state: State = load(&path)?;
    state.verify(pin)?;
    state.owner()?;
    agent.secrets(state.domain, op(keys))?;
    let result = copy(
        home,
        &s,
        &path,
        state.domain,
        &package,
        true,
        Some(expected),
    );
    agent.secrets(state.domain, Secret::EndRestore)?;
    result
}

pub(super) fn rollover(
    home: &Home,
    pin: &Pin,
    path: &Path,
    state: &mut State,
    replacement: &str,
    cutoff: u64,
    passwords: bool,
) -> Result<Value> {
    let s = Session::open(home, Some(pin))?;
    let source = history(&s, state)?;
    ensure!(
        source.checkpoint.body.revision == cutoff,
        "source cutoff changed"
    );
    let target = path.with_file_name(label(replacement)?);
    let next: State = load(&target)?;
    next.verify(pin)?;
    next.owner()?;
    let mut result = copy(home, &s, &target, next.domain, &source, passwords, None)?;
    ensure!(
        history(&s, state)?.checkpoint == source.checkpoint,
        "source changed, original alias remains active"
    );
    let old = state.domain.collection;
    let new = next.domain.collection;
    let values = heads(&source);
    let pinned = crate::preferences::update(&s.dir, |prefs| {
        let mut pinned = Vec::new();
        for c in prefs
            .collections
            .values_mut()
            .chain(prefs.groups.values_mut().flatten())
        {
            if *c == old {
                *c = new;
            }
        }
        for (alias, uri) in &mut prefs.bookmarks {
            let mut a: ResourceAddress = uri.parse()?;
            if a.network != Some(pin.issuer.id) || a.link.item().collection != old {
                continue;
            }
            match &mut a.link {
                Link::Address { item, schema }
                    if values.contains_key(&item.key) && schema == SCHEMA =>
                {
                    item.collection = new;
                    *uri = a.to_string();
                }
                _ => pinned.push(alias.clone()),
            }
        }
        Ok(pinned)
    })?;
    state.retired_to = Some(new.collection);
    save(path, state, true)?;
    result["unchanged_bookmarks"] = json!(pinned);
    result["retired_to"] = json!(new.collection.to_string());
    Ok(result)
}

/// Write a durable set of signed submissions before the first dispatch.
/// A retry compares the exact accepted bytes, including nonces.
fn copy(
    home: &Home,
    s: &Session,
    path: &Path,
    domain: Domain,
    source: &Package,
    passwords: bool,
    backup: Option<Address>,
) -> Result<Value> {
    let mut target: State = load(path)?;
    ensure!(
        target.domain == domain
            && domain.collection != source.definition.collection
            && target.version == 1,
        "expected a fresh replacement"
    );
    let live = heads(source);
    let check = source.checkpoint.reference()?;
    let journal = path.with_file_name(format!(".copy-{}-{check}", domain.collection.collection));
    let prior = history(s, &target)?;
    let records: Vec<Signed<Record>> = if journal.try_exists()? {
        load(&journal)?
    } else {
        ensure!(prior.records.is_empty(), "replacement already in use");
        let agent = home.agent();
        let mut signed = Vec::new();
        for (&id, &value) in &live {
            let stored = Box::new(value.clone());
            let record = if passwords {
                let Answer::Prepared(r) = agent.secrets(domain, Secret::Copy { stored, backup })?
                else {
                    anyhow::bail!("expected protected entry")
                };
                r
            } else {
                let Output::Prepared(r) = agent.private(domain, Access::Copy { stored })? else {
                    anyhow::bail!("expected protected value")
                };
                r
            };
            ensure!(
                record.item == domain.collection.item(id)
                    && record.revision == 1
                    && private::version(&record)? == 1,
                "wrong copy"
            );
            signed.push(s.signer.sign(*record)?);
        }
        save(&journal, &signed, false)?;
        signed
    };
    ensure!(
        records.len() == live.len()
            && records
                .iter()
                .map(|r| r.body.item.key)
                .eq(live.keys().copied()),
        "different live records"
    );
    let prefix = |package: &Package| {
        package
            .records
            .iter()
            .map(|v| &v.record)
            .eq(records.iter().take(package.records.len()))
    };
    ensure!(prefix(&prior), "replacement contains unrelated changes");
    for record in records.iter().skip(prior.records.len()) {
        target.submit(s, record)?;
    }
    let after = history(s, &target)?;
    ensure!(
        after.records.len() == records.len() && prefix(&after),
        "incomplete or conflicting copy"
    );
    target.refresh(s)?;
    save(path, &target, true)?;
    Ok(
        json!({"copied":records.len(),"cutoff":source.checkpoint.body.revision,"checkpoint":check.to_string(),"destination":after.checkpoint.reference()?.to_string()}),
    )
}
