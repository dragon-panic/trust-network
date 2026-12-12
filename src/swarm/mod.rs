//! Participant-operated storage. A signed offer authorizes no transfer by itself.
use crate::{
    crypto::{Address, Credential, Id, Signed, Statement, Wallet},
    identity::{IdentityData, Locator},
    lab::Lab,
    reader::load,
    store::atomic_write,
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

pub mod custody;
pub mod delivery;
pub mod download;
pub mod retention;
pub mod service;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provider {
    pub endpoint: PathBuf,
    pub payout: Credential,
    pub capacity: u64,
    pub period_seconds: u64,
    /// Whole lab credits per accepted inventory and period.
    pub installment: u64,
    /// Whole lab credits per started KiB on a verified delivery.
    pub credits_per_kib: u64,
}
impl Statement for Provider {
    const SCHEMA: &'static str = "swarm/provider-offer/1";
}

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

/// The network operator chooses whom to introduce to this participant.
pub fn enroll(lab: &Lab, provider: &Signed<Provider>, callers: &[Id]) -> Result<()> {
    provider.verify(provider.issuer)?;
    let admin = lab.wallet("network")?;
    let ids_admin = lab.wallet("ids")?;
    let ids = IdentityData::at(&lab.providers, ids_admin.credential());
    let dir = lab.directory()?;
    let locator = Locator {
        ids: ids_admin.credential(),
        access_point: "local".into(),
    };
    if ids.credential(provider.issuer.id).ok() != Some(provider.issuer) {
        ids.associate(&ids_admin, None, provider.issuer)?;
    }
    if dir
        .local_record(provider.issuer.id)
        .ok()
        .map(|b| b.body.locator)
        != Some(locator.clone())
    {
        dir.assign(&admin, provider.issuer.id, None, locator)?;
    }
    let ncs = lab.ncs()?;
    let controller = lab.wallet("ncs")?;
    for actor in callers {
        ncs.permit(&controller, *actor, provider.issuer.id, true)?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stored {
    pub address: Address,
    pub bytes: u32,
}
pub mod settlement;
pub mod tracker;
