//! Local, read-only allocation counters for trusted hosts. Skip directory
//! overhead and temporary files. Never open a private slot to measure it.
use super::{Address, Credential, Id, Installation, Space, check_private};
use anyhow::{Context, Result, ensure};
use std::{collections::HashSet, fs, io::ErrorKind, os::unix::fs::MetadataExt, path::Path};

/// An opaque scope selector. Measuring a missing scope never creates it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Scope(pub(crate) Address);

impl Scope {
    pub fn private(network: Credential, persona: Id, domain: &str) -> Self {
        Self(Installation::scope_id(network, persona, domain).unwrap())
    }

    pub fn local(domain: &str) -> Self {
        Self(Installation::local_id(domain).unwrap())
    }

    pub fn releases(profile: Address) -> Self {
        Self(Installation::release_id(profile).unwrap())
    }
}

/// Use a single meter per pass across directories. Files with additional
/// hard links never count toward an individual application's disk usage.
#[derive(Default)]
pub struct Meter {
    hard_links: HashSet<(u64, u64)>,
    shared: u64,
}

impl Meter {
    pub fn file(&mut self, path: &Path) -> Result<u64> {
        let info = path.symlink_metadata()?;
        ensure!(info.is_file(), "allocation unavailable");
        let size = allocated(&info)?;
        if info.nlink() > 1 {
            if self.hard_links.insert((info.dev(), info.ino())) {
                self.shared = self
                    .shared
                    .checked_add(size)
                    .context("allocation overflow")?;
            }
            Ok(0)
        } else {
            Ok(size)
        }
    }

    pub fn shared(&self) -> u64 {
        self.shared
    }

    /// Return the allocation of a scope, splitting known metadata slots
    /// (e.g. title hints) from its other files (e.g. private drafts).
    pub fn scope(&mut self, root: &Path, scope: Scope, names: &[&str]) -> Result<(u64, u64)> {
        let private = root.join("private");
        let dir = private.join(scope.0.to_string());
        for part in [root, &private, &dir] {
            match part.symlink_metadata() {
                Err(e) if e.kind() == ErrorKind::NotFound => return Ok((0, 0)),
                _ => check_private(part)?,
            }
        }
        let known: HashSet<_> = names.iter().map(|n| Address::of(n.as_bytes())).collect();
        let mut named = 0u64;
        let mut other = 0u64;
        for (index, entry) in fs::read_dir(dir)?.enumerate() {
            ensure!(index < 4096, "too many files to measure");
            let entry = entry?;
            let name = entry.file_name();
            if name.as_encoded_bytes().starts_with(b".") {
                continue;
            }
            let key: Address = name.to_str().context("invalid slot")?.parse()?;
            let bucket = if known.contains(&key) {
                &mut named
            } else {
                &mut other
            };
            *bucket = bucket
                .checked_add(self.file(&entry.path())?)
                .context("allocation overflow")?;
        }
        Ok((named, other))
    }
}

fn allocated(info: &fs::Metadata) -> Result<u64> {
    info.blocks()
        .checked_mul(512)
        .context("allocation overflow")
}

impl Installation {
    pub fn measure(&self, meter: &mut Meter, scope: Scope, names: &[&str]) -> Result<(u64, u64)> {
        meter.scope(&self.dir, scope, names)
    }
}

impl Space {
    /// The cost of one committed slot. A missing slot occupies no blocks.
    pub fn allocated(&self, name: &str) -> Result<u64> {
        match self.file(name).symlink_metadata() {
            Ok(info) => {
                ensure!(
                    info.is_file() && info.nlink() == 1,
                    "allocation unavailable"
                );
                allocated(&info)
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(0),
            Err(e) => Err(e.into()),
        }
    }
}
