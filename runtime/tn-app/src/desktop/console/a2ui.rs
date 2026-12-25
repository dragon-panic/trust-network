//! One local form, with producer pipes separate from the trusted display.
//! No profile, package, worker, service adapter or host action is available.
use super::{Control, Desktop, Event, Home, Response, Terminal};
use app_runtime::{
    a2ui::{Form, MAX_WIRE_BYTES},
    child_io,
    messages::timestamp,
};
use rustix::{event::PollFlags, fs::OFlags};
use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, Read},
    os::fd::{FromRawFd, RawFd},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub const USAGE: &str = "tn-app a2ui --input FD --output FD [--line|--tui|--gui]";
const TIMEOUT: Duration = Duration::from_secs(10);

fn descriptor(arg: Option<OsString>) -> io::Result<RawFd> {
    arg.and_then(|s| s.to_str()?.parse().ok())
        .filter(|fd| *fd > 2)
        .ok_or_else(|| io::Error::other(USAGE))
}

pub(super) fn run(mut args: impl Iterator<Item = OsString>, tty: bool) -> io::Result<()> {
    let (mut input, mut output, mut mode) = (None, None, None);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--input") if input.is_none() => input = Some(descriptor(args.next())?),
            Some("--output") if output.is_none() => output = Some(descriptor(args.next())?),
            Some("--line" | "--tui" | "--gui") if mode.is_none() => mode = Some(arg),
            #[cfg(feature = "test-interrupt")]
            Some("--view-stream") if mode.is_none() => mode = Some(arg),
            Some("--help") => {
                println!("{USAGE}");
                return Ok(());
            }
            _ => return Err(io::Error::other(USAGE)),
        }
    }
    let (Some(reader), Some(writer)) = (input, output) else {
        return Err(io::Error::other(USAGE));
    };
    let mut pipes = Pipes::inherited(reader, writer)?;
    let initial = pipes.receive(Instant::now() + TIMEOUT)?;
    let form = Form::parse(&initial)
        .map_err(|_| io::Error::other("Unsupported or invalid A2UI surface"))?;
    let (keyboard, graphical) = match mode.as_deref().and_then(|s| s.to_str()) {
        Some("--gui") => (false, Some(true)),
        Some("--view-stream") => (false, Some(false)),
        Some("--line") => (false, None),
        Some("--tui") if !tty => return Err(io::Error::other("A terminal is required for --tui")),
        _ => (tty, None),
    };
    let mut desk = Desktop::new(Home::None);
    desk.nav = None;
    desk.notice = "";
    desk.page = desk.build(super::super::PageKind::Installed, vec![]);
    desk.page.release = "A2UI".into();
    desk.page.focus = first(form.controls());
    desk.imported = Some(Box::new(Imported { form, pipes }));
    super::display(
        desk,
        keyboard.then(Terminal::enter).transpose()?,
        graphical,
        None,
    )
}

struct Pipes {
    input: File,
    output: File,
}

impl Pipes {
    fn inherited(reader: RawFd, writer: RawFd) -> io::Result<Self> {
        let link = |fd| fs::read_link(format!("/proc/self/fd/{fd}"));
        let input = link(reader)?;
        let output = link(writer)?;
        if input == output
            || [&input, &output]
                .iter()
                .any(|p| !p.as_os_str().as_encoded_bytes().starts_with(b"pipe:["))
            || (0..=2)
                .filter_map(|fd| link(fd).ok())
                .any(|p| p == input || p == output)
        {
            return Err(io::Error::other("Expected two dedicated anonymous pipes"));
        }
        // SAFETY: called once, at startup before opening any desktop files or
        // starting threads. Both descriptors are open, inherited, distinct,
        // above stderr and have no Rust owners. Never pass them to GTK.
        let pipes = unsafe {
            Self {
                input: File::from_raw_fd(reader),
                output: File::from_raw_fd(writer),
            }
        };
        for (pipe, mode) in [
            (&pipes.input, OFlags::RDONLY),
            (&pipes.output, OFlags::WRONLY),
        ] {
            if rustix::fs::fcntl_getfl(pipe)? & OFlags::ACCMODE != mode {
                return Err(io::Error::other("Incorrect A2UI pipe direction"));
            }
            rustix::io::fcntl_setfd(pipe, rustix::io::FdFlags::CLOEXEC)?;
            child_io::nonblocking(pipe)?;
        }
        Ok(pipes)
    }

