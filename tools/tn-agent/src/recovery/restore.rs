//! Authenticate the complete kit before looking up a single endpoint. Keep a
//! verified restore encrypted at rest until the owner approves installation.
use super::*;
use crate::private::Keys;
use service::{Action::*, Outcome::*, Receipt};
use std::process::Stdio;

#[derive(Serialize, Deserialize)]
struct Observation {
    pin: Pin,
    generation: u64,
    manifest: Address,
    version: u64,
    retain_through: u64,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Recovered {
    pub manifest: Address,
    generation: u64,
    unavailable: Vec<String>,
    copies: Vec<Observation>,
    contents: Contents,
    pub archive: Option<Archive>,
    wallets: Vec<(String, Wallet)>,
    collections: Vec<(bool, Keys)>,
}
impl Recovered {
    pub(super) fn check_test(&self, policy: Option<&Plan>) -> Result<()> {
        ensure!(self.unavailable.is_empty(), "some providers unavailable");
        ensure!(
            self.copies
                .iter()
                .all(|copy| copy.manifest == self.manifest),
            "providers at different generations"
        );
        ensure!(
            self.contents.archive.is_none() || self.archive.is_some(),
            "include the independent archive for a full test"
        );
        if let Some(plan) = policy {
            ensure!(
                plan.history.last() == Some(&self.manifest),
                "current generation unverified"
            );
            ensure!(
                plan.providers
                    .iter()
                    .filter(|p| p.active())
                    .map(|p| &p.pin)
                    .eq(self.copies.iter().map(|copy| &copy.pin)),
                "card does not match active provider agreements"
            );
        }
        Ok(())
    }
    pub(super) fn copies(&self) -> Vec<Value> {
        self.copies
            .iter()
            .map(|copy| {
                json!({
                    "service":copy.pin.route.body.service.id.to_string(),
                    "agreement":copy.pin.agreement.to_string(),
                    "version":copy.version, "generation":copy.generation,
                    "manifest":copy.manifest.to_string(),"retain_through":copy.retain_through,
                    "behind":copy.generation < self.generation
                })
            })
            .collect()
    }
    // Only reveal private choices when the owner explicitly opens the stage.
    // Leave these details out of the permanent recovery report.
    fn inspect(&self) -> Result<Value> {
        let mut report = self.view();
        let mut contexts = Vec::new();
        let mut peers = Vec::new();
        for (path, raw) in &self.contents.client {
            let parts: Vec<_> = path.split('/').collect();
            match parts.as_slice() {
                ["contexts", hash, "preferences"] => {
                    let saved: Value = serde_json::from_str(raw)?;
                    let aliases = |key: &str| {
                        saved[key]
                            .as_object()
                            .map(|map| map.keys().collect::<Vec<_>>())
                            .unwrap_or_default()
                    };
                    contexts.push(json!({
                        "context":hash, "services":aliases("services"), "apps":saved["apps"],
                        "app_defaults":saved["app_defaults"], "service_defaults":saved["service_defaults"],
                        "collections":aliases("collections"), "groups":aliases("groups"),
                        "bookmarks":aliases("bookmarks")
                    }));
                }
                ["federation", name] => {
                    let entry: Value = serde_json::from_str(raw)?;
                    let agreement: Signed<trust_network::federation::Agreement> =
                        serde_json::from_value(entry["agreement"].clone())?;
                    let terms = &agreement.body.terms;
                    peers.push(json!({
                        "name":name, "peer":entry["peer"], "outgoing":entry["outgoing"],
                        "revision":terms.revision, "through":terms.through,
                        "withdrawn":terms.withdraw, "receipt":!entry["receipt"].is_null(),
                        "action":"recheck with peer"
                    }));
                }
                _ => {}
            }
        }
        report["context_choices"] = json!(contexts);
        report["peer_review"] = json!(peers);
        Ok(report)
    }
    fn view(&self) -> Value {
        let content = &self.contents;
        let inv = &content.inventory;
        let c = &content.operator.network.body;
        json!({"manifest":self.manifest.to_string(),"generation":self.generation,"freshness":"unknown",
            "copies":self.copies(),"unavailable":self.unavailable,"missing_keys":snapshot::missing(inv),"external_signers":inv.external,
            "keys":inv.keys.iter().map(snapshot::name).collect::<Vec<_>>(),
            "collections":inv.collections.iter().map(|k|k.domain.collection.collection.to_string()).collect::<Vec<_>>(),
            "operator_keys":snapshot::continuity(inv),"missing_roles":snapshot::missing_roles(inv),"final_cutoff":c.retired,"archive":self.archive.is_some(),
            "network":c.network.id.to_string(),"ids":c.ids.id.to_string(),
            "preferences":inv.preferences,"review":content.client.keys().collect::<Vec<_>>(),
            "activation":"suspended","required":["recheck peers and external signers","authorize programs locally","rotate compromised credentials","issue a new kit"]})
    }
}
fn retrieve(pin: &Pin, kit: &Kit) -> Result<(Signed<Receipt>, Vec<u8>)> {
    let service = pin.route.body.service;
    let actor = kit.authority(service, pin.agreement)?;
    let reply = Wallet::new()?;
    let call = |action| pin.route.call(&actor, Some(pin.agreement), action);
    let Current(status) = call(GetStatus)? else {
        anyhow::bail!("status refused")
    };
    let expected = status.latest.context("no copies")?;
    ensure!(
        status.available && timestamp()? <= expected.body.retain_through,
        "missing or expired copy"
    );
    let version = expected.body.version;
    let ChallengeIssued(challenge) = call(BeginRecovery {
        version,
        recipient: reply.credential(),
    })?
    else {
        anyhow::bail!("challenge refused")
    };
    let c = &challenge.body;
    let now = timestamp()?;
    ensure!(
        c.method == pin.terms.method
            && c.through >= now
            && c.through <= now + pin.terms.seconds
            && c.through <= expected.body.retain_through,
        "unexpected challenge"
    );
    let Approved { attempt, through } = call(SubmitEvidence {
        challenge: challenge.reference()?,
    })?
    else {
        anyhow::bail!("additional decision or refusal")
    };
    ensure!(
        attempt == c.attempt && through == c.through && timestamp()? <= through,
        "wrong recovery approval"
    );
    let Snapshot { receipt, data } =
        pin.route
            .call(&reply, Some(pin.agreement), RetrieveSnapshot { attempt })?
    else {
        anyhow::bail!("retrieval refused")
    };
    ensure!(
        receipt == expected,
        "snapshot differs from approved receipt"
    );
    Ok((receipt, data))
}
pub(super) fn fetch(tty: &mut Console, path: &Path, archive: Option<&Path>) -> Result<Recovered> {
    let card: Card = serde_json::from_slice(&read(path, 128 * 1024)?)?;
    let words = ::backup::decode(&tty.password("Recovery words > ")?)?;
    let kit = card.unlock(&words)?;
    drop(words);
    let recipient = kit.recipient()?;
    let mut selected: Option<Bundle> = None;
    let mut unavailable = vec![];
    let mut copies = vec![];
    for pin in &card.body.providers {
        let (receipt, data) = match retrieve(pin, &kit) {
            Ok(copy) => copy,
            Err(e) => {
                unavailable.push(format!("{} {e}", pin.route.body.service.id));
                continue;
            }
        };
        let r = &receipt.body;
        let ad = ::backup::binding(receipt.issuer, r.agreement, r.version, r.predecessor)?;
        let bytes = ::backup::open_history(&recipient, &ad, &data)?;
        let bundle: Bundle = serde_json::from_slice(&bytes)?;
        bundle.verify(&card.body.minimum)?;
        copies.push(Observation {
            pin: pin.clone(),
            version: r.version,
            retain_through: r.retain_through,
            generation: bundle.manifest.body.generation,
            manifest: bundle.manifest.reference()?,
        });
        if let Some(previous) = &selected {
            ::backup::compatible(previous, &bundle)?;
            if previous.manifest.body.generation >= bundle.manifest.body.generation {
                continue;
            }
        }
        selected = Some(bundle);
    }
    let bundle = selected.with_context(|| format!("no verified copy {unavailable:?}"))?;
    let contents = snapshot::contents(&bundle)?;
    let mut wallets = vec![];
    let inv = &contents.inventory;
    for p in &inv.packages {
        let expected = match p.label.as_str() {
            "operator:network" => contents.operator.network.issuer,
            "operator:ids" => contents.operator.ids.issuer,
            other => {
                inv.keys
                    .iter()
                    .find(|k| snapshot::name(k) == other)
                    .context("unknown package")?
                    .credential
            }
        };
        ensure!(p.credential == expected, "unrelated signing key");
        wallets.push((p.label.clone(), p.wallet(&recipient)?));
    }
    let mut collections = vec![];
    for k in &inv.collections {
        let ad = snapshot::ad(k.domain, k.protected, &k.versions)?;
        let keys: Keys = serde_json::from_slice(&::backup::open(&recipient, &ad, &k.sealed)?)?;
        ensure!(
            k.domain == keys.domain && keys.versions.keys().copied().eq(k.versions.iter().copied()),
            "wrong collection key"
        );
        collections.push((k.protected, keys));
    }
    let archive = archive
        .map(|file| -> Result<Archive> {
            let data = read(file, ::backup::MAX_HISTORY_ENVELOPE)?;
            ensure!(
                Some(Address::of(&data)) == contents.archive,
                "mismatched independent archive"
            );
            let ad = snapshot::archive_ad(&contents.operator)?;
            let archive: Archive =
                serde_json::from_slice(&::backup::open_history(&recipient, &ad, &data)?)?;
            contents.operator.verify(Some(&archive.bulk))?;
            Ok(archive)
        })
        .transpose()?;
    Ok(Recovered {
        generation: bundle.manifest.body.generation,
        manifest: bundle.manifest.reference()?,
        contents,
        archive,
        wallets,
        collections,
        unavailable,
        copies,
    })
}

// Keep the stage binary. A JSON array of ciphertext integers can exceed
// the local recovery limit several times over even for a modest recording.
const FORMAT: &[u8] = b"tn/recovery-stage/2";
const STAGE_LIMIT: u64 = ::backup::MAX_HISTORY as u64 + 64 * 1024 * 1024;

fn staged(path: &Path, pass: &[u8]) -> Result<(Recovered, Zeroizing<[u8; 32]>)> {
    let bytes = read(path, STAGE_LIMIT)?;
    let salt = bytes
        .get(..16)
        .context("truncated recovery stage")?
        .try_into()?;
    let key = crate::vault::derive(pass, &salt)?;
    let plain = Zeroizing::new(crypto::aead::open(&key, FORMAT, &bytes[16..])?);
    Ok((serde_json::from_slice(&plain)?, key))
}

pub(super) fn run(home: &Path, tty: &mut Console, args: Restore) -> Result<Value> {
    let stage = home.join("recovery-stage");
    if let Some(card) = args.card {
        ensure!(args.action.is_none(), "stage first, then select an action");
        for entry in home.read_dir()? {
            ensure!(
                matches!(
                    entry?.file_name().to_str(),
                    Some("agent.lock" | "recovery-stage")
                ),
                "recovery requires an empty home"
            );
        }
        let state = fetch(tty, &card, args.archive.as_deref())?;
        let pass = if stage.exists() {
            let pass = tty.password("Passphrase > ")?;
            let (prior, _) = staged(&stage, &pass)?;
            ensure!(
                state.manifest == prior.manifest
                    && state.archive.is_some()
                    && prior.archive.is_none(),
                "expected the same snapshot and missing archive"
            );
            pass
        } else {
            tty.new_password()?
        };
        let salt = crypto::random()?;
        let key = crate::vault::derive(&pass, &salt)?;
        let bytes = Zeroizing::new(serde_json::to_vec(&state)?);
        let sealed = crypto::aead::seal(&key, FORMAT, &bytes)?;
        ensure!(
            sealed.len() as u64 + 16 <= STAGE_LIMIT,
            "recovery stage too large"
        );
        write(&stage, &[salt.as_slice(), &sealed].concat(), stage.exists())?;
        return Ok(state.view());
    }
    let pass = tty.password("Passphrase > ")?;
    let (state, key) = staged(&stage, &pass)?;
    let (selection, new, reader, prepare) = match args.action.context("use --card or inspect")? {
        Install::Inspect => return state.inspect(),
        Install::Activate { selection, prepare } => {
            ensure!(
                state.contents.operator.network.body.retired
                    && snapshot::continuity(&state.contents.inventory)
                    && state.archive.is_some(),
                "missing final evidence, operator keys or archives. Use rebuild"
            );
            approve(
                tty,
                "Verify the final cutoff, original IPC locations and exclusive custody. Confirm all former writers are fenced. Suspend inherited grants and peer imports.",
            )?;
            (selection, None, None, prepare)
        }
        Install::Rebuild {
            network,
            reader,
            apply,
            selection,
        } => {
            crate::sign::check_label(&network)?;
            ensure!(
                !state
                    .contents
                    .client
                    .contains_key(&format!("networks/{network}")),
                "use a fresh network name"
            );
            if !apply {
                return Ok(
                    json!({"applied":false,"new_network":network,"suspended":state.view(),"next":"enroll selected identities independently"}),
                );
            }
            approve(
                tty,
                &format!(
                    "Create new authority {network}. Preserve prior pins separately and leave old histories suspended."
                ),
            )?;
            (selection, Some(network), reader, false)
        }
    };
    install(
        home,
        tty,
        &pass,
        state,
        Options {
            selection,
            new,
            reader,
            prepare,
        },
        &key,
    )
}

fn allowed(path: &str) -> bool {
    let parts: Vec<_> = path.split('/').collect();
    parts.iter().all(|v| {
        !v.is_empty()
            && *v != "."
            && *v != ".."
            && v.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
    })
}
fn put(dir: &Path, name: &str, data: &[u8]) -> Result<()> {
    ensure!(allowed(name), "unsafe restore location");
    write(&dir.join(name), data, false)
}
fn participant(dir: &Path, state: &Recovered, s: &Selection, rebuild: bool) -> Result<()> {
    for (path, raw) in &state.contents.client {
        let parts: Vec<_> = path.split('/').collect();
        let include = match parts.as_slice() {
            ["context"] | ["selections", _] | ["rotations", _] | ["federation", _] => !rebuild,
            ["networks", _] | ["received", _] => true,
            ["contexts", _, "preferences"] => s.preferences,
            ["contexts", _, "reader-grants", _] => !rebuild,
            _ => anyhow::bail!("unrecognized participant component"),
        };
        if include {
            put(dir, path, raw.as_bytes())?;
        }
    }
    if let Some(archive) = &state.archive {
        for (path, raw) in &archive.collections {
            let parts: Vec<_> = path.split('/').collect();
            let ["contexts", hash, kind, _] = parts.as_slice() else {
                anyhow::bail!("invalid private path")
            };
            let body: Value = serde_json::from_str(raw)?;
            let domain: Domain = serde_json::from_value(body["domain"].clone())?;
            ensure!(
                snapshot::context(domain)? == *hash && matches!(*kind, "private" | "vaults"),
                "invalid collection location"
            );
            if s.collection.contains(&domain.collection.collection) && !rebuild {
                put(dir, path, raw.as_bytes())?;
            }
        }
    }
    Ok(())
}

fn operator(dir: &Path, home: &Path, state: &Recovered, owners: &[Id]) -> Result<()> {
    let archive = state.archive.as_ref().context("missing history")?;
    let op = &state.contents.operator;
    op.verify(Some(&archive.bulk))?;
    for (name, bytes) in op.directory.iter().chain(archive.bulk.iter()) {
        ensure!(
            matches!(
                name.as_str(),
                "pins" | "network/attachment.json" | "ids/attachment.json"
            ) || name.starts_with("network/providers/")
                || name.starts_with("ids/providers/"),
            "unexpected operator component"
        );
        if name.starts_with("ids/providers/")
            && name.contains("/payloads/")
            && name.ends_with("/bytes")
        {
            put(dir, name, &::backup::operator::decode_payload(bytes)?)?;
        } else {
            put(dir, name, bytes.as_bytes())?;
        }
    }
    let pins: Value = load(&dir.join("pins"))?;
    let original: PathBuf = serde_json::from_value(pins["network"]["endpoint"].clone())?;
    ensure!(
        home.join("operator/directory") == original,
        "different original location, use rebuild"
    );
    for role in ["network", "ids"] {
        let wallet = &state
            .wallets
            .iter()
            .find(|(name, _)| *name == format!("operator:{role}"))
            .context("missing operator key")?
            .1;
        save(&dir.join(role).join("wallet.json"), wallet, false)?;
    }
    let mut cmd = node(dir)?;
    cmd.arg("reconcile");
    for id in owners {
        cmd.arg("--owner").arg(id.to_string());
    }
    let mut child = cmd.stdin(Stdio::piped()).spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(&op.network)?)?;
    ensure!(child.wait()?.success(), "operator reconciliation failed");
    Ok(())
}

