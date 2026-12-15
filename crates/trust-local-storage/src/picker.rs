//! Linux import. Resolve every name relative to a pinned directory twice.
//! A review has no network rights and can be consumed only once.
use anyhow::{Context, Result, ensure};
use rustix::fs::{CWD, Dir, Mode, OFlags, ResolveFlags, openat2};
use std::{
    collections::BTreeSet,
    fs::{self, File, Metadata},
    io::Read,
    os::unix::fs::MetadataExt,
    path::{Component, Path, PathBuf},
};

const MAX_ENTRIES: usize = 2048;
const MAX_FILES: usize = 256;
const MAX_BYTES: u64 = 128 * 1024 * 1024;
const MAX_DEPTH: usize = 24;

#[derive(PartialEq, Eq, Clone, Copy)]
struct Stamp {
    device: u64,
    inode: u64,
    len: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}
impl Stamp {
    fn of(m: &Metadata) -> Self {
        Self {
            device: m.dev(),
            inode: m.ino(),
            len: m.len(),
            modified: (m.mtime(), m.mtime_nsec()),
            changed: (m.ctime(), m.ctime_nsec()),
        }
    }
}

struct Root {
    base: PathBuf,
    dir: File,
}
pub struct Candidate {
    root: usize,
    relative: PathBuf,
    stamp: Stamp,
    pub label: String,
}
impl Candidate {
    pub fn size(&self) -> u64 {
        self.stamp.len
    }
}
pub struct Review {
    roots: Vec<Root>,
    pub files: Vec<Candidate>,
    pub skipped: Vec<String>,
    pub total: u64,
    visited: usize,
    protected: Vec<PathBuf>,
}
pub struct Snapshot {
    pub name: String,
    pub bytes: Vec<u8>,
}
impl Drop for Snapshot {
    fn drop(&mut self) {
        crypto::wipe(&mut self.bytes);
    }
}

fn inspect(dir: &File, path: &Path, flags: OFlags) -> Result<File> {
    let resolve = ResolveFlags::BENEATH
        | ResolveFlags::NO_XDEV
        | ResolveFlags::NO_SYMLINKS
        | ResolveFlags::NO_MAGICLINKS;
    Ok(File::from(openat2(
        dir,
        path,
        flags
            | OFlags::CLOEXEC
            | if flags.contains(OFlags::PATH) {
                OFlags::empty()
            } else {
                OFlags::NONBLOCK | OFlags::NOCTTY
            },
        Mode::empty(),
        resolve,
    )?))
}
fn valid(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 512
        && !value.chars().any(|c| {
            c.is_control()
                || ('\u{202a}'..='\u{202e}').contains(&c)
                || ('\u{2066}'..='\u{2069}').contains(&c)
        })
}
fn private_dir(path: &Path) -> bool {
    [
        ".tn-private",
        "vault.json",
        "pins",
        "wallet.json",
        "agent.sock",
    ]
    .iter()
    .any(|n| path.join(n).try_exists().unwrap_or(true))
}

