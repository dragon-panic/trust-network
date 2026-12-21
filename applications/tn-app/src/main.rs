#[cfg(feature = "files")]
mod desk;
#[cfg(feature = "desktop")]
mod desktop;
mod host;
#[cfg(feature = "media")]
mod media;
#[cfg(feature = "files")]
mod photo;
#[cfg(feature = "signed")]
mod release;
mod render;
mod script;
#[cfg(feature = "files")]
use local_storage as storage;
#[cfg(feature = "tui")]
mod terminal;
#[cfg(feature = "component")]
mod worker;

use host::{Action, Host};
use std::io::{self, BufRead, IsTerminal, Read, Write};

fn parse(line: &str) -> Action {
    use Action::*;
    match line.split_whitespace().collect::<Vec<_>>().as_slice() {
        ["select", number] => number
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .map_or(Invalid, Choose),
        ["next"] => Next,
        ["previous"] => Previous,
        ["play"] => Play,
        ["yes"] => Decide(true),
        ["no"] => Decide(false),
        ["availability"] => ToggleAvailability,
        ["pause"] => Pause,
        ["resume"] => Resume,
        ["stop"] => Stop,
        #[cfg(feature = "media")]
        ["seek", pos] => pos.parse().map_or(Invalid, Seek),
        ["tick", seconds] => seconds.parse().map_or(Invalid, Tick),
        ["switch"] => Switch,
        ["refresh"] => Refresh,
        ["redraw"] => Redraw,
        ["quit"] => Exit,
        _ => Invalid,
    }
}

fn read_action(input: &mut impl BufRead) -> io::Result<Action> {
    let mut buf = Vec::new();
    let len = input.by_ref().take(256).read_until(b'\n', &mut buf)?;
    Ok(if len == 0 {
        Action::Exit
    } else if len == 256 && !buf.ends_with(b"\n") {
        input.skip_until(b'\n')?;
        Action::Invalid
    } else {
        std::str::from_utf8(&buf).map_or(Action::Invalid, parse)
    })
}

#[cfg(feature = "media")]
fn live_lines(mut host: Host) -> io::Result<()> {
    // Keep terminal input independent of window close and worker loss.
    // A rendezvous permits at most one pending command.
    let (send, receive) = std::sync::mpsc::sync_channel(0);
    std::thread::spawn(move || {
        let mut input = io::stdin().lock();
        loop {
            let next = read_action(&mut input).unwrap_or(Action::Exit);
            let exit = next == Action::Exit;
            if send.send(next).is_err() || exit {
                break;
            }
        }
    });
    let mut dirty = true;
    loop {
        dirty |= host.poll();
        if dirty {
            write!(io::stdout(), "{}", render::line(&host))?;
            io::stdout().flush()?;
            dirty = false;
        }
        match receive.recv_timeout(std::time::Duration::from_millis(25)) {
            Ok(Action::Exit) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                host.close();
                return Ok(());
            }
            Ok(action) => {
                host.handle(action);
                dirty = true;
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => (),
        }
    }
}

fn lines(
    mut host: Host,
    mut input: impl BufRead,
    mut out: impl Write,
    interactive: bool,
) -> io::Result<()> {
    loop {
        write!(out, "{}", render::line(&host))?;
        if interactive {
            write!(out, "> ")?;
        }
        out.flush()?;
        let action = read_action(&mut input)?;
        let exit = action == Action::Exit;
        host.handle(action);
        if exit {
            return writeln!(out, "Simulation closed    Starts {}", host.presenter.starts);
        }
    }
}