struct Options {
    selection: Selection,
    new: Option<String>,
    reader: Option<String>,
    prepare: bool,
}
#[derive(Serialize, Deserialize)]
struct Prepared {
    choice: Address,
    files: std::collections::BTreeMap<String, Address>,
}
fn hashes(
    base: &Path,
    dir: &Path,
    out: &mut std::collections::BTreeMap<String, Address>,
) -> Result<()> {
    for entry in dir.read_dir()? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            hashes(base, &path, out)?;
        } else {
            ensure!(entry.file_type()?.is_file(), "unexpected staged entry");
            out.insert(
                path.strip_prefix(base)?
                    .to_str()
                    .context("invalid path")?
                    .into(),
                Address::of(&read(&path, ::backup::MAX_HISTORY as u64)?),
            );
        }
    }
    Ok(())
}
fn install(
    home: &Path,
    tty: &mut Console,
    pass: &[u8],
    state: Recovered,
    options: Options,
    local_key: &[u8; 32],
) -> Result<Value> {
    let Options {
        selection,
        new,
        reader,
        prepare,
    } = options;
    let binding = Zeroizing::new(::backup::hmac(local_key, b"tn/installation/1")?);
    let target = home.join(".installing");
    let intent = home.join(".installation");
    let choice = Address::of(&serde_json::to_vec(&(
        state.manifest,
        &selection.key,
        &selection.collection,
        selection.preferences,
        &new,
        &reader,
    ))?);
    approve(
        tty,
        &format!(
            "Install keys {:?}, collections {:?}, preferences {}. Check all destinations and approve programs afresh.",
            selection.key, selection.collection, selection.preferences
        ),
    )?;
    if intent.exists() {
        let (prepared, tag): (Prepared, [u8; 32]) = load(&intent)?;
        ::backup::verify_tag(&binding, &serde_json::to_vec(&prepared)?, &tag)?;
        ensure!(prepared.choice == choice, "resume with the same selection");
        let mut files = Default::default();
        hashes(&target, &target, &mut files)?;
        for (name, hash) in prepared.files {
            let actual = match files.remove(&name) {
                Some(h) => h,
                None => Address::of(&read(&home.join(name), ::backup::MAX_HISTORY as u64)?),
            };
            ensure!(actual == hash, "staged data changed");
        }
        ensure!(files.is_empty(), "unexpected staged file");
    } else {
        for entry in home.read_dir()? {
            ensure!(
                matches!(
                    entry?.file_name().to_str(),
                    Some("agent.lock" | "recovery-stage" | ".installing")
                ),
                "conflicting home"
            );
        }
        if target.exists() {
            fs::remove_dir_all(&target)?;
        }
        private(&target)?;
        participant(&target, &state, &selection, new.is_some())?;
        let path = target.join("vault.json");
        Vault::init(path.clone(), pass)?;
        let mut vault = Vault::unlock(path, pass)?;
        let mut owners = vec![];
        for label in &selection.key {
            let key = state
                .contents
                .inventory
                .keys
                .iter()
                .find(|k| snapshot::name(k) == *label)
                .context("unknown signing key")?;
            let wallet = &state
                .wallets
                .iter()
                .find(|(name, _)| name == label)
                .context("missing signing key")?
                .1;
            ensure!(key.credential == wallet.credential(), "credential mismatch");
            crate::backup::compatible(&vault.keys(), key)?;
            approve(
                tty,
                &format!(
                    "Install {label:?} fingerprint {}",
                    Address::of(&key.credential.key)
                ),
            )?;
            vault.install_copy(
                key,
                Wallet::from_json(&Zeroizing::new(serde_json::to_vec(wallet)?))?,
            )?;
            owners.push(key.credential.id);
        }
        for id in &selection.collection {
            ensure!(
                new.is_none(),
                "rebuild leaves old collection histories suspended"
            );
            let (protected, keys) = state
                .collections
                .iter()
                .find(|(_, k)| k.domain.collection.collection == *id)
                .context("missing collection key")?;
            if *protected {
                let password = tty.new_password()?;
                ensure!(
                    password.as_slice() != pass,
                    "use an independent password vault passphrase"
                );
                vault
                    .safes
                    .push(crate::secrets::Safe::reseal(keys, &password)?);
            } else {
                vault
                    .collections
                    .push(serde_json::from_slice(&Zeroizing::new(
                        serde_json::to_vec(keys)?,
                    ))?);
            }
            vault.dirty = true;
        }
        if let Some(label) = &reader {
            crate::sign::check_label(label)?;
            ensure!(
                !state
                    .contents
                    .inventory
                    .keys
                    .iter()
                    .any(|k| &k.identity == label),
                "use a new name for the reader"
            );
            approve(
                tty,
                &format!("Create fresh independent reader {label:?} without enrollment"),
            )?;
            let wallet = Wallet::new()?;
            let key = Key {
                identity: label.clone(),
                name: "initial".into(),
                credential: wallet.credential(),
            };
            vault.insert(&key, wallet)?;
        }
        vault.save()?;
        if new.is_none() {
            operator(&target.join("operator"), home, &state, &owners)?;
        }
        if let Some(alias) = &new {
            prepare_network(home, &target, alias, &state, &selection)?;
        }
        File::open(&target)?.sync_all()?;
        let mut prepared = Prepared {
            choice,
            files: Default::default(),
        };
        hashes(&target, &target, &mut prepared.files)?;
        let tag = ::backup::hmac(&binding, &serde_json::to_vec(&prepared)?)?;
        save(&intent, &(prepared, tag), false)?;
    }
    if prepare {
        return Ok(json!({"prepared":true,"applied":false}));
    }
    for entry in target.read_dir()? {
        let entry = entry?;
        let destination = home.join(entry.file_name());
        ensure!(!destination.try_exists()?, "installation conflict");
        fs::rename(entry.path(), destination)?;
        File::open(home)?.sync_all()?;
    }
    let report = state.view();
    save(&home.join("recovery-report"), &report, true)?;
    fs::remove_file(home.join("recovery-stage"))?;
    fs::remove_file(intent)?;
    fs::remove_dir(target)?;
    File::open(home)?.sync_all()?;
    Ok(
        json!({"applied":true,"new_network":new,"manifest":state.manifest.to_string(),"status":"stopped","next":"review pins and grants and create a fresh kit"}),
    )
}

