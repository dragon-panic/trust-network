use super::activity::Transport;
use super::{Desktop, Event, Home, Overlay, PLACES};
use crate::terminal::{Terminal, byte, sequence};

use rustix::termios::{QueueSelector, tcflush, tcgetwinsize};
use std::{
    ffi::OsString,
    io::{self, BufRead, Read, Write},
};

mod style;
mod turn;
pub(super) mod window;
pub(super) use turn::ThemeAction;
use turn::{Interaction, Response};

pub const USAGE: &str = "tn-app [--network NAME [--different | --guest LINK] [--private-link LINK | --community DESK] [--offline] [--supplier ID] [--quota BYTES] | --demo] [--import FILE] [--export NEW_FILE] [--shortcut APP] [--packages DIR] [--profile DIR] [--film PATH SECONDS ...] [--library [--test-provider] [--lose-reply]] [--home NAME|none|failed] [--no-activity | --activity-report NEW_FILE] [--theme journal|compact|reset|FILE] [--line|--tui|--gui]";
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
    let mut observe = true;
    let mut activity_report = None;
    let mut home = None;
    let mut keyboard = tty;
    let mut graphical = None;
    let mut theme = None;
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
            Some("--no-activity") if activity_report.is_none() => observe = false,
            Some("--activity-report") if observe && activity_report.is_none() => {
                let path = args.next().ok_or_else(|| io::Error::other(USAGE))?;
                activity_report = Some(std::path::absolute(path)?);
            }
            Some("--packages") => {
                packages = Some(args.next().ok_or_else(|| io::Error::other(USAGE))?.into())
            }
            Some("--line") if graphical.is_none() => keyboard = false,
            Some("--tui") if tty && graphical.is_none() => keyboard = true,
            Some("--gui") if graphical.is_none() => graphical = Some(true),
            #[cfg(feature = "test-interrupt")]
            Some("--view-stream") if graphical.is_none() => graphical = Some(false),
            Some("--theme") if theme.is_none() => {
                theme = Some(args.next().ok_or_else(|| io::Error::other(USAGE))?)
            }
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
    let mut network_home = std::path::PathBuf::new();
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
            if let Some(tool) = super::App::review(&name) {
                if !pins.iter().any(|(a, _)| a == &tool) {
                    pins.push((tool, vec![]));
                }
                continue;
            }
            let app = installed
                .iter()
                .find(|a| a.pin.app == name && a.kind != super::Kind::Home)
                .ok_or_else(|| io::Error::other("Unknown shortcut"))?;
            let target = if app.kind == super::Kind::Resources {
                super::App::Resources
            } else {
                super::App::Installed(app.pin.clone())
            };
            if !pins.iter().any(|(pin, _)| pin == &target) {
                pins.push((target, app.declaration.features.clone()));
            }
        }
        if pins.len() > 32 {
            return Err(io::Error::other("Too many shortcuts"));
        }
        network_home = base;
        (profile, Some(work))
    };
    keyboard &= graphical.is_none();
    let mut terminal = keyboard.then(Terminal::enter).transpose()?;
    let home = if home.is_none()
        && let Some(saved) = profile.home()
    {
        saved
    } else {
        Home::initial(packages.as_deref(), home.as_deref())
    };
    let networks = super::networks::Networks::new(network_home, pins);
    let mut activity = super::activity::Activity::default();
    activity.films = match screenings {
        Some(path) => crate::media::catalog(path)?,
        None => films,
    };
    activity.screening = live
        .map(crate::media::screening::Service::open)
        .transpose()?;
    activity.provider = jobs.then(Default::default);
    let mut desk = Desktop::installed(home, packages, work, networks, activity, 1);
    desk.configure_session(observe);
    desk.export = export;
    desk.import = import;
    desk.themes = super::theme::Preferences::open(profile.directory());
    if let Some(choice) = theme {
        use super::theme::Theme;
        match choice.to_str() {
            Some("journal") => desk.themes.preview(Theme::journal()),
            Some("compact") => desk.themes.preview(Theme::compact()),
            Some("reset") => desk.themes.reset()?,
            _ => desk
                .themes
                .preview(Theme::load(std::path::Path::new(&choice))?),
        }
    }
    desk.profile = profile;
    desk.library.lose_reply = lose_reply;
    desk.text |= library && desk.packages.is_some();
    if let Some(launch) = graphical {
        desk.graphical = true;
        window::run(&mut desk, launch)?;
        finish(&desk, activity_report.as_deref());
        return Ok(());
    }
    let stdin = std::fs::File::from(rustix::io::dup(io::stdin())?);
    let mut input = io::BufReader::with_capacity(1, stdin);
    let palette = style::Palette::detect();
    let mut drawn = None;
    let mut dirty = true;
    let mut wait = false;
    let mut interaction = Interaction::default();
    let mut ticket = 0;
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
                let publishing = desk.active_controls().is_some_and(|controls| {
                    desk.page.focus == 3 && super::publications::Gesture::shown(controls)
                });
                if prompt || publishing {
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
                for line in desk.layout(size, true).plain() {
                    if !line.is_empty() && line.trim() != "|" {
                        writeln!(out, "{line}")?;
                    }
                }
                out.flush()?;
            }
            ticket = interaction.show(&desk, size);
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
            let event = match key {
                20 => Event::Theme(ThemeAction::Toggle),
                19 => Event::Theme(ThemeAction::Save),
                18 => Event::Theme(ThemeAction::Cancel),
                _ => decode(key, prompt)?,
            };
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
        dirty = true;
        match interaction.dispatch(&mut desk, ticket, event) {
            Response::Refresh => continue,
            Response::Wait => {
                wait = true;
                continue;
            }
            Response::Copied(value) => {
                if keyboard {
                    // OSC 52 writes only. No clipboard query or guest escape sequence.
                    let encoded = data_encoding::BASE64.encode(value.as_bytes());
                    let mut out = io::stdout().lock();
                    write!(out, "\x1b]52;c;{encoded}\x07")?;
                    out.flush()?;
                } else {
                    println!("Copied {value}");
                }
                continue;
            }
            Response::Continue => (),
            Response::Quit => {
                finish(&desk, activity_report.as_deref());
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
    }
}

