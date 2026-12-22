//! Participant-operated storage. A signed offer authorizes no transfer by itself.
use anyhow::{Result, ensure};
use std::{fs, os::unix::fs::DirBuilderExt, path::Path};
use {
    crypto::{Credential, Id, Signed, Wallet},
    service_host::Network,
    store::atomic_write,
    store::load,
};

pub mod custody;
pub mod delivery;
pub mod download;
pub mod retention;
pub mod service;

pub use ::custody::{Provider, Stored};
pub mod decisions;
pub mod membership;
pub fn initialize(
    path: &Path,
    capacity: u64,
    period_seconds: u64,
    installment: u64,
    credits_per_kib: u64,
    payout: Option<Credential>,
) -> Result<Signed<Provider>> {
    ensure!(
        capacity > 0 && period_seconds > 0,
        "positive capacity and period required"
    );
    let parent = path
        .parent()
        .filter(|x| !x.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()?;
    let endpoint = parent.join(
        path.file_name()
            .ok_or_else(|| anyhow::anyhow!("missing participant name"))?,
    );
    ensure!(!endpoint.try_exists()?, "participant already exists");
    let tmp = parent.join(format!(".participant-{}", Id::new()?));
    fs::DirBuilder::new().mode(0o700).create(&tmp)?;
    let result = (|| {
        let wallet = Wallet::new()?;
        let profile = wallet.sign(Provider {
            endpoint: endpoint.clone(),
            payout: payout.unwrap_or(wallet.credential()),
            capacity,
            period_seconds,
            installment,
            credits_per_kib,
        })?;
        atomic_write(&tmp.join("wallet.json"), &serde_json::to_vec(&wallet)?)?;
        atomic_write(&tmp.join("offer.json"), &serde_json::to_vec(&profile)?)?;
        fs::rename(&tmp, &endpoint)?;
        fs::File::open(parent)?.sync_all()?;
        Ok(profile)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(tmp);
    }
    result
}

pub fn offer(path: &Path) -> Result<Signed<Provider>> {
    let profile: Signed<Provider> = load(path)?;
    profile.verify(profile.issuer)?;
    Ok(profile)
}

pub mod settlement;
/// An operator supplies either one signed offer or a list of independent
/// suppliers. Storage endpoints never choose the buyer's other providers.
pub fn suppliers(path: &Path) -> Result<Vec<Signed<Provider>>> {
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum Source {
        One(Signed<Provider>),
        Several(Vec<Signed<Provider>>),
    }
    let suppliers = match load(path)? {
        Source::One(p) => vec![p],
        Source::Several(v) => v,
    };
    let mut ids = std::collections::BTreeSet::new();
    ensure!(
        (1..=32).contains(&suppliers.len()),
        "expected one to 32 suppliers"
    );
    for s in &suppliers {
        s.verify(s.issuer)?;
        ensure!(ids.insert(s.issuer.id), "duplicate supplier");
    }
    Ok(suppliers)
}
pub fn account(
    lab: &Network,
    actor: &Wallet,
    owner: Id,
) -> Result<Signed<payment::budget::Account>> {
    let result: Signed<payment::budget::Account> =
        decisions::Decision::Account(owner).call(lab, actor)?;
    result.verify(lab.attachment.role("payment")?)?;
    ensure!(result.body.owner == owner, "unrelated account statement");
    Ok(result)
}
