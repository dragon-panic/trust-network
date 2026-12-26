//! Physical blocks are addressed by hash and encrypted at rest. A pin file
//! references the exact order, including repeats. Its final rename commits it.
use super::*;
use market::{BLOCK_LIMIT, Block, Cache};
use protocol::resources::{Exact, Payload};
use serde::Deserialize;
use std::collections::BTreeSet;

#[derive(Serialize, Deserialize)]
struct Manifest {
    owner: Address,
    id: Id,
    chunks: Vec<Address>,
    protected: Vec<u8>,
}
#[derive(Serialize, Deserialize)]
pub struct Saved<T> {
    pub revision: Exact,
    pub payload: Payload,
    pub details: T,
}

pub struct Local {
    root: PathBuf,
    key: [u8; 32],
    limit: u64,
}
impl Drop for Local {
    fn drop(&mut self) {
        crypto::wipe(&mut self.key);
    }
}

impl Installation {
    pub fn cache(&self, limit: u64) -> Result<Local> {
        let root = self.dir.join("cache");
        for name in ["blocks", "pins", "pending"] {
            private(&root.join(name))?;
        }
        Ok(Local {
            root,
            key: self.key,
            limit,
        })
    }
}

impl Local {
    fn guard(&self) -> Result<File> {
        let lock = File::open(&self.root)?;
        lock.lock()?;
        Ok(lock)
    }
    fn block(&self, h: Address) -> PathBuf {
        self.root.join("blocks").join(h.to_string())
    }
    fn manifest(&self, path: &Path) -> Result<Manifest> {
        let manifest: Manifest =
            serde_json::from_slice(&aead::open(&self.key, b"pin", &fs::read(path)?)?)?;
        ensure!(
            path == self.path(manifest.owner, manifest.id),
            "misplaced pin"
        );
        Ok(manifest)
    }
    fn manifests(&self) -> Result<impl Iterator<Item = Result<Manifest>>> {
        Ok(fs::read_dir(self.root.join("pins"))?.map(|entry| self.manifest(&entry?.path())))
    }
    fn path(&self, owner: Address, id: Id) -> PathBuf {
        self.root
            .join("pins")
            .join(Address::of(&serde_json::to_vec(&(owner, id)).unwrap()).to_string())
    }
    fn get_locked(&self, hash: Address) -> Result<Option<Vec<u8>>> {
        let file = self.block(hash);
        if !file.try_exists()? {
            return Ok(None);
        }
        let raw = fs::read(&file)?;
        let Ok(bytes) = aead::open(&self.key, hash.as_bytes(), &raw) else {
            return Ok(None);
        };
        Ok((Address::of(&bytes) == hash).then_some(bytes))
    }
    fn reserve(&self, wanted: u64, keep: BTreeSet<Address>) -> Result<()> {
        let remaining = self
            .limit
            .checked_sub(wanted)
            .context("insufficient offline quota")?;
        self.trim(keep, Some(remaining))
    }
    /// Discard all unpinned blocks, including abandoned downloads. Blocks
    /// pinned by any scope survive even if the quota has since been reduced.
    pub fn evict_unpinned(&self) -> Result<()> {
        let _guard = self.guard()?;
        self.trim(BTreeSet::new(), None)
    }
    fn trim(&self, mut keep: BTreeSet<Address>, limit: Option<u64>) -> Result<()> {
        // No pending writer survives acquisition of the exclusive lock.
        // Its verified blocks are still useful for a retry.
        for p in fs::read_dir(self.root.join("pending"))? {
            fs::remove_file(p?.path())?;
        }
        for manifest in self.manifests()? {
            keep.extend(manifest?.chunks);
        }
        let mut used = 0u64;
        let mut evict = vec![];
        for b in fs::read_dir(self.root.join("blocks"))? {
            let entry = b?;
            let name = entry.file_name();
            if name.as_encoded_bytes().starts_with(b".") {
                fs::remove_file(entry.path())?;
                continue;
            }
            let hash = name
                .to_str()
                .context("invalid block name")?
                .parse::<Address>()?;
            let m = entry.metadata()?;
            used = used.checked_add(m.len()).context("cache size overflow")?;
            if !keep.contains(&hash) {
                evict.push((m.modified()?, entry.path(), m.len()));
            }
        }
        evict.sort();
        for (_, path, size) in evict {
            if limit.is_some_and(|n| used <= n) {
                break;
            }
            fs::remove_file(path)?;
            used -= size;
        }
        ensure!(
            limit.is_none_or(|n| used <= n),
            "insufficient offline quota"
        );
        Ok(())
    }
    fn install(&self, hash: Address, bytes: &[u8]) -> Result<()> {
        ensure!(Block::of(bytes)?.hash == hash, "wrong cache address");
        atomic(
            &self.block(hash),
            &aead::seal(&self.key, hash.as_bytes(), bytes)?,
            true,
        )
    }
    /// Store only a complete, verified service response. The encrypted local
    /// metadata is bound to a holder and cannot be copied into another app.
    pub fn pin<T: Serialize>(
        &self,
        space: &Space,
        id: Id,
        details: &Saved<T>,
        bytes: &[u8],
    ) -> Result<()> {
        ensure!(
            Payload::of(bytes) == details.payload,
            "incomplete offline save"
        );
        let _guard = self.guard()?;
        let chunks = bytes
            .chunks(BLOCK_LIMIT)
            .map(Address::of)
            .collect::<Vec<_>>();
        let mut missing = BTreeMap::new();
        for (&hash, part) in chunks.iter().zip(bytes.chunks(BLOCK_LIMIT)) {
            if self.get_locked(hash)?.is_none() {
                if self.block(hash).try_exists()? {
                    fs::remove_file(self.block(hash))?;
                }
                missing.insert(hash, part);
            }
        }
        self.reserve(
            missing.values().map(|b| b.len() as u64 + 40).sum(),
            chunks.iter().copied().collect(),
        )?;
        let protected = aead::seal(
            &space.key,
            id.to_string().as_bytes(),
            &serde_json::to_vec(details)?,
        )?;
        let manifest = Manifest {
            owner: space.scope,
            id,
            chunks,
            protected,
        };
        let pending = self.root.join("pending").join(id.to_string());
        atomic(
            &pending,
            &aead::seal(&self.key, b"pin", &serde_json::to_vec(&manifest)?)?,
            false,
        )?;
        for (hash, part) in missing {
            self.install(hash, part)?;
        }
        fs::rename(&pending, self.path(space.scope, id))?;
        File::open(self.root.join("pins"))?.sync_all()?;
        Ok(())
    }
    pub fn list<T: DeserializeOwned>(&self, space: &Space) -> Result<Vec<(Id, Saved<T>)>> {
        let _guard = self.guard()?;
        let mut result = vec![];
        for entry in self.manifests()? {
            let manifest = entry?;
            if manifest.owner == space.scope {
                result.push((manifest.id, self.details(space, &manifest)?));
            }
        }
        Ok(result)
    }
    fn details<T: DeserializeOwned>(&self, space: &Space, m: &Manifest) -> Result<Saved<T>> {
        Ok(serde_json::from_slice(&aead::open(
            &space.key,
            m.id.to_string().as_bytes(),
            &m.protected,
        )?)?)
    }
    pub fn open<T: DeserializeOwned>(&self, space: &Space, id: Id) -> Result<(Saved<T>, Vec<u8>)> {
        let _guard = self.guard()?;
        let m = self.manifest(&self.path(space.scope, id))?;
        ensure!(m.owner == space.scope && m.id == id, "invalid offline pin");
        let details = self.details(space, &m)?;
        let mut bytes = vec![];
        for hash in m.chunks {
            bytes.extend(
                self.get_locked(hash)?
                    .with_context(|| format!("offline block missing or corrupt {hash}"))?,
            );
        }
        ensure!(
            Payload::of(&bytes) == details.payload,
            "invalid offline data"
        );
        Ok((details, bytes))
    }
    pub fn release(&self, space: &Space, id: Id) -> Result<()> {
        let _guard = self.guard()?;
        fs::remove_file(self.path(space.scope, id))?;
        File::open(self.root.join("pins"))?.sync_all()?;
        Ok(())
    }
    /// Reconcile one owner's pins with its committed selections. Hold the
    /// space lock from reading the selections through this call. Give each
    /// staged installation a fresh ID. A crash before the selection changes
    /// then leaves only an extra pin, removable on the next pass.
    pub fn retain_pins(&self, space: &Space, keep: &BTreeSet<Id>) -> Result<()> {
        let _guard = self.guard()?;
        let mut stale = Vec::new();
        for entry in self.manifests()? {
            let manifest = entry?;
            if manifest.owner == space.scope && !keep.contains(&manifest.id) {
                stale.push(self.path(space.scope, manifest.id));
            }
        }
        for path in stale {
            fs::remove_file(path)?;
        }
        File::open(self.root.join("pins"))?.sync_all()?;
        Ok(())
    }
}
impl Cache for Local {
    fn get(&self, hash: Address) -> Result<Option<Vec<u8>>> {
        let _guard = self.guard()?;
        self.get_locked(hash)
    }
    fn put(&self, hash: Address, bytes: &[u8]) -> Result<()> {
        ensure!(Block::of(bytes)?.hash == hash, "wrong cache address");
        let _guard = self.guard()?;
        if self.get_locked(hash)?.is_some() {
            return Ok(());
        }
        if self.block(hash).try_exists()? {
            fs::remove_file(self.block(hash))?;
        }
        self.reserve(bytes.len() as u64 + 40, BTreeSet::new())?;
        self.install(hash, bytes)
    }
}

