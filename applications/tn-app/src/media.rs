//! Only the local operator can supply file paths. The guest sees display
//! labels and opaque item references. A sibling owns the window and audio.
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
use std::{
    io::{ErrorKind, Read, Result, Write},
    os::unix::fs::MetadataExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub struct Entry {
    pub label: String,
    adapter: Option<Adapter>,
    path: PathBuf,
    revision: String,
    pub seconds: u32,
}

struct Adapter {
    slot: usize,
    segment: u32,
    through: u64,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Description {
    label: String,
    seconds: u32,
    revision: String,
    segment: u32,
    through: u64,
    profile: String,
}

// Read at most one small list from the fixed installed adapter. The guest
// cannot select a helper, request a rescan or see paths and revision pins.
pub fn catalog(path: PathBuf) -> Result<Vec<Entry>> {
    let mut child = Command::new(std::env::current_exe()?.with_file_name("tn-source"))
        .env_clear()
        .arg(&path)
        .arg("list")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let result = describe(&mut child, path);
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn describe(child: &mut Child, path: PathBuf) -> Result<Vec<Entry>> {
    let end = Instant::now() + WAIT;
    let mut data = Vec::new();
    let mut output = child.stdout.take().unwrap();
    fcntl_setfl(&output, fcntl_getfl(&output)? | OFlags::NONBLOCK)?;
    let mut buf = [0; 1024];
    loop {
        if Instant::now() >= end {
            return Err(ErrorKind::TimedOut.into());
        }
        match output.read(&mut buf) {
            Ok(0) => match child.try_wait()? {
                Some(status) if status.success() => break,
                Some(_) => return Err(ErrorKind::InvalidData.into()),
                None => sleep(Duration::from_millis(2)),
            },
            Ok(n) if n + data.len() <= 8192 => data.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == ErrorKind::WouldBlock => sleep(Duration::from_millis(2)),
            _ => return Err(ErrorKind::InvalidData.into()),
        }
    }
    let rows: Vec<Description> = serde_json::from_slice(&data)?;
    if !(1..=9).contains(&rows.len()) {
        return Err(ErrorKind::InvalidData.into());
    }
    rows.into_iter()
        .enumerate()
        .map(|(i, row)| {
            if row.profile != "webm-av1-opus-320x180-25-mono"
                || !(1..=40).contains(&row.seconds)
                || row.segment == 0
                || row.segment > row.seconds
                || row.seconds % row.segment != 0
                || row.revision.len() != 64
                || !row.revision.bytes().all(|b| b.is_ascii_hexdigit())
                || !(1..=160).contains(&row.label.len())
                || expired(row.through)
            {
                return Err(ErrorKind::InvalidData.into());
            }
            Ok(Entry {
                path: path.clone(),
                label: row.label,
                seconds: row.seconds,
                revision: row.revision,
                adapter: Some(Adapter {
                    slot: i + 1,
                    segment: row.segment,
                    through: row.through,
                }),
            })
        })
        .collect()
}

fn expired(through: u64) -> bool {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(true, |t| t.as_secs() > through)
}

impl Entry {
    #[cfg(feature = "files")]
    pub fn sealed(file: &std::fs::File, seconds: u32) -> Self {
        use std::os::fd::AsRawFd;
        Self {
            label: "Verified recording".into(),
            adapter: None,
            path: format!("{}/{}", std::process::id(), file.as_raw_fd()).into(),
            revision: "sealed".into(),
            seconds,
        }
    }

    pub fn local(path: PathBuf, seconds: u32, number: usize) -> Result<Self> {
        let info = path.symlink_metadata()?;
        if !info.is_file() || info.len() > 64 << 20 {
            return Err(ErrorKind::InvalidInput.into());
        }
        let revision = format!(
            "{}-{}-{}-{}-{}",
            info.dev(),
            info.ino(),
            info.len(),
            info.ctime(),
            info.ctime_nsec()
        );
        Ok(Self {
            label: format!("Local film {number}"),
            adapter: None,
            path,
            revision,
            seconds,
        })
    }
}

pub enum Update {
    Playing(u32),
    Paused(u32),
    Ended,
    Closed,
}

pub struct Player {
    child: Child,
    through: Option<u64>,
    response: Vec<u8>,
    deadline: Option<Instant>,
    ready: bool,
    pub started: bool,
    pub seeking: bool,
}

const WAIT: Duration = Duration::from_secs(3);

impl Player {
    pub fn launch(file: &Entry, target: Option<u32>) -> Result<Self> {
        let path = std::env::current_exe()?.with_file_name("tn-present");
        let mut command = Command::new(path);
        command
            .arg(&file.path)
            .arg(file.seconds.to_string())
            .arg(target.unwrap_or(0).to_string())
            .arg(&file.revision);
        if let Some(adapter) = &file.adapter {
            if expired(adapter.through) {
                return Err(ErrorKind::PermissionDenied.into());
            }
            command
                .arg(adapter.slot.to_string())
                .arg(adapter.segment.to_string());
        }
        let child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let player = Self {
            child,
            through: file.adapter.as_ref().map(|a| a.through),
            response: Vec::new(),
            deadline: Some(Instant::now() + WAIT),
            ready: false,
            started: false,
            seeking: target.is_some(),
        };
        let input = player.child.stdin.as_ref().unwrap();
        let output = player.child.stdout.as_ref().unwrap();
        fcntl_setfl(input, fcntl_getfl(input)? | OFlags::NONBLOCK)?;
        fcntl_setfl(output, fcntl_getfl(output)? | OFlags::NONBLOCK)?;
        Ok(player)
    }

    pub fn command(&mut self, command: u8) -> Result<()> {
        self.deadline = Some(Instant::now() + WAIT);
        self.child.stdin.as_mut().unwrap().write_all(&[command])
    }

    pub fn poll(&mut self, duration: u32) -> Result<Option<Update>> {
        if self.through.is_some_and(expired) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        if self
            .deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            return Err(ErrorKind::TimedOut.into());
        }
        let mut byte = [0];
        loop {
            match self.child.stdout.as_mut().unwrap().read(&mut byte) {
                Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                Ok(_) if byte[0] == b'\n' => break,
                Ok(_) if self.response.len() < 32 => self.response.push(byte[0]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(None),
                _ => return Err(ErrorKind::InvalidData.into()),
            }
        }
        let line = std::mem::take(&mut self.response);
        if line == b"CLOSED" {
            return Ok(Some(Update::Closed));
        }
        if !self.ready && line == b"READY" {
            self.ready = true;
            self.command(b'g')?;
            return Ok(None);
        }
        if !self.ready {
            return Err(ErrorKind::InvalidData.into());
        }
        if self.started && line == b"ENDED" {
            return Ok(Some(Update::Ended));
        }
        let (state, pos) = std::str::from_utf8(&line)
            .ok()
            .and_then(|s| s.split_once(' '))
            .ok_or(ErrorKind::InvalidData)?;
        let seconds = pos
            .parse::<u32>()
            .ok()
            .filter(|&n| n < duration)
            .ok_or(ErrorKind::InvalidData)?;
        match state {
            "PLAYING" => {
                self.deadline = Some(Instant::now() + WAIT);
                Ok(Some(Update::Playing(seconds)))
            }
            "PAUSED" if self.started => {
                self.deadline = None;
                Ok(Some(Update::Paused(seconds)))
            }
            _ => Err(ErrorKind::InvalidData.into()),
        }
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        let _ = self.child.stdin.take().unwrap().write_all(b"q");
        let deadline = Instant::now() + Duration::from_millis(250);
        while Instant::now() < deadline {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            sleep(Duration::from_millis(5));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
