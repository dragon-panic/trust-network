//! Holding ciphertext is an independent operator contract. An accepted
//! private description can refer to the same root across many contracts.
use super::*;
use std::collections::BTreeMap;
use trust_network::{
    Credential, Signed, archive, cas,
    data::Blocks,
    profiles,
    resources::{Payload, Record},
};

#[derive(Serialize, Deserialize)]
pub(super) struct Retention {
    provider: Credential,
    agreement: Id,
    through: u64,
    blocks: Vec<(archive::Block, Id)>,
    update: Option<Signed<Record>>,
    entry: Entry,
    fingerprint: Payload,
}

struct Staged<'a> {
    space: &'a Space,
    ids: Vec<Id>,
}
impl Drop for Staged<'_> {
    fn drop(&mut self) {
        for id in &self.ids {
            let _ = self.space.remove(&id.to_string());
        }
    }
}

impl Desk {
    pub(super) fn retain(&mut self, index: usize) -> Result<()> {
        ensure!(
            !self.offline && self.space.load::<Retention>("retention")?.is_none(),
            "offline or earlier storage request pending"
        );
        let personal = self.library[index].clone();
        let mut entry = personal.entry;
        let provider = *self
            .account
            .suppliers
            .first()
            .context("select a supplier first")?;
        let through = shares::now()? + 31_536_000;
        self.approve(&format!(
            "Read {} r{} and prepare a year of zero-price storage at {} through {}",
            entry.name, personal.pin.revision, provider, through
        ))?;
        let network = &self.account.network;
        let signer = &self.account.signer;
        let supplier = network.locate(provider, profiles::ARCHIVE)?.credential;
        let current = network
            .open_collection(signer, personal.pin.item.collection)?
            .client()
            .read(personal.pin.item, &personal.pin.schema)?;
        ensure!(
            library::exact(&current)? == personal.pin,
            "entry changed, refresh"
        );
        let mut staged = Staged {
            space: &self.space,
            ids: vec![],
        };
        let mut blocks = BTreeMap::new();
        let mut stage = |hash, bytes: &[u8]| -> Result<()> {
            if let std::collections::btree_map::Entry::Vacant(slot) = blocks.entry(hash) {
                let id = self.space.draft(bytes)?;
                staged.ids.push(id);
                let block = archive::Block::of(bytes)?;
                ensure!(hash == block.hash, "invalid staged block");
                slot.insert((block, id));
            }
            Ok(())
        };
        let (sealed, update) = if let Some(root) = &entry.stream.root {
            let pool = archive::Pool::connect(
                network,
                signer,
                provider,
                &self.account.suppliers,
                &self.cache,
            )?;
            let length = entry.stream.payload()?.length;
            let mut sealed = Vec::new();
            cas::read_child_batched(
                &cas::Child {
                    share: root.clone(),
                    logical_bytes: length,
                },
                0..length,
                |hash| {
                    let bytes = pool.fetch(provider, hash)?;
                    stage(hash, &bytes)?;
                    Ok(bytes)
                },
                |batch| pool.prepare(provider, batch),
                &mut sealed,
            )?;
            (sealed, false)
        } else {
            let sealed = self.account.read_private(&entry, &self.cache)?;
            let (root, _) = cas::pack(
                &sealed[..],
                sealed.len() as u64,
                &[],
                cas::Mode::Large,
                stage,
            )?;
            entry.stream.root = Some(root);
            (sealed, true)
        };
        let mut bytes = entry.stream.open(&sealed)?;
        let fingerprint = Payload::of(&bytes);
        crypto::wipe(&mut bytes);
        let total = blocks
            .values()
            .map(|(b, _)| u64::from(b.bytes))
            .sum::<u64>();
        self.approve(&format!("Retain {} verified blocks ({total} bytes) at {provider}, zero credits through {through}{}",blocks.len(),
            if update {" and save a new private description with this root"} else {" using this same root"}))?;
        let update = if update {
            Some(self.account.describe(
                self.secret()?,
                &entry,
                personal.pin.item,
                personal.pin.revision + 1,
            )?)
        } else {
            None
        };
        let job = Retention {
            provider: supplier,
            agreement: Id::new()?,
            through,
            blocks: blocks.into_values().collect(),
            update,
            entry,
            fingerprint,
        };
        self.space.save("retention", &job)?;
        staged.ids.clear();
        drop(staged);
        self.finish_storage(job)
    }

    pub(super) fn finish_storage(&mut self, job: Retention) -> Result<()> {
        self.live()?;
        ensure!(
            self.account.suppliers.contains(&job.provider.id) && job.through > shares::now()?,
            "restore supplier selection or review expired storage"
        );
        let mut buyer = archive::open(&self.account.network, &self.account.signer, job.provider)?;
        let inventory = job.blocks.iter().map(|(b, _)| *b).collect::<Vec<_>>();
        let receipts = buyer.retain(job.agreement, &inventory, job.through, |hash| {
            let pos = job
                .blocks
                .binary_search_by_key(&hash, |(b, _)| b.hash)
                .map_err(|_| anyhow::anyhow!("unknown staged block"))?;
            self.draft(job.blocks[pos].1)
        })?;
        self.space
            .save(&format!("storage-{}", job.agreement), &receipts)?;
        if let Some(record) = job.update {
            self.live()?;
            if let Ok(Some(pin)) = self.account.competing(&record) {
                self.space.remove("retention")?;
                for (_, id) in job.blocks {
                    self.space.remove(&id.to_string())?;
                }
                self.page("library")?;
                anyhow::bail!(
                    "retention confirmed, competing description r{} {} remains in place",
                    pin.revision,
                    pin.digest
                );
            }
            let pin = self.account.submit(&record)?;
            let mut known: Vec<(Payload, Personal)> =
                self.space.load("matches")?.unwrap_or_default();
            known.retain(|(_, p)| p.pin.item != pin.item);
            known.push((
                job.fingerprint,
                Personal {
                    pin,
                    entry: job.entry,
                },
            ));
            self.space.save("matches", &known)?;
        }
        self.space.remove("retention")?;
        for (_, id) in job.blocks {
            self.space.remove(&id.to_string())?;
        }
        println!(
            "Retention confirmed · {} blocks through {}",
            inventory.len(),
            job.through
        );
        self.page("library")
    }
}
