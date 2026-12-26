use super::activity::Transport;
use super::{App, Desktop, Event, Home, Overlay, PLACES};
use crate::terminal::{Terminal, byte, sequence};
use app_runtime::{Binding, Control, PublicPost};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use rustix::termios::{QueueSelector, tcflush, tcgetwinsize};
use std::{
    ffi::OsString,
    io::{self, BufRead, Read, Write},
};

mod a2ui;
mod rendering;
pub(super) use rendering::Rendering;
#[cfg(feature = "test-interrupt")]
pub(super) mod exchange;
pub(super) use a2ui::Imported;
pub use a2ui::USAGE as A2UI_USAGE;
mod style;
mod surface;
mod turn;
pub(super) mod window;
pub(super) use turn::ThemeAction;
use turn::{Interaction, Response};

pub const USAGE: &str = "tn-app [--open-release ADDRESS] [--network NAME [--different | --guest LINK] [--private-link LINK | --community DESK] [--offline] [--supplier ID] [--quota BYTES] | --demo] [--import FILE] [--export NEW_FILE] [--channel-attachment PHOTO] [--shortcut APP] [--packages DIR] [--profile DIR] [--film PATH SECONDS ...] [--library [--test-provider] [--lose-reply]] [--home NAME|none|failed] [--no-activity | --activity-report NEW_FILE] [--language TAG[,TAG...]] [--region en-US|es-ES] [--theme journal|compact|reset|FILE] [--line|--tui|--gui]";
const SPLIT: usize = 72;
const NAV: usize = 22;
const LINE_WIDTH: usize = 120;

