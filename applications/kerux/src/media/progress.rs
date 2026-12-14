//! Delivery acknowledgments prove receipt. This cursor records complete output segments.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
use {
    crypto::{Address, Id},
    store::atomic_write,
    store::load,
};

#[derive(Serialize, Deserialize)]
pub struct Checkpoint {
    pub edition: Address,
    pub first_segment: usize,
    pub next_segment: usize,
    pub output_bytes: u64,
    pub writing_segment: bool,
    file: Option<(u64, u64)>,
    prefix: Address,
    initialization: Option<Address>,
}

fn folder(dir: &Path, member: Id, root: Address) -> PathBuf {
    dir.join("progress")
        .join(member.to_string())
        .join(root.to_string())
}

pub(super) fn checkpoints(dir: &Path, member: Id, root: Address) -> Result<Vec<Checkpoint>> {
    let folder = folder(dir, member, root);
    let mut result = vec![];
    if folder.try_exists()? {
        for entry in fs::read_dir(folder)? {
            let path = entry?.path();
            if path.extension().is_some_and(|e| e == "cursor") {
                result.push(load(&path)?);
            }
        }
    }
    Ok(result)
}

pub(super) struct Output<W> {
    _lock: File,
    path: PathBuf,
    pipe: W,
    file: Option<File>,
    digest: Sha256,
    cursor: Checkpoint,
    pub end: usize,
}

pub(super) struct Destination<'a> {
    pub receipts: &'a Path,
    pub member: Id,
    pub root: Address,
    pub edition: Address,
    pub output: Option<&'a Path>,
    pub segments: usize,
    pub count: Option<usize>,
}

impl<W: Write> Output<W> {
    pub fn open(dest: Destination<'_>, pipe: W, start: usize, resume: bool) -> Result<Self> {
        let folder = folder(dest.receipts, dest.member, dest.root);
        fs::create_dir_all(&folder)?;
        let name = match dest.output {
            None => "pipe".to_owned(),
            Some(p) => {
                let parent = p
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(Path::new("."));
                let absolute = parent
                    .canonicalize()?
                    .join(p.file_name().context("output filename required")?);
                Address::of(absolute.as_os_str().as_encoded_bytes()).to_string()
            }
        };
        let path = folder.join(format!("{name}.cursor"));
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .open(folder.join(format!("{name}.lock")))?;
        lock.try_lock().context("another player owns this output")?;
        let mut digest = Sha256::new();
        let mut cursor = if resume {
            ensure!(start == 0, "cannot combine a start segment with resume");
            let old: Checkpoint = load(&path).context("no usable output checkpoint")?;
            ensure!(
                old.edition == dest.edition && old.first_segment <= old.next_segment,
                "checkpoint belongs to another edition or is invalid"
            );
            old
        } else {
            Checkpoint {
                edition: dest.edition,
                first_segment: start,
                next_segment: start,
                output_bytes: 0,
                writing_segment: false,
                file: None,
                prefix: Address::of(&[]),
                initialization: None,
            }
        };
        let end = match dest.count {
            None => dest.segments,
            Some(n) => cursor
                .next_segment
                .checked_add(n)
                .context("segment range overflow")?,
        };
        ensure!(
            cursor.next_segment < end && end <= dest.segments,
            "invalid playback range"
        );
        let file = if let Some(p) = dest.output {
            let mut f = File::options()
                .create_new(!resume)
                .mode(0o600)
                .read(true)
                .write(true)
                .open(p)
                .with_context(|| format!("opening playback output {}", p.display()))?;
            let meta = f.metadata()?;
            ensure!(meta.is_file(), "output must be a regular file");
            let id = (meta.dev(), meta.ino());
            if resume {
                ensure!(
                    cursor.file == Some(id) && meta.len() >= cursor.output_bytes,
                    "changed or truncated playback output"
                );
                std::io::copy(&mut (&mut f).take(cursor.output_bytes), &mut digest)?;
                ensure!(
                    Address::from_bytes(digest.clone().finalize().into()) == cursor.prefix,
                    "output prefix differs from checkpoint"
                );
                ensure!(
                    cursor.writing_segment || meta.len() == cursor.output_bytes,
                    "unexpected data after completed output"
                );
                f.set_len(cursor.output_bytes)?;
                f.sync_data()?;
            }
            cursor.file = Some(id);
            Some(f)
        } else {
            ensure!(cursor.file.is_none(), "checkpoint requires file output");
            if resume && cursor.writing_segment {
                eprintln!(
                    "Output stopped during segment {}. Resuming may repeat that segment.",
                    cursor.next_segment
                );
            }
            None
        };
        let result = Self {
            end,
            _lock: lock,
            path,
            pipe,
            file,
            digest,
            cursor,
        };
        if !resume {
            result.persist()?;
        }
        Ok(result)
    }

