use super::{Desktop, Event, Home, Overlay, PERSONAS, PLACES, Page};
use crate::terminal::{Terminal, byte, sequence};

use rustix::termios::{QueueSelector, tcflush, tcgetwinsize};
use std::{
    ffi::OsString,
    io::{self, BufRead, Read, Write},
};

mod style;

pub const USAGE: &str = "tn-app --desktop [--packages DIR] [--profile DIR] [--library [--film PATH SECONDS] [--test-provider] [--lose-reply] | --services FILE [--scripted-trial]] [--home sidebar|shortcuts|none|failed] [--line|--tui]";
const SPLIT: usize = 72;
const NAV: usize = 22;
const LINE_WIDTH: usize = 120;

pub fn run(args: impl Iterator<Item = OsString>, tty: bool) -> io::Result<()> {
    let mut packages = None;
    let mut profile = super::Profile::default();
    let mut library = false;
    let mut services: Option<std::path::PathBuf> = None;
    let mut scripted = false;
    let mut film = None;
    let mut jobs = false;
    let mut lose_reply = false;
    let mut home = None;
    let mut keyboard = tty;
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--profile") => {
                profile = super::Profile::open(
                    args.next().ok_or_else(|| io::Error::other(USAGE))?.into(),
                )?
            }
            Some("--services") => {
                services = Some(args.next().ok_or_else(|| io::Error::other(USAGE))?.into())
            }
            Some("--film") => {
                let path = args.next().ok_or_else(|| io::Error::other(USAGE))?;
                let seconds = args
                    .next()
                    .and_then(|s| s.to_str()?.parse().ok())
                    .filter(|i| (1..=40).contains(i))
                    .ok_or_else(|| io::Error::other(USAGE))?;
                film = Some(crate::media::Entry::local(path.into(), seconds, 1)?);
            }
            Some("--test-provider") => jobs = true,
            Some("--scripted-trial") => scripted = true,
            Some("--library") => library = true,
            Some("--lose-reply") => lose_reply = true,
            Some("--packages") => {
                packages = Some(args.next().ok_or_else(|| io::Error::other(USAGE))?.into())
            }
            Some("--line") => keyboard = false,
            Some("--tui") if tty => keyboard = true,
            Some("--home") => {
                home = Some(match args.next().as_ref().and_then(|s| s.to_str()) {
                    Some("sidebar") => Home::Sidebar,
                    Some("shortcuts") => Home::Shortcuts,
                    Some("none") => Home::None,
                    Some("failed") => Home::Failed,
                    _ => return Err(io::Error::other(USAGE)),
                })
            }
            _ => return Err(io::Error::other(USAGE)),
        }
    }
    if (jobs || film.is_some()) && (!library || packages.is_none()) {
        return Err(io::Error::other(USAGE));
    }
    if services.is_some()
        && (packages.is_none() || library || lose_reply || (!keyboard && !scripted))
    {
        return Err(io::Error::other(
            "Service trial needs --packages and a TUI or explicitly scripted trial",
        ));
    }
    let _terminal = keyboard.then(Terminal::enter).transpose()?;
    let mut desk = Desktop::installed(home.or(profile.home()).unwrap_or(Home::Sidebar), packages);
    if let Some(path) = services {
        desk.library.service =
            Some(super::service::Service::open(&path).map_err(io::Error::other)?);
        desk.text = true;
        desk.switch(0, 1);
    }
    desk.profile = profile;
    desk.activity.film = film;
    desk.activity.provider = jobs.then(Default::default);
    desk.library.lose_reply = lose_reply;
    desk.text |= library && desk.packages.is_some();
    let stdin = std::fs::File::from(rustix::io::dup(io::stdin())?);
    let mut input = io::BufReader::new(stdin);
    let palette = style::Palette::detect();
    let mut drawn = None;
    let mut dirty = true;
    loop {
        dirty |= desk.poll();
        dirty |= desk.activity.poll(&desk.page, &desk.history);
        let size = if keyboard {
            dimensions()?
        } else {
            (LINE_WIDTH, if desk.prompt() { 512 } else { 72 })
        };
        let prompt = desk.prompt();
        if dirty || drawn != Some(size) {
            if drawn != Some(size)
                && let Some(Overlay::Dialog(d)) = &mut desk.overlay
                && d.approval()
            {
                d.focus = 0;
            }

            if keyboard {
                let frame = desk.render(size, palette);
                if prompt {
                    tcflush(io::stdin(), QueueSelector::IFlush)?;
                }
                let mut out = io::stdout().lock();
                out.write_all(frame.as_bytes())?;
                out.flush()?;
            } else {
                let mut out = io::stdout().lock();
                if desk.overlay.is_none()
                    && let Some(page) = if desk.navigating {
                        desk.nav.as_ref()
                    } else {
                        Some(&desk.page)
                    }
                    && let Some(g) = &page.guest
                {
                    writeln!(out, "Frame {} {}", page.instance, g.generation())?;
                }
                for line in desk.layout(size).plain() {
                    if !line.is_empty() && line.trim() != "|" {
                        writeln!(out, "{line}")?;
                    }
                }
                out.flush()?;
            }
            drawn = Some(size);
            dirty = false;
        }
        let event = if keyboard {
            let Some(key) = byte(80)? else { continue };
            let event = decode(key, prompt)?;
            if !matches!(
                event,
                Event::Quit | Event::Back | Event::Host | Event::Answer(false)
            ) && (size != dimensions()? || !visible(size, prompt))
            {
                continue;
            }
            event
        } else {
            if desk.activity.playback.is_some() && input.buffer().is_empty() {
                use rustix::event::{PollFd, PollFlags, Timespec, poll};
                if poll(
                    &mut [PollFd::new(input.get_ref(), PollFlags::IN)],
                    Some(&Timespec {
                        tv_sec: 0,
                        tv_nsec: 50000000,
                    }),
                )? == 0
                {
                    continue;
                }
            }
            read(&mut input)?
        };
        if desk.poll() && !matches!(event, Event::Quit | Event::Host) {
            dirty = true;
            continue;
        }
        if let Some(Overlay::Dialog(d)) = &desk.overlay
            && d.approval()
            && matches!(event, Event::Answer(true))
            && !d.reviewed(size.1)
        {
            continue;
        }
        if !desk.handle(event) {
            if desk.text && !keyboard && desk.library.service.is_none() {
                println!(
                    "Simulation calls  list={} read={} write={} pending={}",
                    desk.library.lists,
                    desk.library.reads,
                    desk.library.writes,
                    desk.library.unknown.is_some()
                );
            }
            return Ok(());
        }
        dirty = true;
    }
}

