//! Only the local operator can supply file paths. The guest sees display
//! labels and opaque item references. A sibling owns the window and audio.
use app_runtime::helper::Helper;
pub mod screening;
use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
use std::{
    io::{ErrorKind, Read, Result, Write},
    os::unix::fs::MetadataExt,
    path::PathBuf,
    process::{Child, Stdio},
    thread::sleep,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[derive(Clone)]
pub struct Entry {
    pub label: String,
    adapter: Option<Adapter>,
    path: PathBuf,
    revision: String,
    pub seconds: u32,
}

#[derive(Clone)]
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
    let mut child = Helper::Source.spawn(|command| {
        command
            .env_clear()
            .arg(&path)
            .arg("list")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
    })?;
    let result = receive(&mut child, WAIT);
    let _ = child.kill();
    let _ = child.wait();
    describe(result?, path)
}

fn receive(child: &mut Child, timeout: Duration) -> Result<Vec<u8>> {
    let end = Instant::now() + timeout;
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
    Ok(data)
}

fn describe(data: Vec<u8>, path: PathBuf) -> Result<Vec<Entry>> {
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

    pub fn photo(file: &std::fs::File) -> Self {
        Self {
            label: "Photograph".into(),
            revision: "rgb".into(),
            ..Self::sealed(file, 1)
        }
    }

    pub fn local(path: PathBuf, seconds: u32, number: usize) -> Result<Self> {
        let info = path.symlink_metadata()?;
        if !info.is_file() || info.len() > MAX_RECORDING {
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
    Displayed,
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
}

const WAIT: Duration = Duration::from_secs(3);

pub struct Recording {
    // Keep the anonymous file alive across presenter restarts on seek.
    pub file: std::fs::File,
    pub position: tn_app::position::Position,
}

pub fn sealed_file(bytes: &[u8]) -> Result<std::fs::File> {
    use rustix::fs::{MemfdFlags, SealFlags, fcntl_add_seals, memfd_create};
    // A crash before the presenter starts must not leave a plaintext file.
    let mut file = std::fs::File::from(memfd_create(
        "recording",
        MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING,
    )?);
    file.write_all(bytes)?;
    fcntl_add_seals(
        &file,
        SealFlags::WRITE | SealFlags::GROW | SealFlags::SHRINK | SealFlags::SEAL,
    )?;
    Ok(file)
}

pub const MAX_PHOTO: u64 = 32 << 20;

pub fn photo(bytes: &[u8], png: bool) -> Result<Vec<u8>> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_PHOTO {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut plane = vec![0; 8 + 960 * 720 * 3];
    transform(
        if png { "--png" } else { "--jpeg" },
        b"TNI1",
        bytes,
        &mut plane,
    )?;
    let width = u32::from_le_bytes(plane[..4].try_into().unwrap());
    let height = u32::from_le_bytes(plane[4..8].try_into().unwrap());
    if !(1..=960).contains(&width) || !(1..=720).contains(&height) {
        return Err(ErrorKind::InvalidData.into());
    }
    plane.truncate(8 + (width * height * 3) as usize);
    Ok(plane)
}

fn transform(mode: &str, ready: &[u8; 4], bytes: &[u8], output: &mut [u8]) -> Result<()> {
    let decoder = Helper::Decoder.spawn(|command| {
        command
            .env_clear()
            .arg(mode)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
    })?;
    app_runtime::child_io::exchange_into(decoder, ready, bytes, WAIT, output)
}

pub fn rendition(bytes: &[u8], png: bool) -> anyhow::Result<(Vec<u8>, String)> {
    let plane = photo(bytes, png)?;
    let width = u32::from_le_bytes(plane[..4].try_into().unwrap());
    let height = u32::from_le_bytes(plane[4..8].try_into().unwrap());
    let mut encoded = vec![0; 4 + (3 << 20)];
    transform("--encode-png", b"TNE1", &plane, &mut encoded)?;
    let size = u32::from_le_bytes(encoded[..4].try_into().unwrap()) as usize;
    anyhow::ensure!(size > 0 && size <= encoded.len() - 4, "invalid rendition");
    let output = encoded[4..4 + size].to_vec();
    anyhow::ensure!(photo(&output, true)? == plane, "different rendition pixels");
    let gray: Vec<u8> = plane[8..]
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| ((u16::from(p[0]) * 77 + u16::from(p[1]) * 150 + u16::from(p[2]) * 29) >> 8) as u8)
        .collect();
    let preview = tn_app::kit::preview(
        &gray,
        width,
        height,
        tn_app::kit::Rectangle {
            left: 0,
            top: 0,
            width,
            height,
        },
    )?;
    Ok((
        output,
        format!(
            "Flattened PNG {width} x {height}. Only visible RGB pixels. Grayscale preview\n{preview}"
        ),
    ))
}

pub const MAX_RECORDING: u64 = 64 << 20;

pub fn recording_length(bytes: &[u8]) -> Result<u32> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_RECORDING {
        return Err(ErrorKind::InvalidInput.into());
    }
    let decoder = Helper::Decoder.spawn(|command| {
        command
            .env_clear()
            .arg("--duration")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
    })?;
    let [seconds] = app_runtime::child_io::exchange(decoder, b"TNL1", bytes, WAIT)?;
    if !(1..=40).contains(&seconds) {
        return Err(ErrorKind::InvalidData.into());
    }
    Ok(seconds.into())
}