pub fn run(args: impl Iterator<Item = OsString>, tty: bool) -> io::Result<()> {
    let mut args = args.peekable();
    if args.next_if(|arg| arg == "a2ui").is_some() {
        return a2ui::run(args, tty);
    }
    let mut packages = None;
    let mut profile_path = None;
    let mut network: Option<String> = None;
    let mut different = false;
    let mut files = super::files::Options::default();
    let mut demo = false;
    let playground =
        cfg!(feature = "playground") && args.next_if(|a| a == "--playground").is_some();
    let mut command = None;
    let mut release_link = None;
    let mut shortcuts = Vec::new();
    let mut library = false;
    let mut films = vec![];
    let mut screenings: Option<std::path::PathBuf> = None;
    let mut live = None;
    let mut export = None;
    let mut channel_attachment = None;
    let mut import = None;
    let mut jobs = false;
    let mut lose_reply = false;
    let mut observe = true;
    let mut activity_report = None;
    let mut home = None;
    let mut keyboard = tty;
    let mut graphical = None;
    #[cfg(feature = "test-interrupt")]
    let mut exchange = false;
    let mut language = None;
    let mut region = None;
    let mut theme = None;
    while let Some(arg) = args.next() {
        if playground
            && !matches!(
                arg.to_str(),
                Some("--network" | "--supplier" | "--gui" | "--line" | "--tui" | "--view-stream")
            )
        {
            return Err(io::Error::other("Unsupported disposable desktop option"));
        }
        match arg.to_str() {
            Some("--profile") => {
                profile_path = Some(std::path::PathBuf::from(
                    args.next().ok_or_else(|| io::Error::other(USAGE))?,
                ))
            }
            Some("--demo") => demo = true,
            Some("--open-release") if release_link.is_none() => {
                release_link = Some(
                    args.next()
                        .and_then(|s| s.into_string().ok())
                        .ok_or_else(|| io::Error::other(USAGE))?,
                );
            }
            Some("--app-command") if !demo => {
                command = Some(
                    args.by_ref()
                        .map(|s| s.into_string().map_err(|_| io::Error::other(USAGE)))
                        .collect::<io::Result<Vec<_>>>()?,
                );
                home = Some("none".into());
                break;
            }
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
            Some("--channel-attachment") if channel_attachment.is_none() => {
                channel_attachment = Some(std::path::PathBuf::from(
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
            #[cfg(any(feature = "test-interrupt", feature = "lab-window"))]
            Some("--view-stream") if graphical.is_none() => graphical = Some(false),
            #[cfg(feature = "test-interrupt")]
            Some("--a2ui-stream") if graphical.is_none() => {
                exchange = true;
                graphical = Some(false);
            }
            Some("--language") if language.is_none() => {
                language = Some(
                    args.next()
                        .and_then(|s| s.into_string().ok())
                        .ok_or_else(|| io::Error::other(USAGE))?,
                );
            }
            Some("--region") if region.is_none() => {
                region = Some(
                    args.next()
                        .and_then(|s| s.into_string().ok())
                        .ok_or_else(|| io::Error::other(USAGE))?,
                );
            }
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
    if channel_attachment.is_some()
        && (demo || network.is_none() || files.guest.is_some() || files.offline)
    {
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
    if playground {
        // The trial installation, profile and fresh participant home must
        // belong to the same private launcher directory. Never use ~/.tn.
        let executable = std::env::current_exe()?;
        let root = executable
            .parent()
            .and_then(std::path::Path::parent)
            .ok_or_else(|| io::Error::other(USAGE))?;
        if !root
            .file_name()
            .is_some_and(|s| s.as_encoded_bytes().starts_with(b"tn-desk-"))
            || std::env::var_os("TN_HOME").as_deref() != Some(root.join("client").as_os_str())
            || std::env::var_os("TN_AGENT_SOCKET").is_some()
            || network.as_deref() != Some("home")
            || files.suppliers.len() != 1
        {
            return Err(io::Error::other("Run ./desktop for the disposable session"));
        }
        profile_path = Some(root.join("profile"));
        import = Some(root.join("photo"));
        export = Some(root.join("rendition"));
        films.push(crate::media::Entry::local(
            root.join("sample/film.webm"),
            4,
            1,
        )?);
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
        let mut installed = super::sandbox::discover(packages.as_deref().unwrap());
        if !shortcuts.is_empty()
            && work.has_installations()
            && let Ok(store) = work.installations()
        {
            installed.extend(store.available());
        }
        for name in shortcuts {
            if let Some(tool) = super::App::review(&name) {
                if !pins.iter().any(|(a, _)| a == &tool) {
                    pins.push((tool, vec![]));
                }
                continue;
            }
            let mut choices = installed.iter().filter(|a| {
                (a.pin.app == name || a.pin.release_digest().to_string() == name)
                    && a.kind != super::Kind::Home
            });
            let app = choices
                .next()
                .ok_or_else(|| io::Error::other("Unknown shortcut"))?;
            if choices.next().is_some() {
                return Err(io::Error::other(
                    "Ambiguous shortcut. Use the bundle digest.",
                ));
            }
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
    if release_link.is_some() {
        if demo || command.is_some() {
            return Err(io::Error::other(USAGE));
        }
        home = Some("none".into());
    }
    keyboard &= graphical.is_none()
        && command.as_ref().is_none_or(|args| {
            matches!(
                args.first().map(String::as_str),
                Some("launch" | "run-once")
            )
        });
    let terminal = keyboard.then(Terminal::enter).transpose()?;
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
    let mut desk = Desktop::installed(home, packages, work, networks, activity, playground, 1);
    #[cfg(feature = "test-interrupt")]
    {
        desk.exchange = exchange;
    }
    desk.configure_session(observe);
    desk.export = export;
    desk.channel_attachment = channel_attachment
        .map(super::channels::Photo::select)
        .transpose()
        .map_err(io::Error::other)?;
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
    desk.languages = super::language::Languages::open(&profile);
    if language.is_some() || region.is_some() {
        desk.languages
            .change(&profile, language.as_deref(), region.as_deref())
            .map_err(io::Error::other)?;
    }
    desk.profile = profile;
    desk.library.lose_reply = lose_reply;
    desk.text |= library && desk.packages.is_some();
    if let Some(uri) = release_link {
        desk.open_release_link(&uri);
    } else if let Some(command) = command {
        let args = command.iter().map(String::as_str).collect::<Vec<_>>();
        if let Some(value) = desk.application_command(&args).map_err(io::Error::other)? {
            println!("{value}");
            return Ok(());
        }
    } else if !demo {
        // Startup checks never prevent offline use of the current selection.
        if let Ok(report) = desk.refresh_releases(true)
            && report["announcements"]
                .as_array()
                .is_some_and(|a| !a.is_empty())
        {
            desk.notice = "Application announcements available";
        }
    }
    if playground {
        desk.remember_samples();
        desk.section(super::PageKind::Applications);
    }
    display(desk, terminal, graphical, activity_report.as_deref())
}

fn display(
    mut desk: Desktop,
    mut terminal: Option<Terminal>,
    graphical: Option<bool>,
    activity_report: Option<&std::path::Path>,
) -> io::Result<()> {
    let keyboard = terminal.is_some();
    if let Some(launch) = graphical {
        desk.graphical = true;
        window::run(&mut desk, launch)?;
        finish(&desk, activity_report);
        return Ok(());
    }
    desk.progress = if keyboard {
        super::inspector::Display::Terminal
    } else {
        super::inspector::Display::Line
    };
    let stdin = std::fs::File::from(rustix::io::dup(io::stdin())?);
    let mut input = io::BufReader::with_capacity(1, stdin);
    let palette = style::Palette::detect();
    let mut drawn = None;
    let mut dirty = true;
    let mut wait = false;
    let mut interaction = Interaction::default();
    let mut ticket = 0;
    let mut sample = std::time::Instant::now();
    let mut local_activation = false;
    loop {
        dirty |= desk.poll();
        if keyboard && sample.elapsed().as_secs() >= 1 {
            dirty |= desk.refresh_inspector_dialog(false);
            sample = std::time::Instant::now();
        }
        dirty |= desk.poll_playback();
        desk.settle_permissions();
        let size = if keyboard {
            dimensions()?
        } else {
            (LINE_WIDTH, if desk.prompt() { 512 } else { 72 })
        };
        let prompt = desk.prompt();
        if keyboard && drawn != Some(size) {
            desk.refresh_inspector_dialog(true);
        }
        if dirty || drawn != Some(size) {
            if drawn != Some(size)
                && let Some(Overlay::Dialog(d)) = &mut desk.overlay
                && d.approval()
            {
                d.focus = 0;
            }

            if keyboard {
                let started = std::time::Instant::now();
                let frame = desk.render(size, palette);
                if visible(size, prompt) {
                    desk.record_render("Terminal frame", started.elapsed());
                }
                let publishing = desk.page.guest.as_ref().is_some_and(|guest| {
                    !desk.navigating
                        && desk.overlay.is_none()
                        && desk.networks.focus.is_none()
                        && public_focus(guest.controls(), guest.bindings(), desk.page.focus)
                });
                if prompt || publishing || local_activation {
                    tcflush(io::stdin(), QueueSelector::IFlush)?;
                    local_activation = false;
                }
                let mut out = io::stdout().lock();
                out.write_all(frame.as_bytes())?;
                out.flush()?;
            } else {
                let mut out = io::stdout().lock();
                let page = desk.visible_page();
                if desk.overlay.is_none()
                    && let Some(g) = &page.guest
                {
                    writeln!(out, "Frame {} {}", page.instance, g.generation())?;
                }
                let started = std::time::Instant::now();
                let lines = desk.layout(size, true).plain();
                desk.record_render("Line frame", started.elapsed());
                for line in lines {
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
                12 => Event::Language(None),
                20 => Event::Theme(ThemeAction::Toggle),
                19 => Event::Theme(ThemeAction::Save),
                18 => Event::Theme(ThemeAction::Cancel),
                _ => decode(key, &desk)?,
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
            read(&mut input, &desk)?
        };
        dirty = true;
        // A producer reply can replace the focused control while the
        // terminal has another Enter queued. Flush before showing the reply.
        if keyboard && desk.imported.is_some() && matches!(event, Event::Enter | Event::Activate(_))
        {
            local_activation = true;
        }
        match interaction.dispatch(&mut desk, ticket, event) {
            Response::Failed(err) => return Err(err),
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
                finish(&desk, activity_report);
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

pub(super) fn dimensions() -> io::Result<(usize, usize)> {
    let size = tcgetwinsize(io::stdout())?;
    Ok((
        usize::from(size.ws_col).min(512),
        usize::from(size.ws_row).min(256),
    ))
}

fn visible((w, h): (usize, usize), prompt: bool) -> bool {
    w >= if prompt { 60 } else { 32 } && h >= 7
}

impl Desktop {
    // All three renderers accept only choices offered for the current review.
    fn notes_rule(&self, action: &str) -> Option<Event> {
        use super::rules::Answer;
        let answer = match action {
            "notes-read" => Answer::NotesRead,
            "notes-write" => Answer::NotesWrite,
            "notes-both" => Answer::NotesBoth,
            "notes-block" => Answer::NotesBlock,
            _ => return None,
        };
        self.notes_choices()
            .iter()
            .any(|(choice, _)| *choice == action)
            .then_some(Event::Rule(answer))
    }
}

fn read(input: &mut impl BufRead, desk: &Desktop) -> io::Result<Event> {
    // A 4,000-byte edit may use six JSON bytes per ASCII codepoint.
    let limit = if desk.imported.is_some() {
        24_064
    } else {
        4097
    };
    let mut line = Vec::new();
    if input.take(limit).read_until(b'\n', &mut line)? == 0 {
        return Ok(Event::Quit);
    }
    if line.len() == limit as usize {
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
            "cancel" if desk.imported.is_some() => Back,
            value if desk.imported.is_some() && value.starts_with("change-json ") => value[12..]
                .split_once(' ')
                .and_then(|(id, text)| {
                    Some(Change(id.parse().ok()?, serde_json::from_str(text).ok()?))
                })
                .unwrap_or(Invalid),
            value if value.starts_with("change ") => value[7..]
                .split_once(' ')
                .and_then(|(id, text)| id.parse().ok().map(|id| Change(id, text.to_owned())))
                .unwrap_or(Invalid),
            value if value.starts_with("activate ") => value[9..].parse().map_or(Invalid, Activate),
            value if value.starts_with("copy ") => {
                value[5..].parse().map_or(Invalid, |id| Copy(Some(id)))
            }
            "paste-address" => PasteAddress,
            "language" => Language(None),
            value if value.starts_with("language ") => Language(Some(value[9..].into())),
            "translation-remove" => RemoveTranslation,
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
            "inspect" => Inspect,
            "filter" if desk.inspector_dialog_open() => Clear,
            value if desk.inspector_dialog_open() && value.starts_with("filter ") => {
                Text(value[7..].into())
            }
            "system" => System(super::inspector::Route::Running),
            "connection" => System(super::inspector::Route::connection()),
            "usage" => System(super::inspector::Route::Usage),
            "activity" => System(super::inspector::Route::Activity),
            value if value.starts_with("application-link ") && value.len() <= 4017 => {
                ApplicationLink(value[17..].into())
            }
            "networks" => Networks,
            "organize" => Organize,
            "nav" => Navigation,
            "next" | "tab" => Next,
            "previous" => Previous,
            // The local line protocol addresses the handle printed for
            // this reply. An unqualified Enter could hit a replacement.
            "enter" if desk.imported.is_none() => Enter,
            "back" => Back,
            "session" => Rule(super::rules::Answer::Session),
            "remember" => Rule(super::rules::Answer::Remember),
            "block" => Rule(super::rules::Answer::Block),
            "block-provider" => Rule(super::rules::Answer::Provider),
            "block-app" => Rule(super::rules::Answer::Application),
            "yes" => Answer(true),
            "no" => Answer(false),
            "quit" => Quit,
            action => desk.notes_rule(action).unwrap_or(Invalid),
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

fn decode(key: u8, desk: &Desktop) -> io::Result<Event> {
    use Event::*;
    let prompt = desk.prompt();
    Ok(match key {
        3 | 4 => Quit,
        14 => Networks,
        5 if !prompt => Organize,
        15 => Host, // Ctrl-O for terminals that reserve F10.
        b'\t' => Next,
        b'\r' | b'\n' => Enter,
        b's' if prompt => Rule(super::rules::Answer::Session),
        b'r' if prompt => Rule(super::rules::Answer::Remember),
        b'b' if prompt => Rule(super::rules::Answer::Block),
        b'p' if prompt => Rule(super::rules::Answer::Provider),
        b'x' if prompt => Rule(super::rules::Answer::Application),
        b'a' if prompt => desk.notes_rule("notes-read").unwrap_or(Invalid),
        b'w' if prompt => desk.notes_rule("notes-write").unwrap_or(Invalid),
        b'c' if prompt => desk.notes_rule("notes-both").unwrap_or(Invalid),
        b'd' if prompt => desk.notes_rule("notes-block").unwrap_or(Invalid),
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
            b"H" | b"1~" | b"7~" if desk.inspector_dialog_open() => InspectorFocus(0),
            b"F" | b"4~" | b"8~" if desk.inspector_dialog_open() => InspectorFocus(usize::MAX),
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
            b"24~" if !prompt => Inspect,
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

fn public_focus(controls: &[Control], bindings: &[Binding], focus: usize) -> bool {
    PublicPost::find(bindings).is_some_and(
        |post| matches!(controls.get(focus), Some(Control::Button((id, _))) if *id == post.action),
    )
}

enum RailRole {
    Heading,
    Normal,
    Current,
    Focus,
}

struct RailRow {
    text: String,
    role: RailRole,
}

impl RailRow {
    fn heading(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            role: RailRole::Heading,
        }
    }

    fn item(label: &str, focus: bool, current: bool) -> Self {
        let cursor = if focus { ">" } else { " " };
        let mark = if current { "* " } else { "" };
        Self {
            text: format!("{cursor} {mark}{label}"),
            role: if focus {
                RailRole::Focus
            } else if current {
                RailRole::Current
            } else {
                RailRole::Normal
            },
        }
    }
}

fn shortcut<'a>(control: &Control, bindings: &[Binding], shortcuts: &'a [App]) -> Option<&'a App> {
    let Control::Button((id, _)) = control else {
        return None;
    };
    bindings.iter().find_map(|binding| match binding {
        Binding::Navigate((action, target)) if action == id => {
            shortcuts.get(target.checked_sub(1)? as usize)
        }
        _ => None,
    })
}

// A guest can reorder, rename and omit shortcuts. Match targets before
// scrolling and inserting decorations, which never consume a focus stop.
fn home_rows<'a>(
    rows: &[String],
    target: impl Fn(usize) -> Option<&'a App>,
    current: Option<App>,
    focus: usize,
    active: bool,
    room: usize,
) -> Vec<RailRow> {
    let mut result = Vec::new();
    let visible = |height| {
        rows.iter()
            .enumerate()
            .skip((focus + 1).saturating_sub(height))
            .take(height)
    };
    if let Some(app) = &current
        && room > 1
        && !visible(room).any(|(i, _)| target(i) == Some(app))
    {
        result.push(RailRow::item(app.name(), false, true));
    }
    let mut reviews = Vec::new();
    for (i, label) in visible(room - result.len()) {
        let app = target(i);
        if matches!(app, Some(App::SystemManager | App::Permissions)) {
            reviews.push(result.len());
        }
        result.push(RailRow::item(
            label,
            active && focus == i,
            app.is_some() && app == current.as_ref(),
        ));
    }
    if let [first, second] = reviews.as_slice()
        && *second == first + 1
        && result.len() < room
    {
        if second + 1 < result.len() && result.len() + 1 < room {
            result.insert(
                second + 1,
                RailRow {
                    text: String::new(),
                    role: RailRole::Normal,
                },
            );
        }
        result.insert(*first, RailRow::heading("Review"));
    }
    result
}

// Both presentations start from the same viewport, including the exact rows
// counted by Dialog::reviewed. Measure escaped guest text in terminal cells.
struct Layout {
    local_form: bool,
    mode: &'static str,
    context: String,
    release: String,
    navigation: Vec<RailRow>,
    rail_break: usize,
    page: Vec<String>,
    hints: &'static str,
    status: Option<String>,
}

// A terminal cannot reliably report its bidi or emoji shaping behavior.
// Admit only predictable left-to-right cells. Never attach a guest's initial
// combining mark to a host bracket, focus marker or preceding value.
fn cluster_width(cluster: &str) -> Option<usize> {
    static ASCII: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let mut chars = cluster.chars();
    let base = chars.next()?;
    if cluster.len() == 1 {
        return (base.is_ascii_graphic() || base == ' ').then_some(1);
    }
    if *ASCII.get_or_init(|| std::env::var("TN_TERMINAL_ASCII").as_deref() == Ok("1")) {
        return None;
    }
    // This profile expects narrow Western Latin cells. Terminals with
    // wide ambiguous characters can opt into the ASCII profile above.
    let latin = matches!(base, 'À'..='Ö' | 'Ø'..='ö' | 'ø'..='ÿ');
    if chars.as_str().is_empty() {
        if latin || "¿¡«»·".contains(base) {
            return Some(1);
        }
        // Kana, Han, Hangul syllables and single wide pictographs.
        if !matches!(base, '\u{3041}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}'
            | '\u{ac00}'..='\u{d7a3}' | '\u{1f300}'..='\u{1faff}'
            | '\u{20000}'..='\u{323af}')
        {
            return None;
        }
        return (cluster.width() == 2 && cluster.width_cjk() == 2).then_some(2);
    }
    // Bound overprinting even when a pasted string contains many accents.
    if (base.is_ascii_alphabetic() || latin)
        && cluster.len() <= base.len_utf8() + 4
        && chars.all(|c| matches!(c, '\u{300}'..='\u{30c}' | '\u{327}' | '\u{328}'))
        && cluster.width() == 1
    {
        return Some(1);
    }
    None
}

fn cells(text: &str) -> usize {
    if text.is_ascii() {
        return text.len();
    }
    text.graphemes(true)
        .map(|g| cluster_width(g).unwrap_or(1))
        .sum()
}

pub(super) fn printable(text: &str, width: usize) -> String {
    if text.is_ascii() {
        return text
            .bytes()
            .take(width)
            .map(|b| {
                if b.is_ascii_control() {
                    '?'
                } else {
                    char::from(b)
                }
            })
            .collect();
    }
    let mut out = String::new();
    let mut left = width;
    for g in text.graphemes(true) {
        let size = cluster_width(g);
        let Some(rest) = left.checked_sub(size.unwrap_or(1)) else {
            break;
        };
        out.push_str(if size.is_some() { g } else { "?" });
        left = rest;
    }
    out
}

fn padded(text: &str, width: usize) -> String {
    let mut out = printable(text, width);
    out.extend(std::iter::repeat_n(' ', width - cells(&out)));
    out
}

pub(super) fn erase_grapheme(value: &mut String) {
    if let Some((start, _)) = value.grapheme_indices(true).next_back() {
        value.truncate(start);
    }
}

// Preserve the original UTF-8 for editing and copying. The representation
// used for display can always fall back to graphic ASCII.
fn guest_text(line: &str) -> String {
    guest_line(line, usize::MAX)
}

fn guest_line(line: &str, width: usize) -> String {
    if line.is_ascii() && !line.bytes().any(|b| b.is_ascii_control()) {
        return line.to_owned();
    }
    let mut out = String::new();
    for g in line.graphemes(true) {
        if cluster_width(g).is_some_and(|size| size <= width) {
            out.push_str(g);
        } else {
            for c in g.chars() {
                out.extend(c.escape_unicode());
            }
        }
    }
    out
}

pub(super) fn guest_rows(text: &str, width: usize) -> Vec<String> {
    assert!(width > 0);
    let mut rows = Vec::new();
    for line in text.split('\n') {
        let mut row = String::new();
        let mut used = 0;
        for g in guest_line(line, width).graphemes(true) {
            let size = g.width();
            if used + size > width {
                rows.push(std::mem::take(&mut row));
                used = 0;
            }
            row.push_str(g);
            used += size;
        }
        rows.push(row);
    }
    rows
}

impl Layout {
    fn plain(self) -> Vec<String> {
        let mut lines = vec![format!(
            "TN {}  {}  {}{}",
            self.mode,
            self.context,
            self.release,
            if self.local_form { "" } else { "  F10 Host" }
        )];
        if self.navigation.is_empty() {
            lines.extend(self.page);
        } else {
            for i in 0..self.navigation.len().max(self.page.len()) {
                let l = self.navigation.get(i).map_or("", |row| row.text.as_str());
                let r = self.page.get(i).map_or("", String::as_str);
                lines.push(format!("{} | {r}", padded(l, NAV)).trim_end().into());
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
        if let Some(imported) = &self.imported {
            return Some(imported.form.controls());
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
        let view = self.surface();
        let mut lines = Vec::new();
        let mut navigation = Vec::new();
        let mut rail_break = PLACES.len();
        let mut footer = "F2 Navigation  Tab Focus  Enter Select  Esc Back  F10 Host";
        match &self.overlay {
            Some(_) if !view.fits() => {
                lines.push("View too large. Esc to cancel.".into());
                footer = "Esc Cancel";
            }
            Some(_) if view.kind == surface::Kind::Review => {
                lines.push(view.title.into());
                lines.extend(view.rows.iter().skip(view.focus).take(h - 1).cloned());
                footer = if view.focus + h - 1 < view.rows.len() {
                    if view.host_language == "es" {
                        "Abajo Leer más  Esc Cancelar"
                    } else {
                        "Down Review more  Esc Cancel"
                    }
                } else if view.allow_label == "Continue once" {
                    "y Continue once  n Refuse  Esc Cancel"
                } else if !self.notes_choices().is_empty() {
                    "y Once  n Deny  c Always read and write  d Block notes"
                } else if view.host_language == "es" {
                    "y Permitir  n Denegar  Esc Cancelar"
                } else {
                    "y Allow once  n Deny  Esc Cancel"
                };
            }
            Some(_) => {
                lines.extend(list(
                    Some(view.title),
                    view.rows.iter(),
                    view.focus,
                    true,
                    h,
                ));
                footer = if self.inspector_dialog_open() {
                    if self.accepts_link() {
                        "Paste link for review  Tab Move  Enter Select  Esc Back"
                    } else {
                        "Home Tools  Tab Move  Enter Select  Esc Back  Type to filter  Ctrl-U Clear"
                    }
                } else if matches!(self.overlay, Some(Overlay::Menu(..))) {
                    "Tab Focus  Enter Select  Esc Back  Ctrl-D Exit"
                } else {
                    "Tab Focus  Enter Select  Esc Back"
                };
            }
            None => {
                // Returning focus to the app does not hide a paired Home
                // when the viewport still has room for both pages.
                if let Some(nav) = &self.nav
                    && (!self.collapsed || self.companion_page().is_some())
                    && (width >= SPLIT || self.navigating)
                {
                    if let Some(work) = &self.library.work {
                        let spanish = !transcript && self.languages.host() == "es";
                        navigation.push(RailRow::heading(if spanish {
                            "Redes  Ctrl-N"
                        } else {
                            "Networks  Ctrl-N"
                        }));
                        for network in self.networks.rows(work, (h / 3).max(1)) {
                            let mut row =
                                RailRow::item(network.label, network.focused, network.current);
                            if !network.current {
                                row.text.insert_str(2, "  ");
                            }
                            navigation.push(row);
                        }
                        rail_break = navigation.len();
                        navigation.push(RailRow::heading(if spanish {
                            format!("En {place}")
                        } else if self.playground {
                            "System".into()
                        } else {
                            format!("In {place}")
                        }));
                    }
                    let current = self
                        .library
                        .work
                        .as_ref()
                        .and_then(|_| self.page.shortcut())
                        .filter(|app| !self.playground || self.shortcuts.contains(app));
                    let target = |i| match &nav.guest {
                        Some(guest) => {
                            shortcut(guest.controls().get(i)?, guest.bindings(), &self.shortcuts)
                        }
                        None => self.shortcuts.get(i),
                    };
                    // The rail may show a translated Home beside another guest.
                    // Keep shortcuts bound to the guest, independent of its captions.
                    let labels;
                    let rows = if let Some(home) = &nav.guest {
                        let inactive;
                        let controls = if self.navigating {
                            view.controls.as_ref()
                        } else {
                            inactive = self.languages.render(home);
                            inactive.controls.as_ref()
                        };
                        labels = controls
                            .iter()
                            .take(nav.rows.len())
                            .map(super::sandbox::display)
                            .collect();
                        &labels
                    } else {
                        &nav.rows
                    };
                    navigation.extend(home_rows(
                        rows,
                        target,
                        current,
                        nav.focus,
                        self.navigating && self.networks.focus.is_none(),
                        h - navigation.len(),
                    ));
                }
                if navigation.is_empty() || width >= SPLIT {
                    if self.page.suspended {
                        lines.push(self.page.release.clone());
                        lines.push("> Suspended · open Running apps to resume".into());
                    } else if let Some(section) = self.page.permissions {
                        lines = self.permission_list(section, width, h);
                    } else if transcript && (self.page.guest.is_some() || self.imported.is_some()) {
                        lines.push(self.page.release.clone());
                        let room = width - if navigation.is_empty() { 2 } else { NAV + 5 };
                        let inactive;
                        let (controls, source) = if self.navigating
                            && let Some(guest) = &self.page.guest
                        {
                            inactive = self.languages.render(guest);
                            (inactive.controls.as_ref(), &inactive.source)
                        } else {
                            (view.controls.as_ref(), &view.translation_source)
                        };
                        if let Some(source) = source {
                            lines.push(format!("Translation: {source}"));
                        }
                        for (i, control) in controls.iter().enumerate() {
                            let mut row = super::sandbox::display(control);
                            if self.imported.is_some()
                                && let Some(id) = control.id()
                            {
                                row = format!("[{id}] {row}");
                            }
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
                .or_else(|| (!view.notice.is_empty()).then(|| view.notice.into()))
                .or_else(|| {
                    view.translation_source
                        .as_ref()
                        .map(|s| format!("Translation: {s}"))
                })
        } else {
            None
        };
        if self.imported.is_some() {
            footer = "change ID TEXT  change-json ID STRING  activate ID  cancel  quit";
        }
        Layout {
            local_form: self.imported.is_some(),
            mode: view.mode,
            context: view.context,
            release: self.page.release.clone(),
            navigation,
            rail_break,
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
    fn width_controls_the_split_without_changing_the_selected_page() {
        let mut desk = Desktop::new(Home::Demo("Sidebar".into()));
        desk.section(super::super::PageKind::Resources);
        let instance = desk.page.instance;
        for navigating in [false, true, false] {
            assert_eq!(desk.navigating, navigating);
            let narrow = desk.layout((SPLIT - 1, 24), false);
            assert_eq!(narrow.navigation.is_empty(), !navigating);
            assert_eq!(narrow.page.is_empty(), navigating);
            let wide = desk.layout((SPLIT, 24), false);
            assert!(!wide.navigation.is_empty() && !wide.page.is_empty());
            assert_eq!(desk.page.instance, instance);
            desk.handle(Event::Navigation);
        }
    }

    #[test]
    fn home_decorations_follow_live_shortcuts_even_with_repeated_captions() {
        let shortcuts = [App::Applications, App::Permissions, App::SystemManager];
        let controls = [
            Control::Button((70, "Ver".into())),
            Control::Button((0, "Ver".into())),
            Control::Button((12, "Ir a Permisos".into())),
            Control::Button((3, "Go to System Manager".into())),
        ];
        let bindings = [
            Binding::Navigate((0, 3)),
            Binding::Navigate((12, 2)),
            Binding::Navigate((70, 1)),
        ];
        let targets = |i: usize| shortcut(&controls[i], &bindings, &shortcuts);
        let labels: Vec<_> = controls
            .iter()
            .map(super::super::sandbox::display)
            .collect();
        let render = |focus, room| {
            home_rows(
                &labels,
                targets,
                Some(App::SystemManager),
                focus,
                true,
                room,
            )
            .into_iter()
            .map(|row| row.text)
            .collect::<Vec<_>>()
        };
        assert_eq!(
            render(1, 6),
            [
                "  Ver",
                "Review",
                "> * Ver",
                "  Ir a Permisos",
                "",
                "  Go to System Manager"
            ]
        );
        assert_eq!(render(2, 2), ["  * Ver", "> Ir a Permisos"]);
        assert_eq!(
            render(3, 2),
            ["  * System Manager", "> Go to System Manager"]
        );
        assert_eq!(render(3, 1), ["> Go to System Manager"]);
    }

    #[test]
    fn flush_queued_input_only_on_the_bound_public_button() {
        let controls = [
            Control::Button((77, "Publicar".into())),
            Control::Button((20, "Publicar".into())),
        ];
        let bindings = [Binding::PublicPost(PublicPost {
            action: 77,
            draft: 14,
            destination: "home".into(),
        })];
        assert!(public_focus(&controls, &bindings, 0));
        assert!(!public_focus(&controls, &bindings, 1));
        assert!(!public_focus(&controls, &[], 0));
        assert!(!public_focus(&controls, &bindings, 9));
    }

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
        assert_eq!(rows[3..].concat(), r"é\u{1f339}\u{301}\u{2066}\u{1b}]52;");
        assert!(rows.iter().all(|s| s.width() <= 4));
    }

    #[test]
    fn wide_graphemes_wrap_and_clip_without_crossing_a_host_boundary() {
        let value = "Cafe\u{301}月🌹";
        assert_eq!(guest_rows(value, 5), ["Cafe\u{301}", "月🌹"]);
        assert_eq!(padded(value, 5), "Cafe\u{301} ");
        assert_eq!(printable(value, 6), "Cafe\u{301}月");
        assert_eq!(cells(value), 8);
        assert_eq!(guest_rows("月", 1).concat(), r"\u{6708}");
        let mixed = "\u{301}שלום\u{202e}ids://garden\u{2069}\x1b[2J\u{9b}";
        let shown = guest_text(mixed);
        assert!(shown.is_ascii());
        assert!(shown.starts_with(r"\u{301}\u{5e9}"));
        assert!(shown.ends_with(r"\u{202e}ids://garden\u{2069}\u{1b}[2J\u{9b}"));
        for width in 1..=16 {
            for row in guest_rows(&format!("{value} {mixed}"), width) {
                assert!(row.width() <= width && row.width_cjk() <= width);
                assert_eq!(padded(&row, width).width(), width);
            }
        }
    }

    #[test]
    fn backspace_erases_one_grapheme_even_when_escaped() {
        for suffix in ["e\u{301}", "月", "🌹", "👩\u{200d}🌾", "👍🏽", "🇪🇸"] {
            let mut text = format!("Orchard{suffix}");
            erase_grapheme(&mut text);
            assert_eq!(text, "Orchard");
        }
        let mut empty = String::new();
        erase_grapheme(&mut empty);
        assert!(empty.is_empty());
    }

    #[test]
    fn terminal_fallback_keeps_the_original_edit() {
        let question = "¿Publicar en «Café»? · ¡Sí!";
        let mut value = "月e\u{301}🌹".to_string();
        let rows = guest_rows(&value, 4);
        if std::env::var("TN_TERMINAL_ASCII").as_deref() == Ok("1") {
            assert_eq!(rows.concat(), r"\u{6708}\u{65}\u{301}\u{1f339}");
            assert!(guest_text(question).is_ascii());
        } else {
            assert_eq!(rows, ["月e\u{301}", "🌹"]);
            assert_eq!(guest_rows(question, 5).concat(), question);
            assert_eq!(printable(question, 17), "¿Publicar en «Caf");
        }
        erase_grapheme(&mut value);
        assert_eq!(value.as_bytes(), "月e\u{301}".as_bytes());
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
    fn notes_shortcuts_are_plain_text_outside_notes_reviews() {
        let mut desk = Desktop::new(Home::None);
        for key in b"awcd" {
            assert!(
                matches!(decode(*key, &desk).unwrap(), Event::Text(s) if s.as_bytes() == [*key])
            );
        }
        desk.overlay = Some(Overlay::Overview {
            instance: desk.page.instance,
        });
        for key in b"awcd" {
            assert!(matches!(decode(*key, &desk).unwrap(), Event::Invalid));
        }
        let mut input = &b"notes-read\nnotes-write\nnotes-both\nnotes-block\n"[..];
        for _ in 0..4 {
            assert!(matches!(read(&mut input, &desk).unwrap(), Event::Invalid));
        }
    }

    #[test]
    fn invalid_input_consumes_a_whole_line_and_eof_quits() {
        let desk = Desktop::new(Home::None);
        let mut bytes = b"activate 2 extra\n\xff\n".to_vec();
        bytes.extend([b' '; 4097]);
        bytes.extend(b"yes\nactivate 2\n");
        let mut lines = &bytes[..];
        for _ in 0..3 {
            assert!(matches!(read(&mut lines, &desk).unwrap(), Event::Invalid));
        }
        assert!(matches!(
            read(&mut lines, &desk).unwrap(),
            Event::Activate(2)
        ));
        assert!(matches!(read(&mut lines, &desk).unwrap(), Event::Quit));
    }
}