fn prepare_network(
    home: &Path,
    target: &Path,
    alias: &str,
    state: &Recovered,
    selection: &Selection,
) -> Result<()> {
    let result = node(&target.join("operator"))?
        .arg("stage-new")
        .arg(alias)
        .output()?;
    ensure!(
        result.status.success(),
        "new operator failed {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let pins: Value = serde_json::from_slice(&result.stdout)?;
    let network: trust_network::Authority = serde_json::from_value(pins["network"].clone())?;
    ensure!(
        network.endpoint.local_path()? == home.join("operator/directory"),
        "wrong staged location"
    );
    save(&target.join("networks").join(alias), &network, false)?;
    if selection.preferences {
        let old = state.contents.operator.network.issuer;
        for key in &state.contents.inventory.keys {
            if !selection.key.contains(&snapshot::name(key)) {
                continue;
            }
            let subject = key.credential.id;
            let from = Address::of(&serde_json::to_vec(&(subject, old))?);
            let to = Address::of(&serde_json::to_vec(&(subject, network.issuer))?);
            if let Some(raw) = state
                .contents
                .client
                .get(&format!("contexts/{from}/preferences"))
            {
                let prefs: Value = serde_json::from_str(raw)?;
                let apps = json!({"apps":prefs["apps"],"app_defaults":prefs["app_defaults"]});
                save(
                    &target
                        .join("contexts")
                        .join(to.to_string())
                        .join("preferences"),
                    &apps,
                    true,
                )?;
            }
        }
    }
    Ok(())
}
