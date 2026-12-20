//! Duplex streams between independently launched processes on a local POSIX
//! host. Each client writes a fixed-size rendezvous ID to the endpoint FIFO.
//! Only the two temporary byte streams are shared. Unlink them once connected.
use super::endpoint::Stream;
use anyhow::{Context, Result, ensure};
use crypto::Id;
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::{CWD, Mode, OFlags, mkfifoat},
};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{FileTypeExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::Duration,
};

pub const METHOD: &str = "local-fifo/1";
pub fn validate(path: &Path) -> Result<()> {
    let text = path.to_str().context("expected UTF-8 endpoint")?;
    ensure!(
        path.is_absolute()
            && (2..=1024).contains(&text.len())
            && !text.chars().any(char::is_control)
            && !text[1..].split('/').any(|s| matches!(s, "" | "." | "..")),
        "disallowed local IPC path"
    );
    Ok(())
}

fn fifo(path: &Path) -> Result<()> {
    mkfifoat(CWD, path, Mode::RUSR | Mode::WUSR)?;
    Ok(())
}
fn open(path: &Path, read: bool) -> Result<File> {
    let f = OpenOptions::new()
        .read(read)
        .write(!read)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
        .open(path)?;
    ensure!(f.metadata()?.file_type().is_fifo(), "expected a named pipe");
    Ok(f)
}
fn ready(file: &File, flags: PollFlags) -> io::Result<()> {
    let wait = super::remaining(Duration::from_secs(90));
    let deadline = Timespec {
        tv_sec: wait.as_secs() as _,
        tv_nsec: wait.subsec_nanos() as _,
    };
    if wait.is_zero() || poll(&mut [PollFd::new(file, flags)], Some(&deadline))? == 0 {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "operator stream timeout",
        ));
    }
    Ok(())
}
struct Fifo(File);

impl Read for Fifo {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        ready(&self.0, PollFlags::IN)?;
        self.0.read(buf)
    }
}
impl Write for Fifo {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        ready(&self.0, PollFlags::OUT)?;
        self.0.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
struct Pair(PathBuf, PathBuf);
impl Drop for Pair {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        let _ = fs::remove_file(&self.1);
    }
}
pub fn connect(path: &Path) -> Result<Stream> {
    validate(path)?;
    let dir = fs::symlink_metadata(path)?;
    ensure!(dir.is_dir(), "expected a local IPC directory");
    let mut queue = open(&path.join("listen"), false).context("operator not listening")?;
    let id = Id::new()?.to_string();
    let pair = Pair(
        path.join(format!("{id}.in")),
        path.join(format!("{id}.out")),
    );
    fifo(&pair.0)?;
    fifo(&pair.1)?;
    let mut input = open(&pair.1, true)?;
    ready(&queue, PollFlags::OUT)?;
    // A single write smaller than PIPE_BUF cannot interleave with another request.
    ensure!(
        queue.write(id.as_bytes())? == 36,
        "incomplete connection request"
    );
    ready(&input, PollFlags::IN)?;
    let mut ack = [0; 1];
    input.read_exact(&mut ack)?;
    ensure!(ack == [1], "unexpected connection response");
    let output = open(&pair.0, false)?;
    Ok(Stream::new(Fifo(input), Fifo(output)))
}
pub struct Listener {
    path: PathBuf,
    queue: File,
}
impl Listener {
    pub fn bind(path: &Path) -> Result<Self> {
        fs::create_dir_all(path)?;
        let name = path.join("listen");
        if !name.try_exists()? {
            fifo(&name)?;
        }
        let queue = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(OFlags::NOFOLLOW.bits() as i32)
            .open(name)?;
        ensure!(
            queue.metadata()?.file_type().is_fifo(),
            "expected endpoint FIFO"
        );
        queue.try_lock()?;
        Ok(Self {
            path: path.to_owned(),
            queue,
        })
    }
    pub fn accept(&mut self) -> Result<Stream> {
        let mut id = [0; 36];
        self.queue.read_exact(&mut id)?;
        ensure!(
            id.iter().all(|b| b.is_ascii_hexdigit() || *b == b'-'),
            "invalid rendezvous"
        );
        let name = std::str::from_utf8(&id)?;
        let input = open(&self.path.join(format!("{name}.in")), true)?;
        let mut output = open(&self.path.join(format!("{name}.out")), false)?;
        output.write_all(&[1])?;
        Ok(Stream::new(Fifo(input), Fifo(output)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::with_timeout;
    use std::{io::ErrorKind, os::fd::OwnedFd};

    #[test]
    fn both_halves_keep_the_opening_deadline_after_a_thread_change() -> Result<()> {
        let (read, write) = io::pipe()?;
        let stream = Stream::new(
            Fifo(File::from(OwnedFd::from(read))),
            Fifo(File::from(OwnedFd::from(write))),
        )
        .until(Some(std::time::Instant::now()));
        let (mut input, mut output) = stream.split();
        std::thread::spawn(move || {
            assert_eq!(
                output.write_all(&[1]).unwrap_err().kind(),
                ErrorKind::TimedOut
            );
            assert_eq!(
                input.read(&mut [0]).unwrap_err().kind(),
                ErrorKind::TimedOut
            );
        })
        .join()
        .unwrap();
        Ok(())
    }

    #[test]
    fn deadlines_cover_idle_reads_and_full_writes() -> Result<()> {
        let (read, write) = io::pipe()?;
        let mut input = Fifo(File::from(OwnedFd::from(read)));
        let mut output = Fifo(File::from(OwnedFd::from(write)));
        rustix::fs::fcntl_setfl(&output.0, OFlags::NONBLOCK)?;
        let wait = Duration::from_millis(20);
        let mut byte = [0];
        let error = with_timeout(wait, || input.read(&mut byte)).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TimedOut);
        output.write_all(&[42])?;
        with_timeout(Duration::ZERO, || {
            let error = with_timeout(Duration::MAX, || input.read(&mut byte)).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::TimedOut);
        });
        input.read_exact(&mut byte)?;
        assert_eq!(byte, [42]);
        while let Ok(n) = output.0.write(&[1; 4096]) {
            assert!(n > 0);
        }
        let error = with_timeout(wait, || output.write_all(&[1])).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TimedOut);
        drop(input);
        assert_eq!(
            output.write_all(&[1]).unwrap_err().kind(),
            ErrorKind::BrokenPipe
        );
        Ok(())
    }
}