fn dimensions() -> io::Result<(usize, usize)> {
    let size = tcgetwinsize(io::stdout())?;
    Ok((
        usize::from(size.ws_col).min(512),
        usize::from(size.ws_row).min(256),
    ))
}

fn visible((w, h): (usize, usize), prompt: bool) -> bool {
    w >= if prompt { 60 } else { 32 } && h >= 7
}

fn read(input: &mut impl BufRead) -> io::Result<Event> {
    let mut line = Vec::new();
    if input.take(4097).read_until(b'\n', &mut line)? == 0 {
        return Ok(Event::Quit);
    }
    if line.len() == 4097 {
        if !line.ends_with(b"\n") {
            input.skip_until(b'\n')?;
        }
        return Ok(Event::Invalid);
    }
    use Event::*;
    Ok(
        match std::str::from_utf8(&line)
            .unwrap_or("")
            .trim_end_matches(['\r', '\n'])
        {
            value if value.starts_with("change ") => value[7..]
                .split_once(' ')
                .and_then(|(id, text)| id.parse().ok().map(|id| Change(id, text.to_owned())))
                .unwrap_or(Invalid),
            value if value.starts_with("activate ") => value[9..].parse().map_or(Invalid, Activate),
            value if value.starts_with("button ") => {
                match value.split_whitespace().collect::<Vec<_>>().as_slice() {
                    ["button", instance, gen_id, id] => {
                        match (instance.parse(), gen_id.parse(), id.parse()) {
                            (Ok(i), Ok(g), Ok(n)) => FrameButton(i, g, n),
                            _ => Invalid,
                        }
                    }
                    _ => Invalid,
                }
            }
            "open-with" => OpenWith,
            "stop" => StopPlayback,
            event @ ("disconnect" | "reconnect" | "expire") => Provider(event.into()),
            "redraw" => Redraw,
            "host" => Host,
            "nav" => Navigation,
            "next" | "tab" => Next,
            "previous" => Previous,
            "enter" => Enter,
            "back" => Back,
            "yes" => Answer(true),
            "no" => Answer(false),
            "quit" => Quit,
            _ => Invalid,
        },
    )
}

fn decode(key: u8, prompt: bool) -> io::Result<Event> {
    use Event::*;
    Ok(match key {
        3 | 4 => Quit,
        b'\t' => Next,
        b'\r' | b'\n' => Enter,
        b'y' if prompt => Answer(true),
        b'n' if prompt => Answer(false),
        8 | 127 => Erase,
        32..=126 => Text(char::from(key).to_string()),
        27 => match sequence()?.as_slice() {
            [] => Back,
            b"A" | b"Z" => Previous,
            b"B" => Next,
            b"Q" | b"12~" => Navigation,
            b"17~" => StopPlayback,
            b"21~" => Host,
            b"13~" | b"R" => OpenWith,
            _ => Invalid,
        },
        _ => Invalid,
    })
}