fn finish(desk: &Desktop, activity_report: Option<&std::path::Path>) {
    if let (Some(path), Some(capture)) = (activity_report, &desk.library.capture)
        && capture
            .snapshot()
            .encode()
            .and_then(|bytes| crate::storage::atomic(path, &bytes, false))
            .is_err()
    {
        eprintln!("Activity report unavailable. Coverage is incomplete.");
    }
    #[cfg(feature = "test-interrupt")]
    super::observe::trial(&desk.library.capture);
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
            value if value.starts_with("copy ") => {
                value[5..].parse().map_or(Invalid, |id| Copy(Some(id)))
            }
            "paste-address" => PasteAddress,
            "theme" => Theme(ThemeAction::Toggle),
            "theme-save" => Theme(ThemeAction::Save),
            "theme-cancel" => Theme(ThemeAction::Cancel),
            "theme-reset" => Theme(ThemeAction::Reset),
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
            "networks" => Networks,
            "organize" => Organize,
            "nav" => Navigation,
            "next" | "tab" => Next,
            "previous" => Previous,
            "enter" => Enter,
            "back" => Back,
            "session" => Rule(super::rules::Answer::Session),
            "remember" => Rule(super::rules::Answer::Remember),
            "block" => Rule(super::rules::Answer::Block),
            "block-provider" => Rule(super::rules::Answer::Provider),
            "block-app" => Rule(super::rules::Answer::Application),
            "yes" => Answer(true),
            "no" => Answer(false),
            "quit" => Quit,
            _ => Invalid,
        },
    )
}

