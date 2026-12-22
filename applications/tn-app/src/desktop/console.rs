use super::activity::Transport;
use super::{Desktop, Event, Home, Overlay, PLACES, Page};
use crate::terminal::{Terminal, byte, sequence};

use rustix::termios::{QueueSelector, tcflush, tcgetwinsize};
use std::{
    ffi::OsString,
    io::{self, BufRead, Read, Write},
};

mod style;

pub const USAGE: &str = "tn-app [--network NAME [--different | --guest LINK] [--private-link LINK | --community DESK] [--offline] [--supplier ID] [--quota BYTES] | --demo] [--import FILE] [--export NEW_FILE] [--shortcut APP] [--packages DIR] [--profile DIR] [--film PATH SECONDS ...] [--library [--test-provider] [--lose-reply]] [--home NAME|none|failed] [--line|--tui]";
const SPLIT: usize = 72;
const NAV: usize = 22;
const LINE_WIDTH: usize = 120;

pub fn run(args: impl Iterator<Item = OsString>, tty: bool) -> io::Result<()> {
    let mut packages = None;
    let mut profile_path = None;
    let mut network: Option<String> = None;
    let mut different = false;
    let mut files = super::files::Options::default();
    let mut demo = false;
    let mut shortcuts = Vec::new();
    let mut library = false;
    let mut films = vec![];
    let mut screenings: Option<std::path::PathBuf> = None;
    let mut live = None;
    let mut export = None;
    let mut import = None;
    let mut jobs = false;
    let mut lose_reply = false;
    let mut home = None;
    let mut keyboard = tty;
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--profile") => {
                profile_path = Some(std::path::PathBuf::from(
                    args.next().ok_or_else(|| io::Error::other(USAGE))?,
                ))
            }
            Some("--demo") => demo = true,
            Some("--import") => {
                import = Some(args.next().ok_or_else(|| io::Error::other(USAGE))?.into())
            }
            Some("--different") => different = true,
            Some("--offline") => files.offline = true,
            Some("--community") if files.community.is_none() => {
                files.community = Some(
                    args.next()
                        .and_then(|s| s.to_str()?.parse().ok())
                        .ok_or_else(|| io::Error::other(USAGE))?,
                )
            }
            Some("--private-link") if files.private_link.is_none() => {
                files.private_link =
                    Some(args.next().ok_or_else(|| io::Error::other(USAGE))?.into())
            }
            Some("--guest") => {
                files.guest = Some(args.next().ok_or_else(|| io::Error::other(USAGE))?.into())
            }
            Some("--supplier") => files.suppliers.push(
                args.next()
                    .and_then(|s| s.to_str()?.parse().ok())
                    .ok_or_else(|| io::Error::other(USAGE))?,
            ),
            Some("--quota") => {
                files.quota = Some(
                    args.next()
                        .and_then(|s| s.to_str()?.parse().ok())
                        .ok_or_else(|| io::Error::other(USAGE))?,
                )
            }
            Some("--shortcut") => shortcuts.push(
                args.next()
                    .and_then(|s| s.into_string().ok())
                    .ok_or_else(|| io::Error::other(USAGE))?,
            ),
            Some("--network") => {
                network = Some(
                    args.next()
                        .and_then(|s| s.into_string().ok())
                        .ok_or_else(|| io::Error::other(USAGE))?,
                )
            }
            Some("--export") if export.is_none() => {
                export = Some(std::path::PathBuf::from(
                    args.next().ok_or_else(|| io::Error::other(USAGE))?,
                ));
            }
            Some("--screening-service")
                if option_env!("TN_SCREEN_SHA256").is_some() && live.is_none() =>
            {
                live = Some(std::path::PathBuf::from(
                    args.next().ok_or_else(|| io::Error::other(USAGE))?,
                ));
            }
            Some("--screenings")
                if option_env!("TN_SOURCE_SHA256").is_some() && screenings.is_none() =>
            {
                screenings = Some(args.next().ok_or_else(|| io::Error::other(USAGE))?.into());
            }
            Some("--film") if films.len() < 9 => {
                let path = args.next().ok_or_else(|| io::Error::other(USAGE))?;
                let seconds = args
                    .next()
                    .and_then(|s| s.to_str()?.parse().ok())
                    .filter(|i| (1..=40).contains(i))
                    .ok_or_else(|| io::Error::other(USAGE))?;
                films.push(crate::media::Entry::local(
                    path.into(),
                    seconds,
                    films.len() + 1,
                )?);
            }
            Some("--test-provider") => jobs = true,
            Some("--library") => library = true,
            Some("--lose-reply") => lose_reply = true,
            Some("--packages") => {
                packages = Some(args.next().ok_or_else(|| io::Error::other(USAGE))?.into())
            }
            Some("--line") => keyboard = false,
            Some("--tui") if tty => keyboard = true,
            Some("--home") => {
                home = Some(
                    args.next()
                        .and_then(|s| s.into_string().ok())
                        .ok_or_else(|| io::Error::other(USAGE))?,
                );
            }
            _ => return Err(io::Error::other(USAGE)),
        }
    }
    if files.community.is_some()
        && (files.private_link.is_some()
            || network.is_none()
            || files.guest.is_some()
            || files.offline)
    {
        return Err(io::Error::other(USAGE));
    }
    if files.private_link.is_some() && (network.is_none() || files.guest.is_some() || files.offline)
    {
        return Err(io::Error::other(USAGE));
    }
    if (import.is_some() || export.is_some()) && (demo || files.guest.is_some()) {
        return Err(io::Error::other(USAGE));
    }
    if demo && (jobs || !films.is_empty()) && (!library || packages.is_none())
        || screenings.is_some() && (!films.is_empty() || demo)
        || live.is_some()
            && (screenings.is_some()
                || !films.is_empty()
                || demo
                || network.is_some()
                || files.offline)
    {
        return Err(io::Error::other(USAGE));
    }
    if demo
        && (network.is_some()
            || different
            || !shortcuts.is_empty()
            || files.offline
            || files.guest.is_some()
            || files.quota.is_some()
            || !files.suppliers.is_empty())
        || !demo && (library || jobs || lose_reply || home.as_deref() == Some("failed"))
    {
        return Err(io::Error::other(USAGE));
    }
    let mut pins = vec![];
    let (profile, work) = if demo {
        (
            profile_path
                .map(super::Profile::open)
                .transpose()?
                .unwrap_or_default(),
            None,
        )
    } else {
        let base = std::env::var_os("TN_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".tn")));
        let path = match profile_path.as_ref() {
            Some(path) => path.clone(),
            None => base
                .as_ref()
                .ok_or_else(|| io::Error::other("Set TN_HOME or --profile"))?
                .join("app-host/desktop"),
        };
        if network.is_some() && base.is_none() {
            return Err(io::Error::other("Set TN_HOME or HOME"));
        }
        let base = base.unwrap_or_else(|| path.clone());
        let profile = super::Profile::open(path.clone())?;
        let work = super::work::Work::open(&path, &base, network.as_deref(), different, files)
            .map_err(io::Error::other)?;

        if packages.is_none() {
            packages = Some(std::env::current_exe()?.with_file_name("packages"));
        }
        let installed = super::sandbox::discover(packages.as_deref().unwrap());
        for name in shortcuts {
            let app = installed
                .iter()
                .find(|a| a.pin.app == name && a.kind != super::Kind::Home)
                .ok_or_else(|| io::Error::other("Unknown shortcut"))?;
            pins.push(app.pin.clone());
        }
        if pins.len() > 32 {
            return Err(io::Error::other("Too many shortcuts"));
        }
        (profile, Some(work))
    };
    let mut terminal = keyboard.then(Terminal::enter).transpose()?;
    let home = if home.is_none()
        && let Some(saved) = profile.home()
    {
        saved
    } else {
        Home::initial(packages.as_deref(), home.as_deref())
    };
    let mut desk = Desktop::installed(home, packages, work, pins);
    if desk
        .library
        .work
        .as_ref()
        .and_then(|w| w.notes.as_ref())
        .is_some_and(|n| n.pending())
    {
        desk.notice = "Unresolved write. F10 to reconcile save";
    }
    desk.export = export;
    desk.import = import;
    desk.profile = profile;
    desk.activity.films = match screenings {
        Some(path) => crate::media::catalog(path)?,
        None => films,
    };
    desk.activity.screening = live
        .map(crate::media::screening::Service::open)
        .transpose()?;
    desk.activity.provider = jobs.then(Default::default);
    desk.library.lose_reply = lose_reply;
    desk.text |= library && desk.packages.is_some();
    let stdin = std::fs::File::from(rustix::io::dup(io::stdin())?);
    let mut input = io::BufReader::with_capacity(1, stdin);
    let palette = style::Palette::detect();
    let mut drawn = None;
    let mut dirty = true;
    let mut wait = false;
    loop {
        dirty |= desk.poll();
        dirty |= desk.poll_playback();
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
        if wait && desk.activity.running() {
            std::thread::sleep(std::time::Duration::from_millis(20));
            continue;
        }
        wait = false;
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
        if matches!(event, Event::Wait) {
            wait = true;
            continue;
        }
        if !desk.handle(event) {
            if desk.text && !keyboard && desk.library.work.is_none() {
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
        if let Some((instance, request)) = desk.file_request.take() {
            // Host-only selection and consent run in normal terminal mode.
            drop(terminal.take());
            desk.run_file_request(instance, request, keyboard);
            if keyboard {
                terminal = Some(Terminal::enter()?);
                drawn = None;
            }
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
            "stop" => Playback(Transport::Stop),
            "wait" => Wait,
            "pause" => Playback(Transport::Pause),
            "resume" => Playback(Transport::Resume),
            value if value.starts_with("seek ") => value[5..]
                .parse()
                .map_or(Invalid, |s| Playback(Transport::Seek(s))),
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
            b"17~" => Playback(Transport::Stop),
            b"18~" => Playback(Transport::Toggle),
            b"19~" => Playback(Transport::Skip(-2)),
            b"20~" => Playback(Transport::Skip(2)),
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
        list(&self.release, self.rows.iter(), self.focus, focused, height)
    }
}

// Both presentations start from the same viewport, including the exact rows
// counted by Dialog::reviewed. Guest text is always plain, single-cell data.
struct Layout {
    mode: &'static str,
    context: String,
    release: String,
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
        let (place, subject) = self.labels();
        let mode = if let Some(work) = &self.library.work {
            if work.files.as_ref().is_some_and(|f| f.options.offline) {
                "Offline"
            } else if work.files.is_some() {
                "Personal"
            } else {
                "Private"
            }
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
                lines.extend(list(
                    menu.title(),
                    menu.entries(self).iter(),
                    focus,
                    true,
                    h,
                ));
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
                .controls(subject)
                .or_else(|| (!self.notice.is_empty()).then(|| self.notice.into()))
        } else {
            None
        };
        Layout {
            mode,
            context: format!("{place} / {subject}"),
            release: self.page.release.clone(),
            navigation,
            page: lines,
            hints: footer,
            status,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_input_consumes_a_whole_line_and_eof_quits() {
        let mut bytes = b"activate 2 extra\n\xff\n".to_vec();
        bytes.extend([b' '; 4097]);
        bytes.extend(b"yes\nactivate 2\n");
        let mut lines = &bytes[..];
        for _ in 0..3 {
            assert!(matches!(read(&mut lines).unwrap(), Event::Invalid));
        }
        assert!(matches!(read(&mut lines).unwrap(), Event::Activate(2)));
        assert!(matches!(read(&mut lines).unwrap(), Event::Quit));
    }
}