fn list(
    title: &str,
    rows: impl Iterator<Item = impl AsRef<str>>,
    focus: usize,
    active: bool,
    height: usize,
) -> Vec<String> {
    let mut result = vec![title.to_owned()];
    for (i, row) in rows
        .enumerate()
        .skip((focus + 2).saturating_sub(height))
        .take(height - 1)
    {
        let marker = if active && i == focus { ">" } else { " " };
        result.push(format!("{marker} {}", row.as_ref()));
    }
    result
}

impl Page {
    fn lines(&self, focused: bool, height: usize) -> Vec<String> {
        list(self.release, self.rows.iter(), self.focus, focused, height)
    }
}

// Both presentations start from the same viewport, including the exact rows
// counted by Dialog::reviewed. Guest text is always plain, single-cell data.
struct Layout {
    mode: &'static str,
    context: String,
    release: &'static str,
    navigation: Vec<String>,
    page: Vec<String>,
    hints: &'static str,
    status: Option<String>,
}

fn printable(text: &str, width: usize) -> String {
    text.chars()
        .take(width)
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else {
                '?'
            }
        })
        .collect()
}

impl Layout {
    fn plain(self) -> Vec<String> {
        let mut lines = vec![format!(
            "TN {}  {}  {}  F10 Host",
            self.mode, self.context, self.release
        )];
        if self.navigation.is_empty() {
            lines.extend(self.page);
        } else {
            for i in 0..self.navigation.len().max(self.page.len()) {
                let l = self.navigation.get(i).map_or("", String::as_str);
                let r = self.page.get(i).map_or("", String::as_str);
                lines.push(format!("{l:<NAV$.NAV$} | {r}").trim_end().into());
            }
        }
        lines.push(self.status.unwrap_or_else(|| self.hints.into()));
        lines
            .iter()
            .map(|line| printable(line, LINE_WIDTH))
            .collect()
    }
}

impl Desktop {
    fn prompt(&self) -> bool {
        matches!(self.overlay, Some(Overlay::Overview { .. }))
            || matches!(&self.overlay,Some(Overlay::Dialog(d)) if d.approval())
    }

    fn layout(&self, (width, height): (usize, usize)) -> Layout {
        let h = height - 2;
        let subject = PERSONAS[self.context.persona];
        let place = PLACES[self.context.place];
        let mode = if self.library.service.is_some() {
            "Local IDS"
        } else {
            "Simulation"
        };
        let mut lines = Vec::new();
        let mut navigation = Vec::new();
        let mut footer = "F2 Navigation  Tab Focus  Enter Select  Esc Back  F10 Host";
        match self.overlay {
            Some(Overlay::Dialog(ref d)) => {
                if d.approval() {
                    lines.push(d.title.clone());
                    lines.extend(d.rows.iter().skip(d.focus).take(h - 1).cloned());
                } else {
                    lines.extend(list(&d.title, d.rows.iter(), d.focus, true, h));
                }
                footer = if d.approval() && !d.reviewed(height) {
                    "Down Review more  Esc Cancel"
                } else if d.approval() {
                    "y Allow once  n Deny  Esc Cancel"
                } else {
                    "Tab Focus  Enter Select  Esc Back"
                };
            }
            Some(Overlay::Menu(menu, focus)) => {
                lines.extend(list(menu.title(), menu.entries().iter(), focus, true, h));
                footer = "Tab Focus  Enter Select  Esc Back  Ctrl-D Exit";
            }
            Some(Overlay::Overview { instance }) => {
                lines.push("Host approval".into());
                if let Some(nav) = &self.nav
                    && nav.instance == instance
                {
                    lines.push(format!("{} / {subject} / {place}", nav.release));
                    lines.push("Read library overview once?".into());
                } else {
                    lines.push(format!("Viewer / {subject} / {place}"));
                    lines.push(format!("Read {} once?", self.page.rows[self.page.focus]));
                }
                footer = "y Allow once  n Deny  Esc Cancel";
            }
            None => {
                if let Some(nav) = &self.nav
                    && !self.collapsed
                    && (width >= SPLIT || self.navigating)
                {
                    navigation = nav.lines(self.navigating, h);
                }
                if navigation.is_empty() || width >= SPLIT {
                    lines = self.page.lines(!self.navigating, h);
                }
            }
        }
        let status = if self.overlay.is_none() {
            self.activity
                .controls()
                .or_else(|| (!self.notice.is_empty()).then(|| self.notice.into()))
        } else {
            None
        };
        Layout {
            mode,
            context: format!("{place} / {subject}"),
            release: self.page.release,
            navigation,
            page: lines,
            hints: footer,
            status,
        }
    }
}
