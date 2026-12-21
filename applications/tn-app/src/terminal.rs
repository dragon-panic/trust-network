use crate::{
    host::{Action, Host},
    render,
};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    termios::{OptionalActions, Termios, tcgetattr, tcgetwinsize, tcsetattr},
};
use std::{
    io::{self, Write},
    time::{Duration, Instant},
};

pub(crate) struct Terminal(Termios);

impl Terminal {
    pub(crate) fn enter() -> io::Result<Self> {
        let saved = tcgetattr(io::stdin())?;
        let mut raw = saved.clone();
        raw.make_raw();
        tcsetattr(io::stdin(), OptionalActions::Now, &raw)?;
        let guard = Self(saved);
        let mut out = io::stdout().lock();
        out.write_all(b"\x1b[?1049h\x1b[?25l\x1b[2J")?;
        out.flush()?;
        Ok(guard)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = tcsetattr(io::stdin(), OptionalActions::Flush, &self.0);
        let mut out = io::stdout().lock();
        let _ = out.write_all(b"\x1b[0m\x1b[?25h\x1b[?1049l");
        let _ = out.flush();
    }
}

pub(crate) fn draw(lines: &[String]) -> io::Result<()> {
    let mut out = io::stdout().lock();
    if lines.len() == 1 {
        out.write_all(b"\x1b[2J")?;
    }
    for (i, line) in lines.iter().enumerate() {
        write!(out, "\x1b[{};1H", i + 1)?;
        if i == 0 || i + 1 == lines.len() {
            write!(out, "\x1b[7m{line}\x1b[K\x1b[0m")?;
        } else if line.starts_with("> ") {
            write!(out, "\x1b[1;36m{line}\x1b[0m\x1b[K")?;
        } else {
            write!(out, "{line}\x1b[K")?;
        }
    }
    out.flush()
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

fn escape(_host: &Host) -> io::Result<Action> {
    use Action::*;
    let seq = sequence()?;
    Ok(match seq.as_slice() {
        [] => Stop,
        b"A" => Previous,
        b"B" => Next,
        #[cfg(feature = "media")]
        key @ (b"C" | b"D") if _host.live() && _host.presenter.session.is_some() => {
            let pos = _host.presenter.session.as_ref().unwrap().position;
            Seek(if key == b"D" {
                pos.saturating_sub(2)
            } else {
                (pos + 2).min(_host.view.current().seconds - 1)
            })
        }
        b"21~" => Exit,
        _ => Invalid,
    })
}

fn key(b: u8, host: &Host) -> io::Result<Action> {
    use Action::*;
    Ok(match b {
        b'q' | 3 | 4 => Exit,
        27 => return escape(host),
        b'1'..=b'9' => Choose((b - b'1') as usize),
        b'k' => Previous,
        b'j' => Next,
        b'\r' | b'\n' => Play,
        b'y' => Decide(true),
        b'n' => Decide(false),
        b' ' if host.presenter.session.as_ref().is_some_and(|s| s.paused) => Resume,
        b' ' => Pause,
        b's' => Stop,
        b'\t' => Switch,
        b'u' => ToggleAvailability,
        b'r' => Refresh,
        12 => Redraw,
        _ => Invalid,
    })
}

pub fn run(mut host: Host) -> io::Result<()> {
    let _terminal = Terminal::enter()?;
    let mut last_size = None;
    let mut dirty = true;
    let mut tick = Instant::now();
    loop {
        let size = tcgetwinsize(io::stdout())?;
        let (cols, rows) = (size.ws_col as usize, size.ws_row as usize);
        dirty |= host.poll();
        if !host.live() && host.presenter.session.as_ref().is_some_and(|s| !s.paused) {
            let elapsed = tick.elapsed().as_secs();
            if elapsed > 0 {
                host.handle(Action::Tick(elapsed.min(u32::MAX as u64) as u32));
                tick += Duration::from_secs(elapsed);
                dirty = true;
            }
        }
        if dirty || last_size != Some((cols, rows)) {
            draw(&render::screen(&host, cols, rows))?;
            last_size = Some((cols, rows));
            dirty = false;
        }
        let Some(b) = byte(100)? else { continue };
        let action = key(b, &host)?;
        if action == Action::Exit {
            host.close();
            return Ok(());
        }
        // A resize can arrive while poll is waiting. Never approve an
        // action against a frame the terminal can no longer display.
        let current = tcgetwinsize(io::stdout())?;
        if action != Action::Stop
            && (cols < render::MIN_WIDTH
                || rows < render::MIN_HEIGHT
                || current.ws_col != size.ws_col
                || current.ws_row != size.ws_row)
        {
            continue;
        }
        if host.confirming() && action == Action::Decide(true) || action == Action::Resume {
            tick = Instant::now();
        }
        host.handle(action);
        dirty = true;
    }
}
