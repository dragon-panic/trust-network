use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    termios::{OptionalActions, Termios, tcgetattr, tcsetattr},
};
use std::io::{self, Write};

pub(crate) struct Terminal(Termios);

impl Terminal {
    pub(crate) fn enter() -> io::Result<Self> {
        let saved = tcgetattr(io::stdin())?;
        let mut raw = saved.clone();
        raw.make_raw();
        tcsetattr(io::stdin(), OptionalActions::Now, &raw)?;
        let guard = Self(saved);
        let mut out = io::stdout().lock();
        out.write_all(b"\x1b[?1049h\x1b[?2004h\x1b[?25l\x1b[2J")?;
        out.flush()?;
        Ok(guard)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = tcsetattr(io::stdin(), OptionalActions::Flush, &self.0);
        let mut out = io::stdout().lock();
        let _ = out.write_all(b"\x1b[0m\x1b[?2004l\x1b[?25h\x1b[?1049l");
        let _ = out.flush();
    }
}

pub(crate) fn byte(timeout_ms: i64) -> io::Result<Option<u8>> {
    let input = io::stdin();
    let mut fds = [PollFd::new(&input, PollFlags::IN)];
    let timeout = Timespec {
        tv_sec: 0,
        tv_nsec: timeout_ms * 1_000_000,
    };
    if poll(&mut fds, Some(&timeout))? == 0 {
        return Ok(None);
    }
    let mut buf = [0];
    // Read the fd directly so a buffered stdin never hides keys from poll.
    let len = rustix::io::read(input, &mut buf)?;
    Ok(Some(if len == 0 { 4 } else { buf[0] }))
}

pub(crate) fn sequence() -> io::Result<Vec<u8>> {
    let Some(prefix) = byte(40)? else {
        return Ok(Vec::new());
    };
    if !matches!(prefix, b'[' | b'O') {
        return Ok(vec![0]);
    }
    let mut seq = Vec::new();
    while seq.len() < 16 {
        let Some(b) = byte(40)? else {
            return Ok(vec![0]);
        };
        seq.push(b);
        if (0x40..=0x7e).contains(&b) {
            break;
        }
    }
    Ok(seq)
}