// Consume a whole bracketed paste as one text edit. A pasted URI can
// contain every approval hotkey. None of those bytes are decisions.
fn paste(prompt: bool, mut next: impl FnMut() -> io::Result<Option<u8>>) -> io::Result<Event> {
    const END: &[u8] = b"\x1b[201~";
    let mut input = Vec::new();
    while !input.ends_with(END) {
        if input.len() >= 4096 + END.len() {
            return Err(io::Error::other("paste too large"));
        }
        input.push(next()?.ok_or_else(|| io::Error::other("incomplete paste"))?);
    }
    input.truncate(input.len() - END.len());
    let Ok(text) = String::from_utf8(input) else {
        return Ok(Event::Invalid);
    };
    if prompt
        || text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r'))
    {
        return Ok(Event::Invalid);
    }
    // Terminals send CR, LF or CRLF. Only multiline fields accept newlines.
    Ok(Event::Text(text.replace("\r\n", "\n").replace('\r', "\n")))
}

fn typed(first: u8, mut next: impl FnMut() -> io::Result<Option<u8>>) -> io::Result<Event> {
    let len = match first {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return Ok(Event::Invalid),
    };
    let mut bytes = [first; 4];
    for rest in &mut bytes[1..len] {
        let Some(b @ 0x80..=0xbf) = next()? else {
            return Ok(Event::Invalid);
        };
        *rest = b;
    }
    Ok(match std::str::from_utf8(&bytes[..len]) {
        Ok(s) if !s.contains(char::is_control) => Event::Text(s.to_owned()),
        _ => Event::Invalid,
    })
}

