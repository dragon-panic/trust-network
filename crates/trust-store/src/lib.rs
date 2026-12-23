//! Provider-local streams. A command decides under the stream lock. A query folds
//! committed events into its own read model and never calls a command handler.
use anyhow::{Context, Result, ensure};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File, OpenOptions},
    io::{BufReader, ErrorKind, Write},
    marker::PhantomData,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

mod journal;
mod projection;
use journal::Journal;

/// JSON map keys can only be strings. Encode typed keys as sorted pairs.
pub mod pairs {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;
    pub fn serialize<S: Serializer, K: Serialize, V: Serialize>(
        map: &BTreeMap<K, V>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(map)
    }
    pub fn deserialize<
        'de,
        D: Deserializer<'de>,
        K: Deserialize<'de> + Ord,
        V: Deserialize<'de>,
    >(
        d: D,
    ) -> Result<BTreeMap<K, V>, D::Error> {
        Ok(Vec::<(K, V)>::deserialize(d)?.into_iter().collect())
    }
}

pub trait Aggregate: Default {
    const PROJECT: bool = false;
    /// The projection name participates in the prefix digest. Keep it stable across builds.
    fn projection_name() -> &'static str {
        std::any::type_name::<Self>()
    }

    fn encode(&self) -> Result<Vec<u8>> {
        anyhow::bail!("projection disabled")
    }
    fn restore(_bytes: &[u8]) -> Result<Self> {
        anyhow::bail!("projection disabled")
    }
    type Event: Serialize + DeserializeOwned;
    /// Check invariants both before a durable append and before folding a
    /// committed event. A failed check must not leave a partial read model.
    fn validate_event(&self, _event: &Self::Event) -> Result<()> {
        Ok(())
    }
    fn apply_checked(&mut self, event: &Self::Event) -> Result<()> {
        self.validate_event(event)?;
        self.apply(event);
        Ok(())
    }
    fn apply(&mut self, event: &Self::Event);
}

/// Disposable, process-local projection for repeated access to one stream.
/// Recheck every event's file identity under the stream lock before reuse.
#[derive(Default)]
pub struct Snapshot<A>(Mutex<Option<(types::Address, Arc<A>)>>);

pub struct Stream<A> {
    directory: PathBuf,
    model: PhantomData<A>,
}

impl<A> Clone for Stream<A> {
    fn clone(&self) -> Self {
        Self {
            directory: self.directory.clone(),
            model: PhantomData,
        }
    }
}