    pub fn next(&self) -> usize {
        self.cursor.next_segment
    }

    fn persist(&self) -> Result<()> {
        let tmp = self.path.with_extension(format!("{}.tmp", Id::new()?));
        atomic_write(&tmp, &serde_json::to_vec(&self.cursor)?)?;
        fs::rename(tmp, &self.path)?;
        File::open(self.path.parent().context("missing progress directory")?)?.sync_all()?;
        Ok(())
    }

    fn write_pending(&mut self, bytes: &[u8]) -> Result<()> {
        // A crash after flush and before the next durable cursor may repeat this segment.
        self.cursor.writing_segment = true;
        self.persist()?;
        if let Some(file) = &mut self.file {
            file.write_all(bytes)?;
            file.flush()?;
            file.sync_data()?;
            self.digest.update(bytes);
            self.cursor.prefix = Address::from_bytes(self.digest.clone().finalize().into());
        } else {
            self.pipe.write_all(bytes)?;
            self.pipe.flush()?;
        }
        Ok(())
    }

    /// A fresh seek needs the full header. Continuing a file or pipe needs only clusters.
    pub fn webm(&mut self, cut: &[u8]) -> Result<u64> {
        let init = super::webm::init(cut)?;
        let digest = Address::of(init);
        let bytes = if self.cursor.next_segment == self.cursor.first_segment {
            self.cursor.initialization = Some(digest);
            cut
        } else {
            ensure!(
                self.cursor.initialization == Some(digest),
                "WebM initialization changed"
            );
            &cut[init.len()..]
        };
        self.segment(bytes)?;
        Ok(bytes.len() as u64)
    }

    fn segment(&mut self, bytes: &[u8]) -> Result<()> {
        ensure!(
            self.cursor.next_segment < self.end,
            "output past selected range"
        );
        self.write_pending(bytes)?;
        self.cursor.writing_segment = false;
        self.cursor.next_segment += 1;
        self.cursor.output_bytes += bytes.len() as u64;
        self.persist()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn repair_after_flush_before_cursor() -> Result<()> {
        // A child exercises the actual output writer. Terminate it with the second
        // write on disk and no chance to flush a new cursor on normal shutdown.
        const CHILD: &str = "KERUX_TEST_INTERRUPTED_FILE";
        let child = std::env::var_os(CHILD);
        let dir = child
            .clone()
            .map(PathBuf::from)
            .unwrap_or(std::env::temp_dir().join(format!("kerux-file-{}", Id::new()?)));
        let target = dir.join("out.webm");
        let id_path = dir.join("member");
        if child.is_none() {
            fs::create_dir(&dir)?;
            atomic_write(&id_path, &serde_json::to_vec(&Id::new()?)?)?;
        }
        let open = |resume| {
            Output::open(
                Destination {
                    receipts: &dir,
                    member: load(&id_path)?,
                    root: Address::of(b"root"),
                    edition: Address::of(b"edition"),
                    output: Some(&target),
                    segments: 3,
                    count: None,
                },
                std::io::sink(),
                0,
                resume,
            )
        };
        if child.is_some() {
            let mut output = open(false)?;
            output.segment(b"first")?;
            output.write_pending(b"second")?;
            std::io::stdout().write_all(b"ready\n")?;
            std::io::stdout().flush()?;
            let _ = std::io::stdin().read(&mut [0; 1])?;
            return Ok(());
        }
        let mut proc = Command::new(std::env::current_exe()?)
            .args(["repair_after_flush_before_cursor", "--nocapture"])
            .env(CHILD, &dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        use std::io::BufRead;
        let mut lines = std::io::BufReader::new(proc.stdout.take().unwrap()).lines();
        ensure!(
            lines.any(|line| line.is_ok_and(|s| s.ends_with("ready"))),
            "child stopped early"
        );
        proc.kill()?;
        proc.wait()?;
        assert_eq!(fs::read(&target)?, b"firstsecond");
        let mut resumed = open(true)?;
        assert_eq!(resumed.next(), 1);
        assert_eq!(fs::read(&target)?, b"first");
        resumed.segment(b"second")?;
        drop(resumed);
        assert_eq!(fs::read(&target)?, b"firstsecond");
        fs::write(&target, b"othersecond")?;
        assert!(open(true).is_err());
        assert_eq!(fs::read(&target)?, b"othersecond");
        fs::remove_dir_all(dir)?;
        Ok(())
    }
}