fn main() -> io::Result<()> {
    let tty = io::stdin().is_terminal() && io::stdout().is_terminal();
    let mut args = std::env::args_os().skip(1).peekable();
    #[cfg(feature = "files")]
    if args
        .next_if(|arg| arg == "--photo" || arg == "--package")
        .is_some()
    {
        return photo::run(args).map_err(io::Error::other);
    }
    #[cfg(feature = "files")]
    if let Some(mode) = args.next_if(|arg| arg == "--files" || arg == "--viewer") {
        let package = args
            .next()
            .ok_or_else(|| io::Error::other("expected a signed application package"))?;
        return desk::run(
            if mode == "--files" { "Files" } else { "Viewer" },
            std::path::Path::new(&package),
            args,
        )
        .map_err(io::Error::other);
    }
    #[cfg(feature = "desktop")]
    if args.next_if(|arg| arg == "--desktop").is_some() {
        return desktop::run(args, tty);
    }
    let component = args.next_if(|arg| arg == "--component").is_some();
    const USAGE: &str = "tn-app [--component | --signed FILE] [--file PATH SECONDS ... | --source DIR] [--line | --tui]";
    let signed = if !component && args.next_if(|arg| arg == "--signed").is_some() {
        Some(args.next().ok_or_else(|| io::Error::other(USAGE))?)
    } else {
        None
    };
    #[cfg(feature = "media")]
    let list = {
        let mut files = Vec::new();
        while args.next_if(|a| a == "--file").is_some() {
            let path = args.next().ok_or_else(|| io::Error::other(USAGE))?.into();
            let seconds = args
                .next()
                .and_then(|v| v.to_str()?.parse().ok())
                .filter(|n| (1..=40).contains(n))
                .ok_or_else(|| io::Error::other("Expected 1 to 40 whole seconds"))?;
            if files.len() >= 9 {
                return Err(io::Error::other("At most nine local files"));
            }
            files.push(media::Entry::local(path, seconds, files.len() + 1)?);
        }
        if files.is_empty() && args.next_if(|a| a == "--source").is_some() {
            let dir = args.next().ok_or_else(|| io::Error::other(USAGE))?;
            files = media::catalog(dir.into())
                .map_err(|_| io::Error::other("Local source unavailable"))?;
        }
        if files.is_empty() {
            host::List::Fixture(0)
        } else {
            host::List::Media(files.into())
        }
    };
    #[cfg(not(feature = "media"))]
    let list = host::List::Fixture(0);
    let mode = args
        .next()
        .map(|arg| arg.into_string().map_err(|_| io::Error::other(USAGE)))
        .transpose()?;
    let keyboard = match (mode.as_deref(), args.next()) {
        (Some("--help" | "-h"), None) => {
            println!(
                "{USAGE}\nLocal simulation by default. --component needs tn-worker. --signed requires a restricted worker and a developer fixture. --file and --source require the media build."
            );
            #[cfg(feature = "files")]
            println!(
                "tn-app --files PACKAGE --persona NAME [--setup] [--supplier GUID] [--offline] [--line | --tui]\n\
                 tn-app --viewer PACKAGE --persona NAME [--supplier GUID] [--offline] [--line | --tui]\n\
                 tn-app --files PACKAGE --guest LINK [--supplier GUID] [--offline]\n\
                 Use TN_HOME or --home DIR. The network defaults to home. Repeat --supplier to select additional sources."
            );
            #[cfg(feature = "desktop")]
            println!("{}", desktop::USAGE);
            return Ok(());
        }
        (None, None) => tty && cfg!(feature = "tui"),
        (Some("--line"), None) => false,
        (Some("--tui"), None) if tty => true,
        (Some("--tui"), None) => {
            return Err(io::Error::other(
                "--tui needs a terminal for input and output",
            ));
        }
        _ => return Err(io::Error::other(USAGE)),
    };
    let model = if let Some(path) = signed {
        #[cfg(feature = "signed")]
        {
            let release = release::load(path.as_ref())?;
            script::Model::Component(worker::Worker::spawn(Some(release.into())).map_err(|_| {
                io::Error::other("Restricted worker unavailable or release refused")
            })?)
        }
        #[cfg(not(feature = "signed"))]
        {
            let _ = path;
            return Err(io::Error::other("build with --features signed first"));
        }
    } else if component {
        #[cfg(feature = "component")]
        {
            script::Model::Component(worker::Worker::spawn(None)?)
        }
        #[cfg(not(feature = "component"))]
        return Err(io::Error::other("build with --features component first"));
    } else {
        script::Model::Native
    };
    let host =
        Host::load(list, model).ok_or_else(|| io::Error::other("cannot open local fixture"))?;
    if keyboard {
        #[cfg(feature = "tui")]
        return terminal::run(host);
        #[cfg(not(feature = "tui"))]
        return Err(io::Error::other("keyboard interface disabled"));
    }
    #[cfg(feature = "media")]
    if host.live() {
        return live_lines(host);
    }
    lines(host, io::stdin().lock(), io::stdout().lock(), tty)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_input_and_eof_leave_no_unintended_start() {
        let mut input = b"select 2\nselect 0\nselect 99\nplay extra\n\xff\n".to_vec();
        input.extend([b' '; 300]);
        input.extend(b"play\nyes\nplay\n");
        let mut out = Vec::new();
        lines(Host::new(), &input[..], &mut out, false).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("Unknown row"));
        assert_eq!(text.matches("Unknown command").count(), 4);
        assert_eq!(text.matches("Host approval").count(), 1);
        assert!(text.contains("Play local item 2?"));
        assert!(text.ends_with("Simulation closed    Starts 0\n"));
    }
}
