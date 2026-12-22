//! An installation binds each helper's role and protocol to one built image.
//! Keep the checked file open across spawn so a renamed sibling cannot run.
use rustix::fs::{Mode, OFlags, open};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, ErrorKind},
    os::fd::AsRawFd,
    path::Path,
    process::{Child, Command},
};

#[derive(Clone, Copy)]
pub enum Helper {
    Worker,
    Presenter,
    Decoder,
    Source,
    Screening,
}

impl Helper {
    fn installed(self) -> io::Result<(Command, Option<File>)> {
        let (name, digest) = match self {
            Self::Worker => ("tn-worker", option_env!("TN_WORKER_SHA256")),
            Self::Presenter => ("tn-present", option_env!("TN_PRESENTER_SHA256")),
            Self::Decoder => ("tn-decode", option_env!("TN_DECODER_SHA256")),
            Self::Screening => ("tn-screen", option_env!("TN_SCREEN_SHA256")),
            Self::Source => ("tn-source", option_env!("TN_SOURCE_SHA256")),
        };
        let path = std::env::current_exe()?.with_file_name(name);
        // Only explicit fault-injection builds can run a mock sibling.
        #[cfg(feature = "test-helpers")]
        if digest.is_none() {
            return Ok((Command::new(path), None));
        }
        let image = verify(&path, digest.ok_or(ErrorKind::Unsupported)?)?;
        let command = Command::new(format!("/proc/self/fd/{}", image.as_raw_fd()));
        Ok((command, Some(image)))
    }

    pub fn check(self) -> io::Result<()> {
        self.installed().map(drop)
    }

    pub fn spawn(self, configure: impl FnOnce(&mut Command)) -> io::Result<Child> {
        let (mut command, _image) = self.installed()?;
        configure(&mut command);
        command.spawn()
    }
}

fn verify(path: &Path, digest: &str) -> io::Result<File> {
    let mut file = File::from(open(
        path,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY,
        Mode::empty(),
    )?);
    let info = file.metadata()?;
    if !info.is_file() || info.len() > 128 << 20 {
        return Err(ErrorKind::InvalidData.into());
    }
    let mut hash = Sha256::new();
    if io::copy(&mut file, &mut hash)? != info.len() || format!("{:x}", hash.finalize()) != digest {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};

    #[test]
    fn a_changed_path_cannot_redirect_a_verified_descriptor() -> io::Result<()> {
        let dir = std::env::temp_dir().join(format!("tn-helper-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let path = dir.join("worker");
        fs::write(&path, b"reviewed")?;
        let hash = format!("{:x}", Sha256::digest(b"reviewed"));
        let checked = verify(&path, &hash)?;
        fs::rename(&path, dir.join("old"))?;
        fs::write(&path, b"replaced")?;
        assert_eq!(
            verify(&path, &hash).unwrap_err().kind(),
            ErrorKind::PermissionDenied
        );
        assert_eq!(
            fs::read(format!("/proc/self/fd/{}", checked.as_raw_fd()))?,
            b"reviewed"
        );
        symlink("old", dir.join("alias"))?;
        assert!(verify(&dir.join("alias"), &hash).is_err());
        fs::remove_dir_all(dir)
    }
}
