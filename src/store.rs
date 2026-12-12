//! Provider-local streams. A command decides under the stream lock. A query folds
//! committed events into its own read model and never calls a command handler.
use anyhow::{Context, Result, ensure};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File, OpenOptions},
    io::{BufReader, Write},
    marker::PhantomData,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

mod projection;

/// JSON map keys can only be strings. Encode typed keys as sorted pairs.
pub(crate) mod pairs {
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
    fn encode(&self) -> Result<Vec<u8>> {
        anyhow::bail!("projection disabled")
    }
    fn restore(_bytes: &[u8]) -> Result<Self> {
        anyhow::bail!("projection disabled")
    }
    type Event: Serialize + DeserializeOwned;
    fn apply(&mut self, event: &Self::Event);
}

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
        let start = crate::cost::clock();
        if write {
            lock.lock()?;
        } else {
            lock.lock_shared()?;
        }
        if let Some(start) = start {
            crate::cost::count(
                "wait_ns",
                std::any::type_name::<A>(),
                start.elapsed().as_nanos() as u64,
            );
        }
        Ok(lock)
    }

    fn fold<T>(
        &self,
        mut view: T,
        mut apply: impl FnMut(&mut T, &A::Event),
        restore: Option<impl FnOnce(u64) -> Result<(u64, T)>>,
    ) -> Result<(u64, T)> {
        let mut paths = Vec::new();
        for entry in self.directory.read_dir()? {
            let path = entry?.path();
            if path.extension().is_some_and(|ext| ext == "json") {
                paths.push(path);
            }
        }
        paths.sort();
        let mut start = 0;
        if let Some(restore) = restore
            && let Ok((n, state)) = restore(paths.len() as u64)
        {
            start = n;
            view = state;
        }
        for (index, path) in paths.iter().enumerate() {
            let expected = self.event_path(index as u64 + 1);
            ensure!(*path == expected, "gap in stream before {}", path.display());
            if index < start as usize {
                continue;
            }
            let event = serde_json::from_reader(BufReader::new(File::open(path)?))
                .with_context(|| format!("invalid event in {}", path.display()))?;
            apply(&mut view, &event);
        }
        crate::cost::count(
            "events",
            std::any::type_name::<A>(),
            paths.len() as u64 - start,
        );
        Ok((paths.len() as u64, view))
    }

    fn event_path(&self, revision: u64) -> PathBuf {
        self.directory.join(format!("{revision:020}.json"))
    }

    pub fn project<T>(&self, empty: T, apply: impl FnMut(&mut T, &A::Event)) -> Result<T> {
        let _lock = self.lock(false)?;
        Ok(self
            .fold(empty, apply, None::<fn(u64) -> Result<(u64, T)>>)?
            .1)
    }

    pub fn state(&self) -> Result<A> {
        let _lock = self.lock(false)?;
        Ok(self.current()?.1)
    }

    fn current(&self) -> Result<(u64, A)> {
        self.fold(
            A::default(),
            A::apply,
            projection::enabled::<A>().then_some(|count| self.restore(count)),
        )
    }

    /// An idempotent retry may return a previous receipt with no new event.
    pub fn decide<R>(
        &self,
        command: impl FnOnce(&A, u64) -> Result<(Option<A::Event>, R)>,
    ) -> Result<R> {
        let _lock = self.lock(true)?;
        let (revision, mut state) = self.current()?;
        let (event, reply) = command(&state, revision)?;
        if let Some(event) = event {
            let bytes = serde_json::to_vec(&event)?;
            atomic_write(&self.event_path(revision + 1), &bytes)?;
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
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let temporary = parent.join(format!(".{}.pending", crate::crypto::Id::new()?));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&temporary)?;
    let outcome = (|| -> Result<()> {
        file.write_all(bytes)?;
        crate::cost::count("write", "atomic", bytes.len() as u64);
        file.sync_all()?;
        fs::hard_link(&temporary, path).with_context(|| format!("creating {}", path.display()))?;
        File::open(parent)?.sync_all()?;
        Ok(())
    })();
    let _ = fs::remove_file(&temporary);
    outcome
}
