//! The trusted GTK process receives one visible surface at a time. It never
//! receives guest state, handles, proposals, credentials or a service socket.
use super::{Desktop, Event, Interaction, Overlay, Response, ThemeAction};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    io::{self, BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
};

// A complete graphical review is supplied for native scrolling. The GTK
// renderer gates Allow on reaching its end. Plain and terminal reviews still
// use the actual number of displayed rows.
const SIZE: (usize, usize) = (120, 4096);
const LIMIT: u64 = 32 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    ticket: u64,
    action: String,
    id: Option<u32>,
    value: Option<String>,
}

impl Input {
    fn event(self, desk: &Desktop) -> Option<Event> {
        let page = if desk.navigating {
            desk.nav.as_ref()
        } else {
            Some(&desk.page)
        };
        let controls = page.and_then(|p| p.guest.as_ref()).map(|g| g.controls());
        let control = self
            .id
            .and_then(|id| controls?.iter().find(|c| c.id() == Some(id)));
        let in_form = desk.overlay.is_none() && desk.networks.focus.is_none();
        Some(match self.action.as_str() {
            "quit" => Event::Quit,
            "back" => Event::Back,
            "host" => Event::Host,
            "theme" => Event::Theme(ThemeAction::Toggle),
            "theme-save" => Event::Theme(ThemeAction::Save),
            "theme-cancel" => Event::Theme(ThemeAction::Cancel),
            "theme-reset" => Event::Theme(ThemeAction::Reset),
            "allow" if desk.prompt() => Event::Answer(true),
            "deny" if desk.prompt() => Event::Answer(false),
            "choose" if !desk.prompt() => Event::SelectRow(self.id? as usize),
            "nav" if in_form => Event::Navigation,
            "activate" if in_form && matches!(control, Some(app_runtime::Control::Button(_))) => {
                Event::Activate(self.id?)
            }
            "change" if in_form => {
                let field = control?.editable()?;
                let value = self.value?;
                if value.len() > 4000 || value.contains('\0') {
                    return None;
                }
                Event::Change(field.id, value)
            }
            "copy" if in_form && matches!(control, Some(app_runtime::Control::Address(_))) => {
                Event::Copy(self.id)
            }
            "paste-address" if in_form => Event::PasteAddress,
            _ => return None,
        })
    }
}

struct Port {
    input: BufReader<Box<dyn Read>>,
    output: Box<dyn Write>,
    file_ticket: u64,
}

impl Port {
    fn exchange(&mut self, view: &Value) -> io::Result<Option<Input>> {
        serde_json::to_writer(&mut self.output, view)?;
        self.output.write_all(b"\n")?;
        self.output.flush()?;
        let mut data = Vec::new();
        if self
            .input
            .by_ref()
            .take(LIMIT)
            .read_until(b'\n', &mut data)?
            == 0
        {
            return Ok(None);
        }
        if !data.ends_with(b"\n") {
            return Err(io::Error::other("Incomplete window response"));
        }
        Ok(Some(serde_json::from_slice(&data)?))
    }
}

fn surface(desk: &Desktop, ticket: u64, copied: Option<String>) -> Value {
    let layout = desk.layout(SIZE, false);
    let mut view = json!({
        "ticket": ticket, "mode": layout.mode, "context": layout.context,
        "notice": if desk.themes.invalid() {"Invalid stored theme. Using defaults."} else {desk.notice},
        "preview":desk.themes.previewing(), "theme":desk.themes.active(),
        "instance":desk.page.instance, "navigating":desk.navigating,
        "title":desk.page.release, "kind":"list", "controls":[], "rows":[],
        "focus":0, "copied":copied
    });
    match &desk.overlay {
        Some(Overlay::Dialog(d)) => {
            if d.approval() {
                view["kind"] = json!("review");
            }
            view["title"] = json!(d.title);
            view["rows"] = json!(d.rows);
            view["focus"] = json!(d.focus);
        }
        Some(Overlay::Overview { .. }) => {
            view["kind"] = json!("review");
            view["title"] = json!("Host approval");
            view["rows"] = json!(&layout.page[1..]);
        }
        Some(Overlay::Menu(menu, focus)) => {
            view["title"] = json!(menu.title());
            view["focus"] = json!(focus);
            view["rows"] = json!(menu.entries(desk));
        }
        None => {
            let page = if desk.navigating {
                desk.nav.as_ref().unwrap_or(&desk.page)
            } else {
                &desk.page
            };
            view["instance"] = json!(page.instance);
            view["title"] = json!(page.release);
            view["focus"] = json!(page.focus);
            if let Some(g) = &page.guest {
                view["kind"] = json!("form");
                view["controls"] = json!(g.controls());
                if !desk.navigating
                    && super::super::publications::Gesture::capture(g.controls()).is_some()
                {
                    view["public_action"] = json!(20);
                }
            } else {
                view["rows"] = json!(page.rows);
            }
        }
    }
    view
}

