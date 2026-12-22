//! Read a bounded regular file without following its final symlink.
use rustix::fs::{Mode, OFlags, open};
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

const MAX_FILE: usize = app_runtime::admission::MAX_PACKAGE;

pub(crate) fn read(path: &Path) -> io::Result<Vec<u8>> {
    read_limit(path, MAX_FILE)
}

pub(crate) fn read_limit(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let flags =
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY;
    let file = File::from(open(path, flags, Mode::empty())?);
    let info = file.metadata()?;
    if !info.is_file() || info.len() > limit as u64 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}
