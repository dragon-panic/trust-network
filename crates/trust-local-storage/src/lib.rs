//! The guest receives opaque, short-lived references. All durable state belongs
//! to the trusted host, including the mapping from pins to physical blocks.
pub mod cache;
pub mod picker;
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, aead};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

fn private(path: &Path) -> Result<()> {
    if !path.try_exists()? {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)?;
    }
    check_private(path)
}
fn check_private(path: &Path) -> Result<()> {
    let m = fs::symlink_metadata(path)?;
    ensure!(
        m.is_dir() && m.mode() & 0o077 == 0,
        "expected private host directory"
    );
    Ok(())
}
pub fn atomic(path: &Path, data: &[u8], replace: bool) -> Result<()> {
    let parent = path.parent().context("missing destination")?;
    let tmp = parent.join(format!(".{}", Id::new()?));
    let mut file = OpenOptions::new()
        .create_new(true)
        .mode(0o600)
        .write(true)
        .open(&tmp)?;
    let result = (|| -> Result<()> {
        file.write_all(data)?;
        file.sync_all()?;
        if replace {
            fs::rename(&tmp, path)?;
        } else {
            fs::hard_link(&tmp, path)?;
            fs::remove_file(&tmp)?;
        }
        File::open(parent)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}
pub struct Installation {
    dir: PathBuf,
    key: [u8; 32],
}
impl Drop for Installation {
    fn drop(&mut self) {
        crypto::wipe(&mut self.key);
    }
}
impl Installation {
    pub fn open(dir: &Path) -> Result<Self> {
        private(dir)?;
        Self::load(dir, true)
    }
    fn load(dir: &Path, create: bool) -> Result<Self> {
        let lock = File::open(dir)?;
        lock.lock()?;
        let marker = dir.join(".tn-private");
        let key = dir.join("installation");
        if create && !key.try_exists()? {
            ensure!(!marker.try_exists()?, "missing installation key");
            atomic(&key, &crypto::random::<32>()?, false)?;
        }
        if create && !marker.try_exists()? {
            atomic(&marker, b"tn-host/1", false)?;
        }
        let m = fs::symlink_metadata(&key)?;
        ensure!(
            m.is_file() && m.nlink() == 1 && m.mode() & 0o077 == 0,
            "invalid host key"
        );
        Ok(Self {
            dir: dir.to_owned(),
            key: fs::read(key)?
                .try_into()
                .ok()
                .context("invalid installation key")?,
        })
    }
    pub fn scope(&self, network: Credential, persona: Id, app: &str) -> Result<Space> {
        self.open_space(Self::scope_id(network, persona, app)?, true)
    }
    /// Inspect an installed application without provisioning a missing key,
    /// installation or scope on a lookup miss.
    pub fn existing_scope(
        dir: &Path,
        network: Credential,
        persona: Id,
        app: &str,
    ) -> Result<Space> {
        check_private(dir)?;
        ensure!(
            dir.join(".tn-private").is_file(),
            "missing installation marker"
        );
        check_private(&dir.join("private"))?;
        Self::load(dir, false)?.open_space(Self::scope_id(network, persona, app)?, false)
    }
    fn scope_id(network: Credential, persona: Id, app: &str) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(&(
            "tn/sandbox/1",
            network,
            persona,
            app,
        ))?))
    }
    /// Local-only work has neither a signing identity nor a network. It
    /// cannot join a network scope by choosing a matching application name.
    pub fn local_scope(&self, app: &str) -> Result<Space> {
        self.open_space(
            Address::of(&serde_json::to_vec(&("tn/local-only/1", app))?),
            true,
        )
    }
    fn open_space(&self, scope: Address, create: bool) -> Result<Space> {
        let dir = self.dir.join("private").join(scope.to_string());
        if create {
            private(&dir)?;
        } else {
            check_private(&dir)?;
        }
        let mut input = [self.key.as_slice(), scope.as_bytes()].concat();
        let key = *Address::of(&input).as_bytes();
        crypto::wipe(&mut input);
        Ok(Space {
            dir,
            key,
            scope,
            handles: BTreeMap::new(),
        })
    }
}
pub struct Space {
    dir: PathBuf,
    key: [u8; 32],
    scope: Address,
    handles: BTreeMap<Id, Id>,
}
impl Drop for Space {
    fn drop(&mut self) {
        crypto::wipe(&mut self.key);
    }
}
impl Space {
    pub fn lock(&self) -> Result<File> {
        let f = File::open(&self.dir)?;
        f.try_lock()
            .context("another operation for this application is still active")?;
        Ok(f)
    }
    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(Address::of(name.as_bytes()).to_string())
    }
    pub fn load<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>> {
        Ok(self.read_sealed(name)?.map(|(value, _)| value))
    }
    /// Compare this ciphertext digest again under the scope lock before
    /// acting on an earlier preview. Each save uses a fresh nonce.
    pub fn load_versioned<T: DeserializeOwned>(&self, name: &str) -> Result<Option<(T, Address)>> {
        Ok(self
            .read_sealed(name)?
            .map(|(value, sealed)| (value, Address::of(&sealed))))
    }
    fn read_sealed<T: DeserializeOwned>(&self, name: &str) -> Result<Option<(T, Vec<u8>)>> {
        let file = self.file(name);
        if !file.try_exists()? {
            return Ok(None);
        }
        let sealed = fs::read(file)?;
        let mut raw = aead::open(&self.key, name.as_bytes(), &sealed)?;
        let value = serde_json::from_slice(&raw);
        crypto::wipe(&mut raw);
        Ok(Some((value?, sealed)))
    }
    pub fn save<T: Serialize>(&self, name: &str, value: &T) -> Result<()> {
        let mut raw = serde_json::to_vec(value)?;
        let sealed = aead::seal(&self.key, name.as_bytes(), &raw);
        crypto::wipe(&mut raw);
        atomic(&self.file(name), &sealed?, true)
    }
    pub fn remove(&self, name: &str) -> Result<()> {
        let path = self.file(name);
        if path.try_exists()? {
            fs::remove_file(path)?;
            File::open(&self.dir)?.sync_all()?;
        }
        Ok(())
    }
    pub fn draft(&self, data: &[u8]) -> Result<Id> {
        let id = Id::new()?;
        atomic(
            &self.file(&id.to_string()),
            &aead::seal(&self.key, id.to_string().as_bytes(), data)?,
            false,
        )?;
        Ok(id)
    }
    pub fn bind(&mut self, id: Id) -> Result<Id> {
        ensure!(self.file(&id.to_string()).is_file(), "unknown private file");
        let handle = Id::new()?;
        self.handles.insert(handle, id);
        Ok(handle)
    }
    pub fn read(&self, handle: Id) -> Result<Vec<u8>> {
        let name = self
            .handles
            .get(&handle)
            .context("stale private handle")?
            .to_string();
        aead::open(&self.key, name.as_bytes(), &fs::read(self.file(&name))?)
    }
    pub fn invalidate(&mut self) {
        self.handles.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cache::Saved;
    use crypto::Wallet;
    use market::Cache;
    use picker::Review;
    use protocol::resources::{Collection, Exact, Payload};
    use std::{collections::BTreeSet, os::unix::fs::symlink};
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Result<Self> {
            let p = std::env::temp_dir().join(format!("tn-workspace-{}", Id::new()?));
            private(&p)?;
            Ok(Self(p))
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn review_uses_only_existing_scopes_and_distinguishes_rewrites() -> Result<()> {
        let dir = Temp::new()?;
        let net = Wallet::new()?.credential();
        let owner = Id::new()?;
        let existing = |id| Installation::existing_scope(&dir.0, net, id, "activity");
        assert!(existing(owner).is_err());
        assert_eq!(fs::read_dir(&dir.0)?.count(), 0);
        let space = Installation::open(&dir.0)?.scope(net, owner, "activity")?;
        assert!(existing(Id::new()?).is_err());
        assert_eq!(fs::read_dir(dir.0.join("private"))?.count(), 1);
        space.save("copy", &42)?;
        let read = || -> Result<_> { Ok(existing(owner)?.load_versioned::<u32>("copy")?.unwrap()) };
        let (first, token) = read()?;
        assert_eq!(read()?, (first, token));
        space.save("copy", &first)?;
        assert_ne!(read()?.1, token);
        fs::write(space.file("copy"), b"unauthenticated")?;
        assert!(read().is_err());
        Ok(())
    }

    #[test]
    fn review_confines_the_source_and_snapshots_only_approved_files() -> Result<()> {
        let dir = Temp::new()?;
        let tree = dir.0.join("garden");
        let protected = tree.join("host");
        Installation::open(&protected)?;
        fs::create_dir(tree.join("citrus"))?;
        fs::write(tree.join("lemon"), b"lemon")?;
        fs::write(tree.join("citrus/lemon"), b"yellow")?;
        fs::write(tree.join("orange"), b"orange")?;
        fs::write(dir.0.join("outside"), b"secret")?;
        symlink(dir.0.join("outside"), tree.join("escape"))?;
        fs::hard_link(dir.0.join("outside"), tree.join("hard"))?;
        let choose = || {
            Review::choose(
                std::slice::from_ref(&tree),
                true,
                std::slice::from_ref(&protected),
            )
        };
        let review = choose()?;
        assert_eq!(review.files.len(), 3);
        assert_eq!(review.skipped.len(), 3);
        assert_eq!(review.total, 17);
        fs::write(tree.join("late"), b"late")?;
        let mut snapshots = review.capture(&BTreeSet::from([2]))?;
        assert_eq!(snapshots.len(), 2);
        assert_ne!(snapshots[0].name, snapshots[1].name);
        assert_eq!(snapshots[0].name, "citrus/lemon");
        assert_eq!(snapshots[1].bytes, b"lemon");
        let changed = choose()?;
        fs::rename(tree.join("lemon"), tree.join("old"))?;
        fs::write(tree.join("lemon"), b"other")?;
        assert!(changed.capture(&BTreeSet::new()).is_err());
        assert_eq!(snapshots.pop().unwrap().bytes, b"lemon");
        assert!(Review::choose(&[protected.join("installation")], false, &[]).is_err());
        Ok(())
    }

    #[test]
    fn private_handles_cannot_cross_contexts_and_drafts_never_enter_cache() -> Result<()> {
        let dir = Temp::new()?;
        let host = Installation::open(&dir.0.join("first"))?;
        let other = Installation::open(&dir.0.join("second"))?;
        let net = Wallet::new()?.credential();
        let owner = Id::new()?;
        let mut a = host.scope(net, owner, "Files")?;
        let file = a.draft(b"unpublished draft")?;
        let handle = a.bind(file)?;
        a.save("title", &"unpublished draft")?;
        assert_eq!(a.read(handle)?, b"unpublished draft");
        assert!(
            host.cache(1000)?
                .get(Address::of(b"unpublished draft"))?
                .is_none()
        );
        for mut b in [
            host.local_scope("Files")?,
            host.scope(net, owner, "Player")?,
            host.scope(net, Id::new()?, "Files")?,
            host.scope(Wallet::new()?.credential(), owner, "Files")?,
            other.scope(net, owner, "Files")?,
        ] {
            assert!(b.read(handle).is_err() && b.bind(file).is_err());
            assert!(b.load::<String>("title")?.is_none());
        }
        a.invalidate();
        assert!(a.read(handle).is_err());
        let mut b = host.scope(net, owner, "Files")?;
        assert!(b.read(handle).is_err());
        let next = b.bind(file)?;
        assert_eq!(b.read(next)?, b"unpublished draft");
        assert!(!String::from_utf8_lossy(&fs::read(a.file("title"))?).contains("draft"));
        Ok(())
    }

    #[test]
    fn pending_and_torn_blocks_are_never_saved_revisions() -> Result<()> {
        let dir = Temp::new()?;
        let host = Installation::open(&dir.0)?;
        let net = Wallet::new()?.credential();
        let owner = Id::new()?;
        let a = host.scope(net, owner, "Files")?;
        let b = host.scope(net, owner, "Player")?;
        let bytes = vec![82; 4096];
        let hash = Address::of(&bytes);
        let saved = Saved {
            revision: Exact {
                item: Collection::named(owner, "library").item(hash),
                schema: "video/webm/1".into(),
                revision: 1,
                digest: Address::of(b"accepted"),
            },
            payload: Payload::of(&bytes),
            details: "one".to_owned(),
        };
        let cache = host.cache(4136)?;
        let id = Id::new()?;
        assert!(cache.pin(&a, id, &saved, &bytes[..4000]).is_err());
        fs::write(dir.0.join("cache/pending/abandoned"), b"interrupt")?;
        assert!(cache.list::<String>(&a)?.is_empty());
        cache.pin(&a, id, &saved, &bytes)?;
        let cache = host.cache(4136)?;
        assert!(cache.open::<String>(&b, id).is_err());
        cache.pin(&b, id, &saved, &bytes)?;
        assert_eq!(fs::read_dir(dir.0.join("cache/blocks"))?.count(), 1);
        let playing = cache.open::<String>(&b, id)?.1;
        cache.release(&a, id)?;
        assert!(cache.put(Address::of(b"x"), b"x").is_err());
        assert_eq!(playing, bytes);
        fs::write(
            dir.0.join("cache/blocks").join(hash.to_string()),
            b"changed",
        )?;
        assert!(cache.open::<String>(&b, id).is_err());
        assert!(cache.get(hash)?.is_none());
        cache.put(hash, &bytes)?;
        assert_eq!(cache.open::<String>(&b, id)?.1, bytes);
        cache.release(&b, id)?;
        cache.put(Address::of(b"x"), b"x")?;
        assert!(cache.get(hash)?.is_none());
        Ok(())
    }
}
