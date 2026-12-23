//! Freeze an inclusion policy at setup. A routine backup can only reuse the
//! sealed keys in it and public wrapping material.
use super::*;
use std::collections::BTreeSet;

pub fn name(k: &Key) -> String {
    format!("{}/{}", k.identity, k.name)
}
pub fn missing(inv: &Inventory) -> Vec<String> {
    inv.keys
        .iter()
        .filter(|k| {
            !inv.packages
                .iter()
                .any(|p| p.label == name(k) && p.credential == k.credential)
        })
        .map(name)
        .collect()
}
pub fn continuity(inv: &Inventory) -> bool {
    missing_roles(inv).is_empty()
}
pub fn missing_roles(inv: &Inventory) -> Vec<&'static str> {
    ["network", "ids"]
        .into_iter()
        .filter(|role| {
            !inv.packages
                .iter()
                .any(|p| p.label == format!("operator:{role}"))
        })
        .collect()
}
pub fn context(domain: Domain) -> Result<String> {
    Ok(Address::of(&serde_json::to_vec(&(
        domain.collection.subject,
        domain.issuer,
    ))?)
    .to_string())
}
pub fn ad(domain: Domain, protected: bool, versions: &[u32]) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(&(
        "tn/collection-key/1",
        domain,
        protected,
        versions,
    ))?)
}
pub fn select(
    home: &Path,
    tty: &mut Console,
    vault: &Vault,
    s: Selection,
    public: [u8; 32],
    policy: Option<&Path>,
) -> Result<Inventory> {
    let keys = vault.keys();
    let external = match policy {
        Some(path) => crate::policy::Policy::load(Some(path))?
            .external
            .into_iter()
            .map(|e| e.key)
            .collect(),
        None => vec![],
    };
    let mut packages = vec![];
    let mut collections = vec![];
    let recipient = Address::of(&public);
    approve(
        tty,
        &format!(
            "Save current public inventory, network state and pins to {recipient}. Include preferences {}. Signing keys {:?}. Collections {:?}. Both operator keys are required for continuity. Other keys require a surviving signer or separate replacement.",
            s.preferences, s.key, s.collection
        ),
    )?;
    for label in s.key {
        let key = keys
            .iter()
            .find(|k| name(k) == label)
            .context("missing exportable signing key")?;
        approve(
            tty,
            &format!(
                "Seal {label:?} credential {} for {recipient}. A holder of both kit components can sign as this persona.",
                Address::of(&key.credential.key)
            ),
        )?;
        packages.push(Package::wrap(
            label,
            vault.wallet(key).context("missing key")?,
            &public,
        )?);
    }
    for id in s.collection {
        let mut matches = vault
            .collections
            .iter()
            .filter(|keys| keys.domain.collection.collection == id);
        let mut passwords = vault
            .safes
            .iter()
            .filter(|safe| safe.domain().collection.collection == id);
        let key = matches.next();
        let safe = passwords.next();
        ensure!(
            matches.next().is_none()
                && passwords.next().is_none()
                && key.is_some() != safe.is_some(),
            "unknown or ambiguous collection"
        );
        let protected = safe.is_some();
        approve(
            tty,
            &format!(
                "Include current decryption keys for {id} and permit separate encrypted archives to {recipient}. Password vault {protected}."
            ),
        )?;
        let unlocked;
        let key = if let Some(safe) = safe {
            unlocked = safe.export(&tty.password("Vault passphrase > ")?)?;
            &unlocked
        } else {
            key.unwrap()
        };
        let domain = key.domain;
        let versions: Vec<_> = key.versions.keys().copied().collect();
        let mut bytes = Zeroizing::new(Vec::with_capacity(1024 + versions.len() * 192));
        serde_json::to_writer(&mut *bytes, key)?;
        let sealed = ::backup::seal(&public, &ad(domain, protected, &versions)?, &bytes)?;
        collections.push(CollectionKey {
            domain,
            protected,
            versions,
            sealed,
        });
    }
    let vault_digest = Address::of(&read(&home.join("vault.json"), 64 * 1024 * 1024)?);
    Ok(Inventory {
        keys,
        external,
        packages,
        collections,
        preferences: s.preferences,
        vault_digest,
    })
}
pub fn export(home: &Path, public: &[u8; 32], roles: &[String], retire: bool) -> Result<Export> {
    let mut cmd = node(&home.join("operator"))?;
    cmd.arg("snapshot")
        .arg("--recipient")
        .arg(Address::from_bytes(*public).to_string());
    for role in roles {
        cmd.arg("--role").arg(role);
    }
    if retire {
        cmd.arg("--retire");
    }
    let out = cmd.output()?;
    ensure!(
        out.status.success(),
        "node export failed {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result: Export = serde_json::from_slice(&out.stdout)?;
    result.operator.verify(Some(&result.bulk))?;
    Ok(result)
}
fn names(path: &Path) -> Result<Vec<String>> {
    if !path.exists() {
        return Ok(vec![]);
    }
    ensure!(
        path.symlink_metadata()?.is_dir(),
        "invalid client directory"
    );
    let mut names = vec![];
    for entry in path.read_dir()? {
        let entry = entry?;
        let label = entry
            .file_name()
            .into_string()
            .map_err(|_| anyhow::anyhow!("invalid name"))?;
        ensure!(
            !label.starts_with(".issue-"),
            "resolve pending federation offer first"
        );
        if label.starts_with('.') {
            continue;
        }
        ensure!(!entry.file_type()?.is_symlink(), "unexpected client link");
        names.push(label);
    }
    Ok(names)
}
fn file(home: &Path, path: &str, files: &mut Files) -> Result<()> {
    let full = home.join(path);
    if full.try_exists()? {
        ensure!(full.symlink_metadata()?.is_file(), "invalid local file");
        let data = fs::read_to_string(full)?;
        let _: Value = serde_json::from_str(&data)?;
        files.insert(path.to_string(), data);
    }
    Ok(())
}
pub(super) fn capture(home: &Path, inv: &Inventory) -> Result<(Files, Files)> {
    let mut files = Files::new();
    let mut data = Files::new();
    file(home, "context", &mut files)?;
    for kind in [
        "networks",
        "selections",
        "rotations",
        "received",
        "federation",
    ] {
        for n in names(&home.join(kind))? {
            file(home, &format!("{kind}/{n}"), &mut files)?;
        }
    }
    for hash in names(&home.join("contexts"))? {
        let _: Address = hash.parse()?;
        let dir = format!("contexts/{hash}");
        if inv.preferences {
            file(home, &format!("{dir}/preferences"), &mut files)?;
        }
        for n in names(&home.join(&dir).join("reader-grants"))? {
            file(home, &format!("{dir}/reader-grants/{n}"), &mut files)?;
        }
        for kind in ["private", "vaults"] {
            for n in names(&home.join(&dir).join(kind))? {
                let path = format!("{dir}/{kind}/{n}");
                let state: Value = load(&home.join(&path))?;
                let domain: Domain = serde_json::from_value(state["domain"].clone())?;
                if let Some(key) = inv
                    .collections
                    .iter()
                    .find(|k| k.domain == domain && k.protected == (kind == "vaults"))
                {
                    ensure!(
                        context(domain)? == hash
                            && state["version"].as_u64() == key.versions.last().map(|n| *n as u64),
                        "collection key changed, review policy"
                    );
                    ensure!(
                        state["pending"].as_array().is_some_and(|p| p.is_empty()),
                        "reconcile pending edits first"
                    );
                    file(home, &path, &mut data)?;
                }
            }
        }
    }
    Ok((files, data))
}
pub fn archive_ad(oper: &Operator) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(&(
        "tn/history/1",
        oper.network.reference()?,
        oper.ids.reference()?,
    ))?)
}
pub fn publish(
    (client, collections): (Files, Files),
    plan: &mut Plan,
    path: &Path,
    operator: Operator,
    bulk: Files,
    archive: Option<PathBuf>,
) -> Result<()> {
    ensure!(
        plan.providers.iter().any(Destination::active),
        "no active providers"
    );
    let retired = operator.network.body.retired;
    let reference = if let Some(file) = archive {
        let bytes = Zeroizing::new(serde_json::to_vec(&Archive { bulk, collections })?);
        let sealed = ::backup::seal_history(&plan.public, &archive_ad(&operator)?, &bytes)?;
        write(&file, &sealed, false)?;
        let digest = Address::of(&sealed);
        ensure!(
            digest == Address::of(&read(&file, ::backup::MAX_HISTORY_ENVELOPE)?),
            "incomplete archive"
        );
        Some(digest)
    } else {
        None
    };
    let parts = vec![
        ("operator".into(), serde_json::to_vec(&operator)?),
        ("inventory".into(), serde_json::to_vec(&plan.inventory)?),
        ("participant".into(), serde_json::to_vec(&client)?),
        ("archive".into(), serde_json::to_vec(&reference)?),
    ];
    let bundle = Bundle::build(&plan.signer, plan.history.clone(), parts)?;
    let bytes = Zeroizing::new(serde_json::to_vec(&bundle)?);
    let mut attempted = false;
    for p in &mut plan.providers {
        attempted |= p.queue(bundle.manifest.body.generation, &plan.public, &bytes)?;
    }
    ensure!(attempted, "previous delivery pending, use recovery retry");
    plan.history = bundle.history()?;
    plan.final_cutoff = retired;
    save(path, plan, true)?;
    providers::deliver(plan, path)
}
pub fn contents(bundle: &Bundle) -> Result<Contents> {
    let part = |name: &str| -> Result<&[u8]> {
        Ok(&bundle
            .parts
            .iter()
            .find(|(n, _)| n == name)
            .context("missing component")?
            .1)
    };
    ensure!(bundle.parts.len() == 4, "unknown component");
    let contents = Contents {
        operator: serde_json::from_slice(part("operator")?)?,
        inventory: serde_json::from_slice(part("inventory")?)?,
        client: serde_json::from_slice(part("participant")?)?,
        archive: serde_json::from_slice(part("archive")?)?,
    };
    contents.operator.verify(None)?;
    let mut unique = BTreeSet::new();
    for p in &contents.inventory.packages {
        ensure!(
            unique.insert((&p.label, p.credential.id)),
            "duplicate key package"
        );
    }
    Ok(contents)
}