impl Review {
    pub fn choose(paths: &[PathBuf], folder: bool, protected: &[PathBuf]) -> Result<Self> {
        ensure!(
            (1..=MAX_FILES).contains(&paths.len()) && (!folder || paths.len() == 1),
            "select files or one directory"
        );
        let mut review = Self {
            roots: vec![],
            files: vec![],
            skipped: vec![],
            total: 0,
            visited: 0,
            protected: protected
                .iter()
                .map(fs::canonicalize)
                .collect::<std::io::Result<_>>()?,
        };
        for path in paths {
            ensure!(
                !path.components().any(|c| c == Component::ParentDir),
                "choose a path without parent components"
            );
            let absolute = std::path::absolute(path)?;
            let base = if folder {
                &absolute
            } else {
                absolute.parent().context("missing directory")?
            };
            ensure!(
                !base.ancestors().any(private_dir)
                    && !review.protected.iter().any(|p| base.starts_with(p)),
                "protected host location"
            );
            let dir = File::from(openat2(
                CWD,
                base,
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
                Mode::empty(),
                ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS,
            )?);
            let root = review.roots.len();
            review.roots.push(Root {
                base: base.to_owned(),
                dir,
            });
            if folder {
                review.walk(root, Path::new("."), 0)?;
            } else {
                ensure!(
                    !fs::symlink_metadata(&absolute)?.is_dir(),
                    "select a directory with Choose folder"
                );
                review.walk(
                    root,
                    Path::new(absolute.file_name().context("missing file")?),
                    1,
                )?;
            }
        }
        Ok(review)
    }
    fn walk(&mut self, root: usize, path: &Path, depth: usize) -> Result<()> {
        self.visited += 1;
        ensure!(
            self.visited <= MAX_ENTRIES && depth <= MAX_DEPTH,
            "selection exceeds tree limit"
        );
        let label = path
            .strip_prefix(".")
            .unwrap_or(path)
            .to_string_lossy()
            .to_string();
        let parent = &self.roots[root];
        let full = parent.base.join(path);
        if depth > 0 && (!valid(&label) || self.protected.iter().any(|p| full.starts_with(p))) {
            self.skipped.push("protected or unsafe name".into());
            return Ok(());
        }
        let Ok(file) = inspect(&parent.dir, path, OFlags::PATH) else {
            self.skipped
                .push(format!("{label} (link, mount or inaccessible)"));
            return Ok(());
        };
        let m = file.metadata()?;
        if m.is_dir() {
            if private_dir(&full) {
                self.skipped.push(format!("{label} (protected)"));
                return Ok(());
            }
            let dir = inspect(&parent.dir, path, OFlags::RDONLY | OFlags::DIRECTORY)?;
            let mut names = vec![];
            for entry in Dir::read_from(&dir)? {
                let entry = entry?;
                let Ok(name) = entry.file_name().to_str() else {
                    self.skipped.push("invalid UTF-8".into());
                    continue;
                };
                if !matches!(name, "." | "..") {
                    ensure!(
                        names.len() + self.visited + self.skipped.len() < MAX_ENTRIES,
                        "selection exceeds tree limit"
                    );
                    names.push(name.to_string());
                }
            }
            names.sort();
            for name in names {
                self.walk(root, &path.join(name), depth + 1)?;
            }
        } else if m.is_file()
            && m.nlink() == 1
            && !self.protected.iter().any(|p| full.starts_with(p))
        {
            self.total = self
                .total
                .checked_add(m.len())
                .context("selection size overflow")?;
            ensure!(
                self.files.len() < MAX_FILES && self.total <= MAX_BYTES,
                "selection exceeds staging limit"
            );
            self.files.push(Candidate {
                root,
                relative: path.to_owned(),
                stamp: Stamp::of(&m),
                label,
            })
        } else {
            self.skipped
                .push(format!("{label} (special or hard-linked file)"));
        }
        Ok(())
    }
    pub fn capture(self, excluded: &BTreeSet<usize>) -> Result<Vec<Snapshot>> {
        let mut result = vec![];
        let mut names = BTreeSet::new();
        for (i, candidate) in self.files.into_iter().enumerate() {
            if excluded.contains(&i) {
                continue;
            }
            let root = &self.roots[candidate.root];
            let label = &candidate.label;
            ensure!(
                valid(label) && names.insert(label.clone()),
                "duplicate or unsafe display name"
            );
            let full = root.base.join(&candidate.relative);
            ensure!(
                !full.ancestors().skip(1).any(private_dir)
                    && !self.protected.iter().any(|p| full.starts_with(p)),
                "protected host location"
            );
            let read = || -> Result<Vec<u8>> {
                let current = fs::symlink_metadata(&root.base)?;
                let pinned = root.dir.metadata()?;
                ensure!(
                    current.is_dir()
                        && current.dev() == pinned.dev()
                        && current.ino() == pinned.ino(),
                    "directory replaced"
                );
                let file = inspect(&root.dir, &candidate.relative, OFlags::RDONLY)?;
                let check = |file: &File| -> Result<()> {
                    let m = file.metadata()?;
                    ensure!(
                        m.is_file() && m.nlink() == 1 && Stamp::of(&m) == candidate.stamp,
                        "file changed"
                    );
                    Ok(())
                };
                check(&file)?;
                let mut data = Vec::new();
                (&file).take(candidate.size() + 1).read_to_end(&mut data)?;
                ensure!(data.len() as u64 == candidate.size(), "length changed");
                check(&file)?;
                check(&inspect(&root.dir, &candidate.relative, OFlags::PATH)?)?;
                Ok(data)
            };
            let bytes = read().with_context(|| format!("reselect {label}"))?;
            result.push(Snapshot {
                name: candidate.label,
                bytes,
            });
        }
        Ok(result)
    }
}