impl<A: Aggregate> Stream<A> {
    pub fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            model: PhantomData,
        }
    }

    fn lock(&self, write: bool) -> Result<File> {
        fs::create_dir_all(&self.directory)?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .open(self.directory.join("stream.lock"))?;
        let start = cost::clock();
        if write {
            lock.lock()?;
        } else {
            lock.lock_shared()?;
        }
        if let Some(start) = start {
            cost::count(
                "wait_ns",
                A::projection_name(),
                start.elapsed().as_nanos() as u64,
            );
        }
        Ok(lock)
    }

    fn fold<T>(
        &self,
        mut view: T,
        mut apply: impl FnMut(&mut T, &A::Event) -> Result<()>,
        restore: Option<impl FnOnce(u64) -> Result<(u64, T)>>,
    ) -> Result<(Journal, T)> {
        let journal = self.journal()?;
        let paths = &journal.paths;
        let mut start = 0;
        if let Some(restore) = restore
            && let Ok((n, state)) = restore(paths.len() as u64)
        {
            start = n;
            view = state;
        }
        for (index, path) in paths.iter().enumerate() {
            if index < start as usize {
                continue;
            }
            let event = serde_json::from_reader(BufReader::new(File::open(path)?))
                .with_context(|| format!("invalid event in {}", path.display()))?;
            apply(&mut view, &event)?;
        }
        cost::count("events", A::projection_name(), paths.len() as u64 - start);
        Ok((journal, view))
    }

    fn event_path(&self, revision: u64) -> PathBuf {
        self.directory.join(format!("{revision:020}.json"))
    }

    pub fn project<T>(&self, empty: T, mut apply: impl FnMut(&mut T, &A::Event)) -> Result<T> {
        let _lock = self.lock(false)?;
        Ok(self
            .fold(
                empty,
                |v, e| {
                    apply(v, e);
                    Ok(())
                },
                None::<fn(u64) -> Result<(u64, T)>>,
            )?
            .1)
    }

    pub fn state(&self) -> Result<A> {
        let _lock = self.lock(false)?;
        Ok(self.current()?.1)
    }

    fn snapshot_locked(&self, cache: &Snapshot<A>) -> Result<Arc<A>> {
        if std::env::var_os("TN_REPLAY").is_some_and(|v| v == "1") {
            return Ok(Arc::new(self.current()?.1));
        }
        let mut slot = cache.0.lock().unwrap();
        let journal = self.journal()?;
        let digest = self.prefix(journal.first(), journal.paths.len() as u64)?;
        if let Some((previous, state)) = &*slot
            && *previous == digest
        {
            return Ok(state.clone());
        }
        let state = Arc::new(self.current()?.1);
        *slot = Some((digest, state.clone()));
        Ok(state)
    }

    pub fn snapshot(&self, cache: &Snapshot<A>) -> Result<Arc<A>> {
        let _lock = self.lock(false)?;
        self.snapshot_locked(cache)
    }

    /// Serialize writes to staging files against commits. No event is appended.
    pub fn stage<R>(&self, cache: &Snapshot<A>, write: impl FnOnce(&A) -> Result<R>) -> Result<R> {
        let _lock = self.lock(true)?;
        let state = self.snapshot_locked(cache)?;
        write(&state)
    }

    fn current(&self) -> Result<(Journal, A)> {
        self.fold(
            A::default(),
            A::apply_checked,
            projection::enabled::<A>().then_some(|count| self.restore(count)),
        )
    }

    /// An idempotent retry may return a previous receipt with no new event.
    pub fn decide<R>(
        &self,
        command: impl FnOnce(&A, u64) -> Result<(Option<A::Event>, R)>,
    ) -> Result<R> {
        let _lock = self.lock(true)?;
        let (journal, mut state) = self.current()?;
        self.cleanup(&journal.obsolete)?;
        let revision = journal.paths.len() as u64;
        let (event, reply) = command(&state, revision)?;
        if let Some(event) = event {
            state.validate_event(&event)?;
            let bytes = serde_json::to_vec(&event)?;
            self.append(&journal, &bytes)?;
            if projection::enabled::<A>() && (revision + 1).is_multiple_of(projection::INTERVAL) {
                state.apply(&event);
                let _ = self.save_projection(revision + 1, &state);
            }
        }
        Ok(reply)
    }
}

/// Install only complete files. Hard linking gives create-new semantics even
/// if a second process prepares the same destination concurrently.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    write_staged(path, bytes, |_, _| Ok(()))
}

fn write_staged(
    path: &Path,
    bytes: &[u8],
    reserve: impl FnOnce(&File, usize) -> Result<()>,
) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let temporary = parent.join(format!(".{}.pending", types::Id::new()?));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&temporary)?;
    let outcome = (|| -> Result<()> {
        reserve(&file, bytes.len())?;
        file.write_all(bytes)?;
        cost::count("write", "atomic", bytes.len() as u64);
        file.sync_all()?;
        fs::hard_link(&temporary, path).with_context(|| format!("creating {}", path.display()))?;
        File::open(parent)?.sync_all()?;
        Ok(())
    })();
    let _ = fs::remove_file(&temporary);
    outcome
}
pub fn load<T: DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_reader(
        File::open(path).with_context(|| format!("opening {}", path.display()))?,
    )
    .with_context(|| format!("reading {}", path.display()))
}

