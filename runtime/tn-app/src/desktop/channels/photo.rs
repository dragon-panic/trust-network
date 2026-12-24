//! The host owns the selected original. A guest receives only an action
//! reference, and cannot supply a path or change the reviewed bytes.
use anyhow::{Result, ensure};
use rustix::fs::{Mode, OFlags, open};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
use trust_network::{channel::MAX_ATTACHMENT, resources::Payload};

// The channel's encrypted payload includes a 24-byte nonce and a 16-byte tag.
const MAX_PHOTO: u64 = MAX_ATTACHMENT - 40;

pub(in crate::desktop) struct Photo {
    path: PathBuf,
    payload: Payload,
}

fn original(path: &Path) -> Result<Vec<u8>> {
    let file = File::from(open(
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
        Mode::empty(),
    )?);
    let meta = file.metadata()?;
    ensure!(
        meta.is_file() && meta.len() <= MAX_PHOTO,
        "select a regular photo file below the encrypted attachment limit"
    );
    let mut bytes = Vec::new();
    file.take(MAX_PHOTO + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 == meta.len()
            && (bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(b"\xff\xd8\xff")),
        "expected a JPEG or PNG original"
    );
    Ok(bytes)
}

impl Photo {
    pub(in crate::desktop) fn select(path: PathBuf) -> Result<Self> {
        let payload = Payload::of(&original(&path)?);
        Ok(Self { path, payload })
    }

    pub(super) fn describe(&self, rows: &mut Vec<String>) {
        rows.push(format!(
            "Original file {:?} ({} bytes)",
            self.path, self.payload.length
        ));
        rows.push(format!("SHA-256 {}", self.payload.sha256));
        rows.push("Shares the entire file, including any location or camera metadata. The local path stays here.".into());
    }

    pub(super) fn approved_bytes(self) -> Result<Vec<u8>> {
        let bytes = original(&self.path)?;
        ensure!(
            Payload::of(&bytes) == self.payload,
            "selected photo changed"
        );
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};

    #[test]
    fn changed_photo_or_link_cannot_reuse_approval() -> Result<()> {
        let path = std::env::temp_dir().join(format!("tn-photo-{}", trust_network::Id::new()?));
        fs::create_dir(&path)?;
        let file = path.join("original.jpg");
        let link = path.join("link.jpg");
        fs::write(&file, b"ordinary text")?;
        assert!(Photo::select(file.clone()).is_err());
        fs::write(&file, b"\xff\xd8\xffone")?;
        let first = Photo::select(file.clone())?;
        fs::write(&file, b"\xff\xd8\xfftwo")?;
        assert!(first.approved_bytes().is_err());
        let second = Photo::select(file.clone())?;
        assert_eq!(second.approved_bytes()?, b"\xff\xd8\xfftwo");
        symlink(&file, &link)?;
        assert!(Photo::select(link).is_err());
        fs::remove_dir_all(path)?;
        Ok(())
    }
}
