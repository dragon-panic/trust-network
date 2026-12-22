//! Host endpoint. The decoder sees one byte stream and never sees the
//! terminal, file, audio device, window, or controls.
use app_runtime::helper::Helper;
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::{Mode, OFlags, fcntl_getfl, fcntl_setfl, open},
};
use std::{
    collections::VecDeque,
    env,
    fs::File,
    io::{self, ErrorKind, Read, Result, Write},
    os::fd::AsFd,
    os::unix::fs::MetadataExt,
    path::Path,
    process::{Child, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

const VIDEO: usize = 86400;
const AUDIO: usize = 3840;
const QUEUE: usize = 3;
const TIMEOUT: Duration = Duration::from_secs(2);

fn check(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(ErrorKind::InvalidData.into())
    }
}

mod display {
    use super::{AUDIO, Result, VIDEO, check};
    use std::io::ErrorKind;

    unsafe extern "C" {
        fn display_init(headless: i32) -> i32;
        fn display_closed() -> i32;
        fn display_photo(headless: i32, rgb: *const u8, width: i32, height: i32) -> i32;
        fn display_redraw() -> i32;
        #[cfg(feature = "headless")]
        fn display_test_close();
        fn display_pause(pause: i32) -> i32;
        fn display_queued() -> i32;
        fn display_sound(bytes: *const u8) -> i32;
        fn display_frame(bytes: *const u8, seconds: u32, paused: i32) -> i32;
        fn display_quit();
    }

    pub struct Display;
    // SAFETY: one window and audio stream on the main thread. SDL copies
    // each checked input synchronously. A null picture reuses the texture.
    impl Display {
        pub fn open() -> Result<Self> {
            check(unsafe { display_init(i32::from(cfg!(feature = "headless"))) } == 0)?;
            Ok(Self)
        }

        pub fn photo(rgb: &[u8], width: u32, height: u32) -> Result<Self> {
            check(
                (1..=960).contains(&width)
                    && (1..=720).contains(&height)
                    && rgb.len() == (3 * width * height) as usize,
            )?;
            check(
                unsafe {
                    display_photo(
                        i32::from(cfg!(feature = "headless")),
                        rgb.as_ptr(),
                        width as i32,
                        height as i32,
                    )
                } == 0,
            )?;
            Ok(Self)
        }

        pub fn redraw(&self) -> Result<()> {
            check(unsafe { display_redraw() } == 0)
        }

        #[cfg(feature = "headless")]
        pub fn test_close(&self) {
            unsafe { display_test_close() }
        }

        pub fn closed(&self) -> bool {
            unsafe { display_closed() != 0 }
        }
        pub fn pause(&self, pause: bool) -> Result<()> {
            check(unsafe { display_pause(pause.into()) } == 0)
        }
        pub fn queued(&self) -> Result<usize> {
            usize::try_from(unsafe { display_queued() }).map_err(|_| ErrorKind::InvalidData.into())
        }
        pub fn sound(&self, bytes: &[u8]) -> Result<()> {
            check(bytes.len() == AUDIO && unsafe { display_sound(bytes.as_ptr()) } == 0)
        }
        pub fn frame(&self, bytes: Option<&[u8]>, seconds: u32, paused: bool) -> Result<()> {
            let data = if let Some(bytes) = bytes {
                check(bytes.len() == VIDEO)?;
                bytes.as_ptr()
            } else {
                std::ptr::null()
            };
            check(unsafe { display_frame(data, seconds, paused.into()) } == 0)
        }
    }

    impl Drop for Display {
        fn drop(&mut self) {
            unsafe { display_quit() }
        }
    }
}

fn nonblocking(fd: &impl AsFd) -> Result<()> {
    fcntl_setfl(fd, fcntl_getfl(fd)? | OFlags::NONBLOCK)?;
    Ok(())
}

fn control() -> Result<Option<u8>> {
    let stdin = io::stdin();
    if poll(
        &mut [PollFd::new(&stdin, PollFlags::IN)],
        Some(&Timespec::default()),
    )? == 0
    {
        return Ok(None);
    }
    let mut byte = [0];
    Ok(Some(if rustix::io::read(stdin, &mut byte)? == 0 {
        b'q'
    } else {
        byte[0]
    }))
}

fn fill(input: &mut impl Read, bytes: &mut [u8], used: &mut usize) -> Result<bool> {
    while *used < bytes.len() {
        match input.read(&mut bytes[*used..]) {
            Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
            Ok(n) => *used += n,
            Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(false),
            Err(e) => return Err(e),
        }
    }
    Ok(true)
}

struct Decoder(Child);

impl Drop for Decoder {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Decoder {
    fn start() -> Result<Self> {
        let deadline = Instant::now() + TIMEOUT;
        let child = Helper::Decoder.spawn(|command| {
            command
                .env_clear()
                .current_dir("/")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
        })?;
        let mut decoder = Self(child);
        let child = &mut decoder.0;
        nonblocking(child.stdin.as_ref().unwrap())?;
        nonblocking(child.stderr.as_ref().unwrap())?;
        let output = child.stdout.as_mut().unwrap();
        nonblocking(output)?;
        let mut marker = [0; 4];
        let mut used = 0;
        while !fill(output, &mut marker, &mut used)? {
            check(Instant::now() < deadline)?;
            sleep(Duration::from_millis(2));
        }
        check(marker == *b"TND1")?;
        Ok(decoder)
    }

    // After the authorized duration reject even a partial extra frame.
    fn done(&mut self) -> Result<bool> {
        for pipe in [
            self.0.stdout.as_mut().unwrap() as &mut dyn Read,
            self.0.stderr.as_mut().unwrap(),
        ] {
            match pipe.read(&mut [0]) {
                Ok(0) => (),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(false),
                _ => return Err(ErrorKind::InvalidData.into()),
            }
        }
        let Some(status) = self.0.try_wait()? else {
            return Ok(false);
        };
        check(status.success() && self.0.stdin.is_none())?;
        Ok(true)
    }
}

enum Input {
    File(File),
    Adapter(Child),
}

impl Drop for Input {
    fn drop(&mut self) {
        if let Self::Adapter(child) = self {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Input {
    fn read(&mut self, bytes: &mut [u8]) -> Result<usize> {
        match self {
            Self::File(file) => file.read(bytes),
            Self::Adapter(child) => {
                let n = child.stdout.as_mut().unwrap().read(bytes)?;
                if n == 0 {
                    let status = child.try_wait()?.ok_or(ErrorKind::WouldBlock)?;
                    check(status.success())?;
                }
                Ok(n)
            }
        }
    }

    fn open(
        path: &Path,
        revision: Option<&str>,
        slot: Option<usize>,
        start: usize,
    ) -> Result<Self> {
        if let Some(slot) = slot {
            let revision = revision.ok_or(ErrorKind::InvalidInput)?;
            let helper = if slot == 0 {
                Helper::Screening
            } else {
                Helper::Source
            };
            let child = helper.spawn(|command| {
                command
                    .env_clear()
                    .arg(path)
                    .arg("play")
                    .arg(slot.to_string())
                    .arg(revision)
                    .arg(start.to_string())
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null());
            })?;
            let input = Self::Adapter(child);
            if let Self::Adapter(child) = &input {
                nonblocking(child.stdout.as_ref().unwrap())?;
            }
            return Ok(input);
        }
        if revision == Some("sealed") {
            use rustix::fs::{SealFlags, fcntl_get_seals};
            let (pid, fd) = path
                .to_str()
                .and_then(|s| s.split_once('/'))
                .ok_or(ErrorKind::InvalidInput)?;
            let pid = pid.parse::<u32>().map_err(|_| ErrorKind::InvalidInput)?;
            let fd = fd.parse::<u32>().map_err(|_| ErrorKind::InvalidInput)?;
            let source = File::from(open(
                format!("/proc/{pid}/fd/{fd}"),
                OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY,
                Mode::empty(),
            )?);
            check(
                fcntl_get_seals(&source)?
                    .contains(SealFlags::WRITE | SealFlags::GROW | SealFlags::SHRINK),
            )?;
            let info = source.metadata()?;
            check(info.is_file() && info.len() <= 64 << 20)?;
            return Ok(Self::File(source));
        }
        Self::local(path, revision)
    }

    fn local(path: &Path, revision: Option<&str>) -> Result<Self> {
        let flags =
            OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::NOCTTY;
        let file = File::from(open(path, flags, Mode::empty())?);
        let info = file.metadata()?;
        check(info.is_file() && info.len() <= 64 << 20)?;
        if let Some(revision) = revision {
            check(
                revision
                    == format!(
                        "{}-{}-{}-{}-{}",
                        info.dev(),
                        info.ino(),
                        info.len(),
                        info.ctime(),
                        info.ctime_nsec()
                    ),
            )?;
        }
        Ok(Self::File(file))
    }
}

struct Source {
    input: Input,
    remaining: usize,
    bytes: [u8; 16384],
    offset: usize,
    len: usize,
}

impl Source {
    fn new(input: Input) -> Self {
        Self {
            input,
            remaining: 64 << 20,
            bytes: [0; 16384],
            offset: 0,
            len: 0,
        }
    }

    fn feed(&mut self, child: &mut Child) -> Result<()> {
        let Some(input) = &mut child.stdin else {
            return Ok(());
        };
        if self.offset == self.len {
            self.len = match self.input.read(&mut self.bytes) {
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(()),
                result => result?,
            };
            self.remaining = self
                .remaining
                .checked_sub(self.len)
                .ok_or(ErrorKind::InvalidData)?;
            self.offset = 0;
            if self.len == 0 {
                child.stdin.take();
                return Ok(());
            }
        }
        match input.write(&self.bytes[self.offset..self.len]) {
            Ok(0) => return Err(ErrorKind::WriteZero.into()),
            Ok(n) => self.offset += n,
            Err(e) if e.kind() == ErrorKind::WouldBlock => (),
            Err(e) => return Err(e),
        }
        Ok(())
    }
}

struct Pair {
    picture: Vec<u8>,
    sound: [u8; AUDIO + 4],
    video_len: usize,
    audio_len: usize,
}

impl Pair {
    fn next(&mut self, child: &mut Child, index: usize) -> Result<bool> {
        let video = fill(
            child.stdout.as_mut().unwrap(),
            &mut self.picture,
            &mut self.video_len,
        )?;
        let audio = fill(
            child.stderr.as_mut().unwrap(),
            &mut self.sound,
            &mut self.audio_len,
        )?;
        if !video || !audio {
            return Ok(false);
        }
        let expected = (index as u32 * 40).to_le_bytes();
        check(self.picture[..4] == expected && self.sound[..4] == expected)?;
        self.video_len = 0;
        self.audio_len = 0;
        Ok(true)
    }
}

fn play(
    path: &Path,
    total: usize,
    skip: usize,
    revision: Option<&str>,
    slot: Option<usize>,
    start: usize,
) -> Result<()> {
    let mut decoder = Decoder::start()?;
    let display = display::Display::open()?;
    println!("READY");
    loop {
        if display.closed() {
            println!("CLOSED");
            return Ok(());
        }
        match control()? {
            Some(b'g') => break,
            Some(b'q') => return Ok(()),
            _ => sleep(Duration::from_millis(5)),
        }
    }
    let mut source = Source::new(Input::open(path, revision, slot, start)?);
    let mut pair = Pair {
        picture: vec![0; VIDEO + 4],
        sound: [0; AUDIO + 4],
        video_len: 0,
        audio_len: 0,
    };
    let mut pictures = VecDeque::new();
    let mut index = start * 25;
    let mut received = 0;
    let mut shown = 0;
    let mut paused = false;
    let mut progress = Instant::now();
    let mut finished = false;
    loop {
        if display.closed() {
            println!("CLOSED");
            return Ok(());
        }
        match control()? {
            Some(b'q') => return Ok(()),
            #[cfg(feature = "headless")]
            Some(b'w') => display.test_close(),
            Some(key @ (b'p' | b'r')) if shown > 0 => {
                paused = key == b'p';
                display.pause(paused)?;
                let seconds = (shown - 1 + skip) / 25;
                display.frame(None, seconds as u32, paused)?;
                println!("{} {seconds}", if paused { "PAUSED" } else { "PLAYING" });
                progress = Instant::now();
            }
            _ => (),
        }
        if let Some(status) = decoder.0.try_wait()? {
            check(status.success())?;
        }
        if paused {
            sleep(Duration::from_millis(10));
            continue;
        }
        check(progress.elapsed() < TIMEOUT)?;
        if !finished {
            source.feed(&mut decoder.0)?;
            if index == total {
                finished = decoder.done()?;
            } else if pictures.len() < QUEUE && pair.next(&mut decoder.0, index)? {
                index += 1;
                if index <= skip {
                    progress = Instant::now();
                    continue;
                }
                display.sound(&pair.sound[4..])?;
                pictures.push_back(pair.picture[4..].to_vec());
                received += 1;
            }
        }
        // The device's input queue is our clock. Issue at most three future
        // pictures and one partial pair. No decoder-provided allocation sizes.
        if received >= QUEUE {
            let queued = display.queued()?;
            let played = (received * AUDIO)
                .checked_sub(queued)
                .ok_or(ErrorKind::InvalidData)?;
            if shown < received && played >= shown * AUDIO {
                let frame = pictures.pop_front().unwrap();
                display.frame(Some(&frame), ((shown + skip) / 25) as u32, false)?;
                if shown == 0 {
                    display.pause(false)?;
                }
                if shown % 25 == 0 {
                    println!("PLAYING {}", (shown + skip) / 25);
                }
                shown += 1;
                progress = Instant::now();
            }
            if finished && shown + skip == total && queued == 0 {
                println!("ENDED");
                return Ok(());
            }
        }
        if index < skip {
            let pipe = decoder.0.stdout.as_ref().unwrap();
            let _ = poll(
                &mut [PollFd::new(pipe, PollFlags::IN)],
                Some(&Timespec {
                    tv_sec: 0,
                    tv_nsec: 500_000,
                }),
            )?;
        } else {
            sleep(Duration::from_millis(1));
        }
    }
}

fn show_photo(path: &Path) -> Result<()> {
    let Input::File(file) = &mut Input::open(path, Some("sealed"), None, 0)? else {
        return Err(ErrorKind::InvalidData.into());
    };
    let mut dimensions = [0; 8];
    file.read_exact(&mut dimensions)?;
    let w = u32::from_le_bytes(dimensions[..4].try_into().unwrap());
    let h = u32::from_le_bytes(dimensions[4..].try_into().unwrap());
    check((1..=960).contains(&w) && (1..=720).contains(&h))?;
    let mut rgb = vec![0; (w * h * 3) as usize];
    file.read_exact(&mut rgb)?;
    check(file.read(&mut [0])? == 0)?;
    let display = display::Display::photo(&rgb, w, h)?;
    println!("READY");
    let mut shown = false;
    loop {
        if display.closed() {
            println!("CLOSED");
            return Ok(());
        }
        match control()? {
            Some(b'g') if !shown => {
                display.redraw()?;
                shown = true;
                println!("DISPLAYED");
            }
            Some(b'q') => return Ok(()),
            None if shown => display.redraw()?,
            _ => (),
        }
        sleep(Duration::from_millis(40));
    }
}

fn run() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let path = args.next().ok_or(ErrorKind::InvalidInput)?;
    let seconds: usize = args
        .next()
        .and_then(|arg| arg.to_str()?.parse().ok())
        .ok_or(ErrorKind::InvalidInput)?;
    let skip: usize = match args.next() {
        Some(s) => s
            .to_str()
            .and_then(|s| s.parse().ok())
            .ok_or(ErrorKind::InvalidInput)?,
        None => 0,
    };
    let revision = args
        .next()
        .map(|s| s.into_string().map_err(|_| ErrorKind::InvalidInput))
        .transpose()?;
    let (slot, start) = if let Some(slot) = args.next() {
        let n = slot
            .to_str()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|n| *n <= 9)
            .ok_or(ErrorKind::InvalidInput)?;
        let segment = args
            .next()
            .and_then(|v| v.to_str()?.parse::<usize>().ok())
            .filter(|n| (1..=40).contains(n))
            .ok_or(ErrorKind::InvalidInput)?;
        (Some(n), skip / segment * segment)
    } else {
        (None, 0)
    };
    check(args.next().is_none() && (1..=40).contains(&seconds) && skip < seconds)?;
    if revision.as_deref() == Some("rgb") {
        check(slot.is_none() && skip == 0 && seconds == 1)?;
        return show_photo(Path::new(&path));
    }
    play(
        Path::new(&path),
        seconds * 25,
        skip * 25,
        revision.as_deref(),
        slot,
        start,
    )
}

fn main() {
    if run().is_err() {
        println!("FAILED");
        std::process::exit(1);
    }
}
