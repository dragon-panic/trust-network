//! Ordinary streams commit by installing the next numbered file. Once a
//! stream can discard a prefix, only the durable interval in .journal
//! determines which files to replay. Keep stream.lock in place throughout.
use super::*;

const HEAD: &str = ".journal";
const PENDING: &str = ".journal.pending";

#[derive(Clone, Copy)]
struct Head {
    first: u64,
    last: u64,
}

impl Head {
    fn load(path: &Path) -> Result<Self> {
        let bytes = read_limited(path, 48)?;
        ensure!(
            bytes.len() == 48 && types::Address::of(&bytes[..16]).as_bytes() == &bytes[16..],
            "damaged journal bounds"
        );
        let first = u64::from_be_bytes(bytes[..8].try_into()?);
        let last = u64::from_be_bytes(bytes[8..16].try_into()?);
        ensure!(
            first > 0 && (first == 1 || first <= last),
            "invalid journal bounds"
        );
        Ok(Self { first, last })
    }

    fn bytes(self) -> Vec<u8> {
        let mut bytes = self.first.to_be_bytes().to_vec();
        bytes.extend_from_slice(&self.last.to_be_bytes());
        bytes.extend_from_slice(types::Address::of(&bytes).as_bytes());
        bytes
    }

    fn publish(self, directory: &Path) -> Result<()> {
        write_new(&directory.join(PENDING), &self.bytes())?;
        Self::install(directory)
    }

    fn install(directory: &Path) -> Result<()> {
        fs::rename(directory.join(PENDING), directory.join(HEAD))?;
        File::open(directory)?.sync_all()?;
        Ok(())
    }
}

// Reserve on the inode that will be installed. A sparse extension or a
// free-space check would let another writer consume the same blocks.
pub(super) fn reserve(file: &File, len: usize) -> Result<()> {
    use rustix::fs::{FallocateFlags, fallocate};
    if len != 0 {
        rustix::io::retry_on_intr(|| fallocate(file, FallocateFlags::empty(), 0, len as u64))
            .map_err(std::io::Error::from)?;
    }
    Ok(())
}

fn stage_new(path: &Path, prepare: impl FnOnce(File) -> Result<()>) -> Result<()> {
    let file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(path)?;
    // Give back reserved blocks immediately. A later writer can retry a
    // failed unlink under the lock, just as after an interrupted write.
    if let Err(error) = prepare(file) {
        let _ = fs::remove_file(path);
        return Err(error);
    }
    Ok(())
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    stage_new(path, |file| write_synced(file, bytes))
}

fn write_synced(mut file: File, bytes: &[u8]) -> Result<()> {
    file.write_all(bytes)?;
    cost::count("write", "atomic", bytes.len() as u64);
    file.sync_all()?;
    Ok(())
}

#[derive(Default)]
pub(super) struct Journal {
    pub(super) paths: Vec<PathBuf>,
    pub(super) obsolete: Vec<PathBuf>,
    head: Option<Head>,
}

impl Journal {
    pub(super) fn first(&self) -> u64 {
        self.head.map_or(1, |head| head.first)
    }
}

impl<A: Aggregate> Stream<A> {
    pub(super) fn journal(&self) -> Result<Journal> {
        let mut journal = Journal::default();
        for entry in self.directory.read_dir()? {
            let path = entry?.path();
            if path.extension().is_some_and(|ext| ext == "json") {
                journal.paths.push(path);
            } else if path.file_name().is_some_and(|name| name == HEAD) {
                ensure!(!A::PROJECT, "projected stream cannot be compacted");
                journal.head = Some(Head::load(&path)?);
            } else if path.file_name().is_some_and(|name| name == PENDING) {
                journal.obsolete.push(path);
            }
        }
        journal.paths.sort();
        if let Some(head) = journal.head {
            for path in std::mem::take(&mut journal.paths) {
                let n = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .context("invalid event name")?
                    .parse::<u64>()?;
                ensure!(n > 0 && path == self.event_path(n), "invalid event name");
                ensure!(n <= head.last.saturating_add(2), "unexpected journal file");
                if (head.first..=head.last).contains(&n) {
                    journal.paths.push(path);
                } else {
                    journal.obsolete.push(path);
                }
            }
            ensure!(
                journal.paths.len() as u64 == head.last - (head.first - 1),
                "gap in stream"
            );
            return Ok(journal);
        }
        for (index, path) in journal.paths.iter().enumerate() {
            ensure!(
                *path == self.event_path(index as u64 + 1),
                "gap in stream before {}",
                path.display()
            );
        }
        Ok(journal)
    }