fn drive(desk: &mut Desktop, mut port: Port) -> io::Result<()> {
    let mut interaction = Interaction::default();
    let mut copied = None;
    loop {
        desk.poll();
        desk.poll_playback();
        let ticket = interaction.show(desk, SIZE);
        let frame = surface(desk, ticket, copied.take());
        let Some(input) = port.exchange(&frame)? else {
            return Ok(());
        };
        if input.ticket != ticket {
            continue;
        }
        let Some(event) = input.event(desk) else {
            continue;
        };
        match interaction.dispatch(desk, ticket, event) {
            Response::Quit => return Ok(()),
            Response::Copied(value) => copied = Some(value),
            Response::Continue => {
                if let Some((instance, request)) = desk.file_request.take() {
                    let mut frame = surface(desk, ticket, None);
                    frame["controls"] = json!([]);
                    frame["kind"] = json!("file");
                    FILES.with(|slot| {
                        slot.replace(Some(Review {
                            port,
                            frame,
                            log: String::new(),
                            closed: false,
                        }))
                    });
                    desk.run_file_request(instance, request, true);
                    let review = FILES.with(|slot| slot.take().unwrap());
                    if review.closed {
                        return Ok(());
                    }
                    port = review.port;
                }
            }
            Response::Refresh | Response::Wait => (),
        }
    }
}

pub(super) fn run(desk: &mut Desktop, launch: bool) -> io::Result<()> {
    if !launch {
        return drive(
            desk,
            Port {
                input: BufReader::new(Box::new(io::stdin())),
                output: Box::new(io::stdout()),
                file_ticket: 1 << 63,
            },
        );
    }
    let mut child = Command::new("/usr/bin/python3")
        .args(["-I", "-B", "-c", include_str!("window.py")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let result = drive(
        desk,
        Port {
            input: BufReader::new(Box::new(child.stdout.take().unwrap())),
            output: Box::new(child.stdin.take().unwrap()),
            file_ticket: 1 << 63,
        },
    );
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait()?;
    result?;
    if !status.success() {
        return Err(io::Error::other("GTK window unavailable"));
    }
    Ok(())
}

// File operations are synchronous. Scope the active private channel to the
// host thread for the duration of run_file_request, including nested prompts.
// A closed window must never fall back to the participant's terminal input.
struct Review {
    port: Port,
    frame: Value,
    log: String,
    closed: bool,
}

thread_local! {
    static FILES: RefCell<Option<Review>> = const {RefCell::new(None)};
}

pub(in crate::desktop) fn file_log(text: std::fmt::Arguments<'_>) {
    FILES.with_borrow_mut(|slot| {
        if let Some(review) = slot {
            use std::fmt::Write;
            if review.log.len() < 256 * 1024 {
                let _ = review.log.write_fmt(text);
            }
            if review.log.len() > 256 * 1024 {
                review.closed = true;
            }
        } else {
            print!("{text}");
        }
    });
}

pub(in crate::desktop) fn file_input(question: &str, confirm: bool) -> Option<io::Result<String>> {
    FILES.with_borrow_mut(|slot| {
        slot.as_mut().map(|review| {
            if review.closed {
                return Err(io::Error::other("File review closed"));
            }
            review.port.file_ticket += 1;
            review.frame["ticket"] = json!(review.port.file_ticket);
            review.frame["rows"] = json!(review.log.lines().collect::<Vec<_>>());
            review.frame["question"] = json!(question);
            review.frame["confirm"] = json!(confirm);
            review.log.clear();
            let Some(input) = review.port.exchange(&review.frame)? else {
                review.closed = true;
                return Err(io::Error::other("Window closed"));
            };
            if input.ticket != review.port.file_ticket || input.action != "answer" {
                review.closed = input.action == "quit";
                return Err(io::Error::other("File request cancelled"));
            }
            let value = input
                .value
                .ok_or_else(|| io::Error::other("Missing answer"))?;
            if value.len() > 4096 || value.chars().any(char::is_control) {
                return Err(io::Error::other("Invalid file input"));
            }
            Ok(value.trim().into())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approvals_are_exclusive_and_bound_to_one_presentation() {
        let mut desk = Desktop::new(super::super::Home::None);
        desk.page.rows.push("A private note".into());
        desk.overlay = Some(Overlay::Overview {
            instance: desk.page.instance,
        });
        let mut gate = Interaction::default();
        let first = gate.show(&desk, SIZE);
        let before = surface(&desk, first, None);
        assert_eq!(before["kind"], "review");
        assert_eq!(before["controls"], json!([]));
        gate.dispatch(&mut desk, first, Event::Theme(ThemeAction::Toggle));
        let next = gate.show(&desk, SIZE);
        let after = surface(&desk, next, None);
        assert_eq!(before["rows"], after["rows"]);
        assert_ne!(before["theme"], after["theme"]);
        assert!(matches!(
            gate.dispatch(&mut desk, first, Event::Answer(true)),
            Response::Refresh
        ));
        assert!(desk.prompt());
        gate.dispatch(&mut desk, next, Event::Answer(false));
        assert!(!desk.prompt());
    }
}
