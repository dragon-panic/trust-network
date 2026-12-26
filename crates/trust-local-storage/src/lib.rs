//! The guest receives opaque, short-lived references. All durable state belongs
//! to the trusted host, including the mapping from pins to physical blocks.
pub mod allocation;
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
        self.open_space(Self::local_id(app)?, true)
    }
    fn local_id(app: &str) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(&("tn/local-only/1", app))?))
    }
    /// Local identifier of a profile's work store. Moving the store preserves
    /// this identifier. Recreating it in a reused directory does not.
    pub fn profile_id(&self) -> Address {
        let mut input = [b"tn/profile/1".as_slice(), self.key.as_slice()].concat();
        let id = Address::of(&input);
        crypto::wipe(&mut input);
        id
    }
    /// Host-owned installation choices and offline pins for a stable local
    /// profile. Independent of the active persona and of all guest spaces,
    /// including a local application named after the profile.
    pub fn release_scope(&self, profile: Address) -> Result<Space> {
        self.open_space(Self::release_id(profile)?, true)
    }
    fn release_id(profile: Address) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(&(
            "tn/installed-releases/1",
            profile,
        ))?))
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
    pub fn shared_lock(&self) -> Result<File> {
        let file = File::open(&self.dir)?;
        file.try_lock_shared().context("application is changing")?;
        Ok(file)
    }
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
    fn allocation_counts_hard_links_once_and_only_measures_the_chosen_scope() -> Result<()> {
        use allocation::{Meter, Scope};
        let root = Temp::new()?;
        let host = Installation::open(&root.0)?;
        let network = Wallet::new()?.credential();
        let owner = Id::new()?;
        let a = host.scope(network, owner, "app")?;
        let scope = Scope::private(network, owner, "app");
        let other = Scope::private(network, Id::new()?, "app");
        let mut meter = Meter::default();
        assert_eq!(host.measure(&mut meter, other, &[])?, (0, 0));
        assert_eq!(fs::read_dir(root.0.join("private"))?.count(), 1);
        a.save("titles", &"hint")?;
        a.save("new", &vec![42; 4096])?;
        let draft = a.file("new").metadata()?.blocks() * 512;
        let titles = a.file("titles").metadata()?.blocks() * 512;
        let measure = |meter: &mut Meter| host.measure(meter, scope, &["titles"]);
        assert_eq!(measure(&mut meter)?, (titles, draft));
        fs::hard_link(a.file("new"), a.file("old"))?;
        assert_eq!(measure(&mut meter)?, (titles, 0));
        assert_eq!(meter.shared(), draft);
        symlink(a.file("titles"), a.file("other"))?;
        assert!(measure(&mut meter).is_err());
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
        let pinned = || allocation::Meter::default().pins(&dir.0, |scope, _| scope.0 == b.scope);
        let measured = pinned()?;
        let block = dir.0.join("cache/blocks").join(hash.to_string());
        assert_eq!(measured.shared, block.metadata()?.blocks() * 512);
        assert_eq!(measured.exclusive.len(), 1);
        cache.release(&a, id)?;
        let after = pinned()?;
        assert_eq!(after.shared, 0);
        assert_eq!(
            after.exclusive[0].2,
            measured.exclusive[0].2 + measured.shared
        );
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

    #[test]
    fn release_selection_survives_failed_and_interrupted_staging() -> Result<()> {
        let dir = Temp::new()?;
        let work = dir.0.join("work");
        let jo = Installation::open(&work)?.profile_id();
        let first = Id::new()?;
        let staged = Id::new()?;
        let app = Id::new()?;
        let bundle = b"installed";
        let update = b"successor";
        let saved = |bytes: &[u8], revision| Saved {
            revision: Exact {
                item: Collection::named(app, "releases").item(Address::of(b"notes")),
                schema: "test/release".into(),
                revision,
                digest: Address::of(bytes),
            },
            payload: Payload::of(bytes),
            details: "reader and acceptance evidence".to_owned(),
        };
        let selection = "active";
        {
            let host = Installation::open(&dir.0)?;
            let releases = host.release_scope(jo)?;
            let _lock = releases.lock()?;
            let cache = host.cache(64)?;
            cache.pin(&releases, first, &saved(bundle, 1), bundle)?;
            releases.save(selection, &first)?;

            let error = cache
                .pin(&releases, staged, &saved(update, 2), update)
                .unwrap_err();
            assert!(error.to_string().contains("insufficient offline quota"));
            assert_eq!(cache.open::<String>(&releases, first)?.1, bundle);
            assert!(cache.open::<String>(&releases, staged).is_err());
            host.cache(128)?
                .pin(&releases, staged, &saved(update, 2), update)?;
            // Interrupt after staging and before committing the new selection.
        }
        let host = Installation::open(&dir.0)?;
        let reopened = Installation::open(&work)?.profile_id();
        assert_eq!(reopened, jo);
        let releases = host.release_scope(reopened)?;
        let _lock = releases.lock()?;
        let cache = host.cache(0)?;
        let active = releases.load::<Id>(selection)?.unwrap();
        assert_eq!(active, first);
        cache.retain_pins(&releases, &BTreeSet::from([active]))?;
        cache.evict_unpinned()?;
        assert!(cache.get(Address::of(update))?.is_none());
        let (proof, bytes) = cache.open::<String>(&releases, active)?;
        assert_eq!(proof.revision, saved(bundle, 1).revision);
        assert_eq!(proof.details, saved(bundle, 1).details);
        assert_eq!(bytes, bundle);
        Ok(())
    }

    #[test]
    #[ignore = "tests/sandbox/retention-full.sh creates a private 256 KiB tmpfs"]
    fn release_switch_on_full_filesystem() -> Result<()> {
        use std::io::ErrorKind;

        assert_eq!(std::env::temp_dir(), Path::new("/small"));
        let root = Temp::new()?;
        let profile = Address::of(b"Jo");
        let first = Id::new()?;
        let second = Id::new()?;
        let item = Collection::named(Id::new()?, "releases").item(Address::of(b"editor"));
        let pin = |cache: &cache::Local, space: &Space, id, revision, bytes: &[u8]| {
            cache.pin(
                space,
                id,
                &Saved {
                    revision: Exact {
                        item,
                        schema: "tn/application-release/1".into(),
                        revision,
                        digest: Address::of(bytes),
                    },
                    payload: Payload::of(bytes),
                    details: "reader material",
                },
                bytes,
            )
        };
        let fill = || -> Result<File> {
            let mut pressure = File::create(root.0.join("pressure"))?;
            let err = pressure.write_all(&vec![0; 256 * 1024]).unwrap_err();
            assert_eq!(err.kind(), ErrorKind::StorageFull);
            Ok(pressure)
        };
        let full = |error: anyhow::Error| {
            assert_eq!(
                error.downcast_ref::<std::io::Error>().unwrap().kind(),
                ErrorKind::StorageFull
            );
        };
        {
            let host = Installation::open(&root.0)?;
            let space = host.release_scope(profile)?;
            let cache = host.cache(1 << 20)?;
            pin(&cache, &space, first, 1, b"working")?;
            space.save("selection", &first)?;
            let pressure = fill()?;
            full(pin(&cache, &space, second, 2, b"update").unwrap_err());
            assert_eq!(cache.open::<String>(&space, first)?.1, b"working");
            pressure.set_len(0)?;
            pin(&cache, &space, second, 2, b"update")?;
            let _pressure = fill()?;
            full(space.save("selection", &second).unwrap_err());
        }
        // Restart with the volume still full, before any repair or retry.
        let host = Installation::open(&root.0)?;
        let space = host.release_scope(profile)?;
        let selected = space.load::<Id>("selection")?.unwrap();
        assert_eq!(selected, first);
        let cache = host.cache(1 << 20)?;
        cache.retain_pins(&space, &BTreeSet::from([selected]))?;
        cache.evict_unpinned()?;
        assert_eq!(cache.open::<String>(&space, selected)?.1, b"working");
        assert!(cache.open::<String>(&space, second).is_err());
        Ok(())
    }

    #[test]
    fn offload_only_releases_one_profiles_share_of_the_blocks() -> Result<()> {
        let dir = Temp::new()?;
        let host = Installation::open(&dir.0)?;
        let profile = Installation::open(&dir.0.join("Jo"))?.profile_id();
        let jo = host.release_scope(profile)?;
        let lee = host.release_scope(Installation::open(&dir.0.join("Lee"))?.profile_id())?;
        let _jo_lock = jo.lock()?;
        let _lee_lock = lee.lock()?;
        let id = Id::new()?;
        let bytes = b"signed package";
        let hash = Address::of(bytes);
        let saved = Saved {
            revision: Exact {
                item: Collection::named(Id::new()?, "releases").item(hash),
                schema: "test/release".into(),
                revision: 1,
                digest: Address::of(b"signed record"),
            },
            payload: Payload::of(bytes),
            details: (),
        };
        let cache = host.cache(64)?;
        cache.pin(&jo, id, &saved, bytes)?;
        jo.save("selection", &hash)?;
        let persona = Id::new()?;
        for guest in [
            host.local_scope(&profile.to_string())?,
            host.scope(Wallet::new()?.credential(), persona, &profile.to_string())?,
        ] {
            assert!(guest.load::<Address>("selection")?.is_none());
            assert!(cache.open::<()>(&guest, id).is_err());
            assert!(cache.list::<()>(&guest)?.is_empty());
        }
        assert!(cache.open::<()>(&lee, id).is_err());
        cache.pin(&lee, id, &saved, bytes)?;
        assert_eq!(fs::read_dir(dir.0.join("cache/blocks"))?.count(), 1);
        cache.retain_pins(&jo, &BTreeSet::new())?;
        cache.evict_unpinned()?;
        assert_eq!(jo.load::<Address>("selection")?, Some(hash));
        assert!(cache.open::<()>(&jo, id).is_err());
        assert_eq!(cache.open::<()>(&lee, id)?.1, bytes);
        cache.release(&lee, id)?;
        cache.evict_unpinned()?;
        assert!(cache.get(hash)?.is_none());
        Ok(())
    }
}