/// Physical bytes in selected manifests and their blocks.
#[derive(Default)]
pub struct Pins {
    pub exclusive: Vec<(allocation::Scope, Id, u64)>,
    pub shared: u64,
}

impl allocation::Meter {
    /// Measure pins visible to the caller, including their manifest files.
    /// Read the cache's ownership metadata under its lock. Protected details
    /// and content blocks remain sealed. Count each block once, separating
    /// those referenced by other pins, including pins outside this scope.
    pub fn pins(
        &mut self,
        dir: &Path,
        mut include: impl FnMut(allocation::Scope, Id) -> bool,
    ) -> Result<Pins> {
        let root = dir.join("cache");
        if !root.try_exists()? {
            return Ok(Pins::default());
        }
        for path in [dir, &root, &root.join("pins"), &root.join("blocks")] {
            check_private(path)?;
        }
        let host = Installation::load(dir, false)?;
        let guard = File::open(&root)?;
        guard.try_lock_shared()?;
        let cache = Local {
            root,
            key: host.key,
            limit: 0,
        };
        let mut sizes = Vec::new();
        let mut refs = BTreeMap::new();
        for (index, entry) in fs::read_dir(cache.root.join("pins"))?.enumerate() {
            ensure!(index < 4096, "too many pins to measure");
            let entry = entry?;
            let info = entry.metadata()?;
            ensure!(
                info.is_file() && info.len() <= 16 << 20,
                "invalid pin metadata"
            );
            let m = cache.manifest(&entry.path())?;
            let owner = allocation::Scope(m.owner);
            let slot = if include(owner, m.id) {
                sizes.push((owner, m.id, self.file(&entry.path())?));
                Some(sizes.len() - 1)
            } else {
                None
            };
            for hash in m.chunks.into_iter().collect::<BTreeSet<_>>() {
                let (first, shared) = refs.entry(hash).or_insert((slot, false));
                if *first != slot {
                    *shared = true;
                    *first = first.or(slot);
                }
                ensure!(refs.len() <= 65536, "too many blocks to measure");
            }
        }
        let mut shared_total = 0u64;
        for (hash, (slot, shared)) in refs {
            let Some(index) = slot else { continue };
            let bytes = self.file(&cache.block(hash))?;
            let bucket = if shared {
                &mut shared_total
            } else {
                &mut sizes[index].2
            };
            *bucket = bucket.checked_add(bytes).context("allocation overflow")?;
        }
        Ok(Pins {
            exclusive: sizes,
            shared: shared_total,
        })
    }
}
