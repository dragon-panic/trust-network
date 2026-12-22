//! IDS operator policy. The IDS domain only sees a callback for a verified local file.
//! Keep the exact staged inventory until all batches have durable receipts.
use anyhow::{Context, Result, ensure};
use crypto::Signed;
use crypto::{Id, Wallet};
use market::{Block, Receipt};
use protocol::resources::{Data, Exact, Payload};
use serde::Serialize;
use service_host::Network;
use std::collections::BTreeMap;
use std::{fs, path::Path};

#[derive(Serialize, serde::Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub supplier: Id,
    pub small: bool,
    pub lifetime: u64,
}

#[derive(Serialize, serde::Deserialize)]
struct Deposit {
    id: Id,
    through: u64,
    root: layout::Share,
    inventory: Vec<Block>,
}

pub fn retain(
    lab: &Network,
    customer: &Wallet,
    policy: Policy,
    pin: &Exact,
    payload: Payload,
    path: &Path,
) -> Result<Data> {
    let network = lab.authority()?;
    let supplier = network
        .locate(policy.supplier, protocol::profiles::ARCHIVE)?
        .credential;
    let now = types::now()?;
    ensure!(policy.lifetime > 0, "empty retention term");
    let dir = lab
        .path
        .join("deposits")
        .join(pin.digest.to_string())
        .join(supplier.id.to_string())
        .join(if policy.small { "small" } else { "large" });
    fs::create_dir_all(&dir)?;
    let lock = fs::File::open(&dir)?;
    lock.lock()?;
    let plan = dir.join("inventory");
    let blocks = dir.join("blocks");
    let receipts = dir.join("receipts");
    let deposit: Deposit = if plan.try_exists()? {
        store::load(&plan)?
    } else {
        fs::create_dir_all(&blocks)?;
        let mut inventory = BTreeMap::new();
        let (root, _) = layout::pack(
            fs::File::open(path)?,
            payload.length,
            &[],
            if policy.small {
                layout::Mode::Small
            } else {
                layout::Mode::Large
            },
            |hash, bytes| {
                inventory.insert(hash, Block::of(bytes)?);
                store::install_or_compare(&blocks.join(hash.to_string()), bytes)
            },
        )?;
        let deposit = Deposit {
            id: Id::new()?,
            through: now.checked_add(policy.lifetime).context("term overflow")?,
            root,
            inventory: inventory.into_values().collect(),
        };
        store::save(&plan, &deposit)?;
        deposit
    };
    ensure!(deposit.through > now, "retention expired");
    let mut buyer = market::open(network, customer, supplier)?;
    let confirmed: Vec<Signed<Receipt>> =
        buyer.retain(deposit.id, &deposit.inventory, deposit.through, |hash| {
            Ok(fs::read(blocks.join(hash.to_string()))?)
        })?;
    store::save(&receipts, &confirmed)?;
    if blocks.try_exists()? {
        fs::remove_dir_all(blocks)?;
    }
    Ok(Data::ArchiveLink {
        service: supplier.id,
        root: deposit.root,
    })
}