    // Exactly one line per turn. Do not queue unsolicited messages for the
    // next activation or renew the deadline on each fragment.
    fn receive(&mut self, end: Instant) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        let mut chunk = [0; 8192];
        loop {
            child_io::wait(&self.input, PollFlags::IN, end)?;
            let count = match self.input.read(&mut chunk) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => n,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) =>
                {
                    continue;
                }
                Err(e) => return Err(e),
            };
            let last = chunk[count - 1] == b'\n';
            let part = &chunk[..count - usize::from(last)];
            if part.contains(&b'\n') || bytes.len() + part.len() > MAX_WIRE_BYTES {
                return Err(io::Error::other("Invalid A2UI line"));
            }
            bytes.extend_from_slice(part);
            if last {
                return Ok(bytes);
            }
        }
    }

    fn exchange(&mut self, mut message: Vec<u8>) -> io::Result<Vec<u8>> {
        if message.len() > MAX_WIRE_BYTES {
            return Err(io::Error::other("A2UI action too large"));
        }
        match self.input.read(&mut [0]) {
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
            Err(e) => return Err(e),
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(_) => return Err(io::Error::other("Unexpected A2UI reply")),
        }
        let end = Instant::now() + TIMEOUT;
        message.push(b'\n');
        child_io::send(&mut self.output, &message, end)?;
        self.receive(end)
    }
}

pub(in crate::desktop) struct Imported {
    pub(super) form: Form,
    pipes: Pipes,
}

fn first(controls: &[Control]) -> usize {
    controls.iter().position(|c| c.id().is_some()).unwrap_or(0)
}

impl Imported {
    pub(super) fn dispatch(
        &mut self,
        event: Event,
        focus: &mut usize,
        notice: &mut &'static str,
    ) -> Response {
        *notice = "";
        let controls = self.form.controls();
        let selected = controls.get(*focus);
        match event.edit(selected) {
            Ok(Some((id, value))) => {
                if self.form.edit(id, value).is_err() {
                    *notice = "Invalid control or edit";
                } else if let Some(index) =
                    self.form.controls().iter().position(|c| c.id() == Some(id))
                {
                    *focus = index;
                }
                return Response::Refresh;
            }
            Err(message) => {
                *notice = message;
                return Response::Refresh;
            }
            Ok(None) => (),
        }
        match event {
            Event::Quit => return Response::Quit,
            Event::Back => self.form.cancel(),
            Event::Next | Event::Previous => {
                for _ in controls {
                    *focus =
                        super::super::cycle(*focus, controls.len(), matches!(event, Event::Next));
                    if controls[*focus].id().is_some() {
                        break;
                    }
                }
            }
            Event::Enter | Event::Activate(_) => {
                let id = match (&event, selected) {
                    (Event::Activate(id), _) => *id,
                    (_, Some(Control::Button((id, _)))) => *id,
                    _ => return Response::Refresh,
                };
                let Some(time) = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .ok()
                    .and_then(|t| timestamp(t.as_secs()))
                else {
                    return Response::Failed(io::Error::other("A2UI timestamp unavailable"));
                };
                let mut next = self.form.clone();
                let Ok(message) = next.action(id, &time) else {
                    *notice = "Expired or invalid control";
                    return Response::Refresh;
                };
                let updates = match self.pipes.exchange(message) {
                    Ok(bytes) => bytes,
                    Err(e) => return Response::Failed(e),
                };
                if next.update_batch(&updates).is_err() {
                    return Response::Failed(io::Error::other(
                        "Unsupported or invalid A2UI update",
                    ));
                }
                if next.deleted() {
                    return Response::Quit;
                }
                *focus = next
                    .controls()
                    .iter()
                    .position(|c| c.id() == Some(id))
                    .unwrap_or_else(|| first(next.controls()));
                self.form = next;
            }
            Event::Redraw => (),
            _ => *notice = "No matching control",
        }
        Response::Refresh
    }
}