/// Keep the first complete proposal across retries. Check that the returned
/// proposal matches the caller's inputs before using it.
pub fn prepared<T: Serialize + DeserializeOwned>(
    path: &Path,
    create: impl FnOnce() -> Result<T>,
) -> Result<T> {
    if !path.try_exists()? {
        let value = create()?;
        match atomic_write(path, &serde_json::to_vec(&value)?) {
            Ok(()) => return Ok(value),
            Err(e)
                if e.downcast_ref::<std::io::Error>()
                    .is_some_and(|io| io.kind() == std::io::ErrorKind::AlreadyExists) => {}
            Err(e) => return Err(e),
        }
    }
    load(path)
}

/// Under the decision lock, reserve the whole replacement before acceptance. A crash
/// after staging can leave a complete copy. Reuse it without needing room
/// for another one, and repeat the directory sync before committing.
pub fn stage_replacement(path: &Path, bytes: &[u8]) -> Result<()> {
    if path.try_exists()? {
        ensure!(
            read_limited(path, bytes.len())? == bytes,
            "staged replacement conflict"
        );
        File::open(path.parent().context("missing replacement directory")?)?.sync_all()?;
        return Ok(());
    }
    write_staged(path, bytes, journal::reserve)
}

/// Retry a completed local write without replacing somebody else's file.
pub fn install_or_compare(path: &Path, bytes: &[u8]) -> Result<()> {
    match atomic_write(path, bytes) {
        Ok(()) => Ok(()),
        Err(e)
            if e.downcast_ref::<std::io::Error>()
                .is_some_and(|e| e.kind() == ErrorKind::AlreadyExists) =>
        {
            ensure!(
                read_limited(path, bytes.len())? == bytes,
                "destination conflict at {}",
                path.display()
            );
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn read_limited(path: &Path, max: usize) -> Result<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    File::open(path)?
        .take(max as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}
pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    install_or_compare(path, &serde_json::to_vec(value)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_reservation_leaves_no_partial_summary() -> Result<()> {
        let dir = std::env::temp_dir().join(types::Id::new()?.to_string());
        fs::create_dir(&dir)?;
        let path = dir.join("replacement");
        let bytes = b"signed replacement";
        let err = write_staged(&path, bytes, |file, length| {
            assert_eq!(file.metadata()?.len(), 0);
            assert_eq!(length, bytes.len());
            Err(std::io::Error::from(ErrorKind::StorageFull).into())
        })
        .unwrap_err();
        assert_eq!(
            err.downcast::<std::io::Error>()?.kind(),
            ErrorKind::StorageFull
        );
        assert_eq!(dir.read_dir()?.count(), 0);
        stage_replacement(&path, bytes)?;
        stage_replacement(&path, bytes)?;
        assert!(stage_replacement(&path, b"changed").is_err());
        assert_eq!(fs::read(&path)?, bytes);
        fs::remove_dir_all(dir)?;
        Ok(())
    }

    #[derive(Default)]
    struct Sum(u64);
    impl Aggregate for Sum {
        type Event = u64;
        fn apply(&mut self, value: &u64) {
            self.0 += value;
        }
    }

    #[test]
    fn snapshot_tracks_replacement_append_and_gaps() -> Result<()> {
        let directory = std::env::temp_dir().join(format!("projection-{}", types::Id::new()?));
        let stream = Stream::<Sum>::new(directory.clone());
        let cache = Snapshot::default();
        stream.decide(|_, _| Ok((Some(2), ())))?;
        let first = stream.snapshot(&cache)?;
        assert_eq!(first.0, 2);
        stream.clone().decide(|_, _| Ok((Some(3), ())))?;
        assert_eq!(stream.stage(&cache, |s| Ok(s.0))?, 5);
        let replacement = directory.join("replacement");
        fs::write(&replacement, b"6")?;
        fs::rename(replacement, stream.event_path(1))?;
        assert_eq!(stream.snapshot(&cache)?.0, 9);
        assert_eq!(first.0, 2);
        fs::remove_file(stream.event_path(1))?;
        assert!(stream.snapshot(&cache).is_err());
        fs::remove_dir_all(directory)?;
        Ok(())
    }
}
