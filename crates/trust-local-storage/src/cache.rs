//! Physical blocks are addressed by verified ciphertext hash. A pin file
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
        Ok(serde_json::from_slice(&aead::open(
            &self.key,
            b"pin",
            &fs::read(path)?,
        )?)?)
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
    fn reserve(&self, wanted: u64, mut keep: BTreeSet<Address>) -> Result<()> {
        ensure!(wanted <= self.limit, "insufficient offline quota");
        // No pending writer survives acquisition of the exclusive lock.
        // Its verified blocks are still useful for a retry.
        for p in fs::read_dir(self.root.join("pending"))? {
            fs::remove_file(p?.path())?;
        }
        for p in fs::read_dir(self.root.join("pins"))? {
            let path = p?.path();
            if path
                .file_name()
                .unwrap()
                .as_encoded_bytes()
                .starts_with(b".")
            {
                continue;
            }
            keep.extend(self.manifest(&path)?.chunks);
        }
        let mut used = wanted;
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
            if used <= self.limit {
                break;
            }
            fs::remove_file(path)?;
            used -= size;
        }
        ensure!(used <= self.limit, "insufficient offline quota");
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
        for p in fs::read_dir(self.root.join("pins"))? {
            let path = p?.path();
            let manifest = self.manifest(&path)?;
            if manifest.owner == space.scope {
                ensure!(path == self.path(space.scope, manifest.id), "misplaced pin");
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