    pub(super) fn cleanup(&self, obsolete: &[PathBuf]) -> Result<()> {
        if !obsolete.is_empty() {
            // The last writer may have exited between rename and directory sync.
            let dir = File::open(&self.directory)?;
            dir.sync_all()?;
            for path in obsolete {
                fs::remove_file(path)?;
            }
            dir.sync_all()?;
        }
        Ok(())
    }

    fn publish_event(&self, head: Head, bytes: &[u8]) -> Result<()> {
        // A partial or uncommitted file is outside the published interval.
        write_new(&self.event_path(head.last), bytes)?;
        File::open(&self.directory)?.sync_all()?;
        head.publish(&self.directory)
    }

    pub(super) fn append(&self, journal: &Journal, bytes: &[u8]) -> Result<()> {
        if let Some(mut head) = journal.head {
            head.last = head.last.checked_add(1).context("journal exhausted")?;
            self.publish_event(head, bytes)
        } else {
            atomic_write(&self.event_path(journal.paths.len() as u64 + 1), bytes)
        }
    }

    /// Replace the entire history with one authoritative event under the
    /// decision lock. The caller must preserve the domain's logical position
    /// and evidence. The next decision sees a physical revision of one.
    ///
    /// Requires a non-PROJECT aggregate and filesystem preallocation support.
    /// Both new files are reserved before writing the replacement. A late
    /// I/O error can follow publication.
    /// Re-read state before retrying. A later writer resumes interrupted cleanup.
    pub fn compact(&self, replacement: impl FnOnce(&A) -> Result<A::Event>) -> Result<()> {
        self.compact_with(replacement, reserve)
    }

    fn compact_with(
        &self,
        replacement: impl FnOnce(&A) -> Result<A::Event>,
        mut allocate: impl FnMut(&File, usize) -> Result<()>,
    ) -> Result<()> {
        ensure!(!A::PROJECT, "projected stream cannot be compacted");
        let _lock = self.lock(true)?;
        let (journal, state) = self.current()?;
        self.cleanup(&journal.obsolete)?;
        let event = replacement(&state)?;
        let bytes = serde_json::to_vec(&event)?;
        A::default().apply_checked(&serde_json::from_slice(&bytes)?)?;
        let head = match journal.head {
            Some(head) => head,
            None => {
                // Pin the original files before staging the first replacement.
                let head = Head {
                    first: 1,
                    last: journal.paths.len() as u64,
                };
                head.publish(&self.directory)?;
                head
            }
        };
        // Leave a hole so losing .journal can never turn the replacement
        // into a continuation of an old, still uncollected prefix.
        let next = head.last.checked_add(2).context("journal exhausted")?;
        let bounds = Head {
            first: next,
            last: next,
        }
        .bytes();
        stage_new(&self.event_path(next), |event| {
            stage_new(&self.directory.join(PENDING), |pending| {
                allocate(&event, bytes.len()).context("reserving journal checkpoint")?;
                allocate(&pending, bounds.len()).context("reserving journal bounds")?;
                write_synced(event, &bytes)?;
                write_synced(pending, &bounds)?;
                File::open(&self.directory)?.sync_all()?;
                Ok(())
            })
        })?;
        // Never roll back the event after attempting to publish its bounds.
        Head::install(&self.directory)?;
        self.cleanup(&journal.paths)
    }
}

#[cfg(test)]
mod tests;