impl Player {
    // Viewer must reject an incomplete installation before fetching a stream.
    // The presenter checks the decoder again when opening the actual session.
    pub fn check_installation() -> Result<()> {
        Helper::Presenter.check()?;
        Helper::Decoder.check()
    }

    pub fn launch(file: &Entry, target: Option<u32>) -> Result<Self> {
        if file
            .adapter
            .as_ref()
            .is_some_and(|adapter| expired(adapter.through))
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        Helper::Decoder.check()?;
        if let Some(adapter) = &file.adapter {
            if adapter.slot == 0 {
                Helper::Screening
            } else {
                Helper::Source
            }
            .check()?;
        }
        let child = Helper::Presenter.spawn(|command| {
            command
                .arg(&file.path)
                .arg(file.seconds.to_string())
                .arg(target.unwrap_or(0).to_string())
                .arg(&file.revision);
            if let Some(adapter) = &file.adapter {
                command
                    .arg(adapter.slot.to_string())
                    .arg(adapter.segment.to_string());
            }
            command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
        })?;
        let player = Self {
            child,
            through: file.adapter.as_ref().map(|a| a.through),
            response: Vec::new(),
            deadline: Some(Instant::now() + WAIT),
            ready: false,
            started: false,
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
        if !self.started && line == b"DISPLAYED" {
            self.deadline = None;
            return Ok(Some(Update::Displayed));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry_blocks_listing_seek_and_paused_playback() {
        let description = |through: u64| {
            let rows = serde_json::json!([{
                "label": "Film", "seconds": 4, "revision": "a".repeat(64),
                "segment": 2, "through": through, "profile": "webm-av1-opus-320x180-25-mono"
            }]);
            describe(rows.to_string().into_bytes(), PathBuf::new())
        };
        assert!(description(0).is_err());
        let mut film = description(u64::MAX).unwrap().remove(0);
        film.adapter.as_mut().unwrap().through = 0;
        assert!(
            matches!(Player::launch(&film, Some(2)), Err(e) if e.kind() == ErrorKind::PermissionDenied)
        );

        // A paused presenter has no progress deadline. Expiry must still
        // interrupt the session before the host waits for another frame.
        let child = std::process::Command::new("cat")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut player = Player {
            child,
            through: Some(0),
            response: Vec::new(),
            deadline: None,
            ready: true,
            started: true,
        };
        assert!(matches!(player.poll(4), Err(e) if e.kind() == ErrorKind::PermissionDenied));
    }
}
