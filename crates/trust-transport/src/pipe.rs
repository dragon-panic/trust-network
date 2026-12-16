//! Duplex streams between independently launched processes on a local POSIX
//! host. Each client writes a fixed-size rendezvous ID to the endpoint FIFO.
//! Only the two temporary byte streams are shared. Unlink them once connected.
use anyhow::{Context, Result, ensure};
use crypto::Id;
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::{CWD, Mode, OFlags, mkfifoat},
};
use std::{
    cell::Cell,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{FileTypeExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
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

pub struct Pipe {
    input: File,
    output: File,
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
thread_local! {
    static DEADLINE: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Bound a sequence of synchronous FIFO calls, including connection setup
/// and fragmented replies. Nested scopes can only shorten the deadline.
pub fn with_timeout<T>(timeout: Duration, work: impl FnOnce() -> T) -> T {
    struct Restore(Option<Instant>);
    impl Drop for Restore {
        fn drop(&mut self) {
            DEADLINE.set(self.0);
        }
    }
    let old = Restore(DEADLINE.get());
    let end = Instant::now() + timeout;
    DEADLINE.set(Some(old.0.map_or(end, |prior| prior.min(end))));
    work()
}

fn ready(file: &File, flags: PollFlags) -> io::Result<()> {
    let mut wait = Duration::from_secs(90);
    if let Some(end) = DEADLINE.get() {
        wait = wait.min(end.saturating_duration_since(Instant::now()));
    }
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
impl Read for Pipe {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        ready(&self.input, PollFlags::IN)?;
        self.input.read(buf)
    }
}
impl Write for Pipe {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        ready(&self.output, PollFlags::OUT)?;
        self.output.write(buf)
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
impl Pipe {
    pub fn try_clone(&self) -> io::Result<Self> {
        Ok(Self {
            input: self.input.try_clone()?,
            output: self.output.try_clone()?,
        })
    }
    pub fn connect(path: &Path) -> Result<Self> {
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
        Ok(Self { input, output })
    }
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
    pub fn accept(&mut self) -> Result<Pipe> {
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
        Ok(Pipe { input, output })
    }
}