fn decode(key: u8, prompt: bool) -> io::Result<Event> {
    use Event::*;
    Ok(match key {
        3 | 4 => Quit,
        14 if !prompt => Networks,
        5 if !prompt => Organize,
        15 => Host, // Ctrl-O for terminals that reserve F10.
        b'\t' => Next,
        b'\r' | b'\n' => Enter,
        b's' if prompt => Rule(super::rules::Answer::Session),
        b'r' if prompt => Rule(super::rules::Answer::Remember),
        b'b' if prompt => Rule(super::rules::Answer::Block),
        b'p' if prompt => Rule(super::rules::Answer::Provider),
        b'x' if prompt => Rule(super::rules::Answer::Application),
        b'y' if prompt => Answer(true),
        b'n' if prompt => Answer(false),
        8 | 127 => Erase,
        21 if !prompt => Clear,
        25 if !prompt => Copy(None),
        22 if !prompt => PasteAddress,
        32..=126 => Text(char::from(key).to_string()),
        128.. if !prompt => typed(key, || byte(500))?,
        27 => match sequence()?.as_slice() {
            b"200~" => paste(prompt, || byte(500))?,
            b"5~" if !prompt => Scroll(false),
            b"6~" if !prompt => Scroll(true),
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
    title: Option<&str>,
    rows: impl Iterator<Item = impl AsRef<str>>,
    focus: usize,
    active: bool,
    height: usize,
) -> Vec<String> {
    let mut result: Vec<_> = title.into_iter().map(str::to_owned).collect();
    let visible = height - result.len();
    for (i, row) in rows
        .enumerate()
        .skip((focus + 1).saturating_sub(visible))
        .take(visible)
    {
        let marker = if active && i == focus { ">" } else { " " };
        result.push(format!("{marker} {}", row.as_ref()));
    }
    result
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

fn single_cell(c: char) -> bool {
    // Even Latin-1 includes ambiguous widths (e.g. é). Admit only letters
    // with neutral East Asian Width so a CJK terminal cannot wrap the row.
    c.is_ascii_graphic() || c == ' ' || "ÀÁÂÃÄÅÇÈÉÊËÌÍÎÏÑÒÓÔÕÖÙÚÛÜÝâãäåçëîïñôõöûýÿ".contains(c)
}

fn printable(text: &str, width: usize) -> String {
    text.chars()
        .take(width)
        .map(|c| if single_cell(c) { c } else { '?' })
        .collect()
}

// Keep editing the original UTF-8. Show a visible escape for guest data
// whose width or direction we cannot predict, including terminal controls.
fn guest_text(line: &str) -> String {
    let mut out = String::new();
    for c in line.chars() {
        if single_cell(c) {
            out.push(c);
        } else {
            out.extend(c.escape_unicode());
        }
    }
    out
}

pub(super) fn guest_rows(text: &str, width: usize) -> Vec<String> {
    let mut rows = Vec::new();
    for line in text.split('\n') {
        let mut row = String::new();
        for (i, c) in guest_text(line).chars().enumerate() {
            if i > 0 && i % width == 0 {
                rows.push(std::mem::take(&mut row));
            }
            row.push(c);
        }
        rows.push(row);
    }
    rows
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
    fn active_controls(&self) -> Option<&[app_runtime::Control]> {
        if self.overlay.is_some() || self.navigating || self.networks.focus.is_some() {
            return None;
        }
        Some(self.page.guest.as_ref()?.controls())
    }

    fn address(&self, id: Option<u32>) -> Option<&str> {
        let controls = self.active_controls()?;
        let control = match id {
            Some(id) => controls.iter().find(|c| c.id() == Some(id))?,
            None => controls.get(self.page.focus)?,
        };
        match control {
            app_runtime::Control::Address(f) => Some(&f.value),
            _ => None,
        }
    }

    fn permission_list(
        &self,
        section: super::review::Section,
        width: usize,
        h: usize,
    ) -> Vec<String> {
        let home = section == super::review::Section::Home;
        let buttons = section.actions(self).iter().map(|action| {
            let label = format!("[ {} ]", action.label());
            if home && width >= 80 {
                format!("{label:<24}{}", action.hint(self))
            } else {
                label
            }
        });
        let mut lines = list(
            Some(section.title()),
            buttons,
            self.page.focus,
            !self.navigating,
            h,
        );
        // Keep decorations out of the focus order and drop them before
        // allowing a heading to push a selectable row out of the viewport.
        if home && lines.len() + 2 <= h {
            lines.insert(3, "Review this session".into());
            if lines.len() + 1 < h {
                lines.insert(3, String::new());
            }
            lines.insert(1, "On this device".into());
        }
        lines
    }

    fn prompt(&self) -> bool {
        matches!(self.overlay, Some(Overlay::Overview { .. }))
            || matches!(&self.overlay,Some(Overlay::Dialog(d)) if d.approval())
    }

    fn layout(&self, (width, height): (usize, usize), transcript: bool) -> Layout {
        let h = height - 2;
        let (place, subject) = self.labels();
        let mode = if let Some(work) = &self.library.work {
            if work.files.as_ref().is_some_and(|f| f.options.offline) {
                "Offline"
            } else if work.files.is_some() {
                "Network"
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
                    lines.extend(list(Some(&d.title), d.rows.iter(), d.focus, true, h));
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
                    Some(menu.title()),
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
                    if let Some(work) = &self.library.work {
                        navigation = self.networks.rows(work, (h / 3).max(1));
                        navigation.push(format!("In {place}"));
                    }
                    let active = self.navigating && self.networks.focus.is_none();
                    let room = h - navigation.len();
                    let mut actions = list(None, nav.rows.iter(), nav.focus, active, room);
                    if self.library.work.is_some() {
                        // Home may omit the current app or scroll its shortcut
                        // out of view. Keep the host's indication visible.
                        let app = &self.page.release;
                        let open = actions.iter_mut().find(|line| {
                            let name = &line[2..];
                            name.strip_prefix("Go to ").unwrap_or(name) == app
                        });
                        if let Some(line) = open {
                            line.insert_str(2, "* ");
                        } else if (self.page.guest.is_some() || super::App::review(app).is_some())
                            && room > 1
                        {
                            navigation.push(format!("  * {app}"));
                            actions = list(None, nav.rows.iter(), nav.focus, active, room - 1);
                        }
                    }
                    // A section label has no control ID and cannot take focus.
                    // Keep the keyboard and the two Home guests on the same IDs.
                    if self.library.work.is_some() && actions.len() + navigation.len() < h {
                        let mut reviews = actions.iter().enumerate().filter_map(|(i, row)| {
                            let label = row[2..].trim_start_matches("* ");
                            super::App::review(label.strip_prefix("Go to ").unwrap_or(label))
                                .map(|_| i)
                        });
                        if let (Some(i), Some(j)) = (reviews.next(), reviews.next())
                            && j == i + 1
                        {
                            // Sidebar adds Library overview after the shortcuts.
                            // Keep it visibly separate when there is room.
                            if j + 1 < actions.len() && actions.len() + navigation.len() + 1 < h {
                                actions.insert(j + 1, String::new());
                            }
                            actions.insert(i, "Review".into());
                        }
                    }
                    navigation.extend(actions);
                }
                if navigation.is_empty() || width >= SPLIT {
                    if let Some(section) = self.page.permissions {
                        lines = self.permission_list(section, width, h);
                    } else if let Some(guest) = &self.page.guest
                        && transcript
                    {
                        lines.push(self.page.release.clone());
                        let room = width - if navigation.is_empty() { 2 } else { NAV + 5 };
                        for (i, control) in guest.controls().iter().enumerate() {
                            let row = super::sandbox::display(control);
                            let mut marker = if i == self.page.focus && !self.navigating {
                                ">"
                            } else {
                                " "
                            };
                            for line in guest_rows(&row, room) {
                                lines.push(format!("{marker} {line}"));
                                marker = " ";
                            }
                        }
                    } else {
                        lines = list(
                            Some(&self.page.release),
                            self.page.rows.iter(),
                            self.page.focus,
                            !self.navigating,
                            h,
                        );
                    }
                }
            }
        }
        let status = if self.overlay.is_none()
            && let Some(name) = self.networks.selection()
        {
            Some(if name.len() + 3 > width {
                "Widen window to see network".into()
            } else if name == "Personal" {
                "Personal   Local drafts only   Enter selects   Esc cancels".into()
            } else if name == place {
                format!("{name}   Active network   Esc cancels")
            } else {
                format!("{name}   Enter switches network and closes apps   Esc cancels")
            })
        } else if self.overlay.is_none() {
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
    fn typed_utf8_is_one_edit_and_paste_cannot_inject_keys() {
        for c in ['é', '月', '🌹'] {
            let encoded = c.to_string();
            let mut bytes = encoded.bytes().chain(std::iter::once(b'y'));
            let edit = typed(bytes.next().unwrap(), || Ok(bytes.next())).unwrap();
            assert!(matches!(edit, Event::Text(s) if s == encoded));
            assert_eq!(bytes.next(), Some(b'y'));
        }
        for invalid in [&b"\xc2\x9b"[..], b"\xe0\x80\x80", b"\xf4\xbf", b"\xff"] {
            let mut bytes = invalid.iter().copied();
            let edit = typed(bytes.next().unwrap(), || Ok(bytes.next())).unwrap();
            assert!(matches!(edit, Event::Invalid));
        }
        let mut keys = "Café\r\n月\r🌹\x1b[201~".bytes();
        let pasted = paste(false, || Ok(keys.next())).unwrap();
        assert!(matches!(pasted, Event::Text(s) if s == "Café\n月\n🌹"));
        for input in [&b"\xff"[..], b"\xc2\x9b", b"\x1b[2Jy", b"\x04", b"\t"] {
            let mut keys = input.iter().copied().chain(b"\x1b[201~n".iter().copied());
            let edit = paste(false, || Ok(keys.next())).unwrap();
            assert!(matches!(edit, Event::Invalid));
            assert_eq!(keys.next(), Some(b'n'));
        }
    }

    #[test]
    fn guest_rows_wrap_after_escaping_unsafe_scalars() {
        let rows = guest_rows("ÉÉÉÉñ\n\né🌹\u{301}\u{2066}\x1b]52;", 4);
        assert_eq!(rows[..3], ["ÉÉÉÉ", "ñ", ""]);
        assert_eq!(
            rows[3..].concat(),
            r"\u{e9}\u{1f339}\u{301}\u{2066}\u{1b}]52;"
        );
        assert!(rows.iter().all(|s| s.chars().count() <= 4));
    }

    #[test]
    fn a_pasted_address_cannot_answer_an_approval() {
        for prompt in [true, false] {
            let mut keys = b"ids://yes/remember\x1b[201~n".iter().copied();
            let event = paste(prompt, || Ok(keys.next())).unwrap();
            if prompt {
                assert!(matches!(event, Event::Invalid));
            } else {
                assert!(matches!(event, Event::Text(s) if s == "ids://yes/remember"));
            }
            assert_eq!(keys.next(), Some(b'n'));
        }
    }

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
