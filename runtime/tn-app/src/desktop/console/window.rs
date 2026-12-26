//! GTK receives the focused surface and, when available, its companion.
//! Both disappear during host reviews. Neither carries private guest state,
//! handles, proposals, credentials or a service socket.
use super::super::files::question::{Answer, Prompt};
use super::{Desktop, Event, Interaction, Response, ThemeAction};
use serde::{Deserialize, de::DeserializeOwned};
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
    #[serde(default)]
    watch: bool,
    render_ns: Option<u64>,
    id: Option<u32>,
    value: Option<String>,
}

impl Input {
    fn home_event(&self) -> Option<Event> {
        if self.value.is_some() {
            return None;
        }
        match self.action.as_str() {
            "home-activate" => Some(Event::Activate(self.id?)),
            "home-choose" => Some(Event::SelectRow(self.id? as usize)),
            _ => None,
        }
    }

    fn event(self, desk: &Desktop) -> Option<Event> {
        let view = desk.surface();
        if !view.fits() && !matches!(self.action.as_str(), "quit" | "deny" | "back" | "host") {
            return None;
        }
        let control = self
            .id
            .and_then(|id| view.controls.iter().find(|c| c.id() == Some(id)));
        let in_form = desk.overlay.is_none() && desk.networks.focus.is_none();
        Some(match self.action.as_str() {
            "quit" => Event::Quit,
            "sample" if desk.can_inspect() => {
                Event::InspectChoose(crate::desktop::inspector::Command::Tick)
            }
            "application-link" if desk.can_inspect() && desk.accepts_link() => {
                let uri = self.value?;
                if uri.len() > 4000 || uri.contains('\0') {
                    return None;
                }
                Event::ApplicationLink(uri)
            }
            "back" => Event::Back,
            "host" => Event::Host,
            "language" => Event::Language(None),
            "translation-remove" if in_form => Event::RemoveTranslation,
            "theme" => Event::Theme(ThemeAction::Toggle),
            "theme-save" => Event::Theme(ThemeAction::Save),
            "theme-cancel" => Event::Theme(ThemeAction::Cancel),
            "theme-reset" => Event::Theme(ThemeAction::Reset),
            "allow" if desk.prompt() => Event::Answer(true),
            "deny" if desk.prompt() => Event::Answer(false),
            action if desk.prompt() => desk.notes_rule(action)?,
            "choose" if !desk.prompt() => Event::SelectRow(self.id? as usize),
            "network"
                if desk.playground && desk.companion_page().is_some() && self.value.is_none() =>
            {
                Event::SelectNetwork(self.id? as usize)
            }
            "switch-page" | "close-page"
                if desk.playground && desk.companion_page().is_some() && self.value.is_none() =>
            {
                // Resolve the displayed index before polling for worker loss.
                let page = desk
                    .running_pages()
                    .into_iter()
                    .nth(self.id? as usize)
                    .filter(|p| p.movable)?;
                if self.action == "switch-page" {
                    Event::SwitchPage(page.target)
                } else {
                    Event::ReviewClose(page.target)
                }
            }
            "nav" if in_form && !desk.playground => Event::Navigation,
            "activate" if in_form && matches!(control, Some(app_runtime::Control::Button(_))) => {
                Event::Activate(self.id?)
            }
            "change" if in_form => {
                let field = control?.editable()?;
                let value = self.value?;
                if value.len() > view.max_edit_bytes || value.contains('\0') {
                    return None;
                }
                Event::Change(field.id, value)
            }
            "copy" if in_form && matches!(control, Some(app_runtime::Control::Address(_))) => {
                Event::Copy(self.id)
            }
            "paste-address" if in_form => Event::PasteInto(control?.editable()?.id),
            _ => return None,
        })
    }
}

pub(in crate::desktop) struct Port {
    input: BufReader<Box<dyn Read + Send>>,
    output: Box<dyn Write + Send>,
    file_ticket: u64,
}

impl Port {
    pub(in crate::desktop) fn progress(
        &mut self,
        panel: &crate::desktop::inspector::Frame,
        label: &str,
    ) -> io::Result<crate::desktop::inspector::Command> {
        use crate::desktop::inspector::Command;
        self.file_ticket = self
            .file_ticket
            .checked_add(1)
            .ok_or_else(|| io::Error::other("Private tickets exhausted"))?;
        let view = json!({"kind":"progress","ticket":self.file_ticket,"inspector":panel, "notice":label, "controls":[], "rows":[]});
        let Some(reply) = self.exchange::<Input>(&view)? else {
            return Ok(Command::Close);
        };
        if reply.ticket == self.file_ticket && reply.value.is_none() {
            match reply.action.as_str() {
                "inspect-choose" => {
                    if let Some(command) = reply.id.and_then(|i| panel.commands.get(i as usize)) {
                        return Ok(command.clone());
                    }
                }
                "back" => return Ok(Command::Back),
                "quit" | "inspect" => return Ok(Command::Close),
                _ => (),
            }
        }
        Ok(Command::Refresh)
    }

    fn exchange<T: DeserializeOwned>(&mut self, view: &Value) -> io::Result<Option<T>> {
        self.exchange_owned(view.clone())
    }

    fn exchange_owned<T: DeserializeOwned>(&mut self, view: Value) -> io::Result<Option<T>> {
        serde_json::to_writer(&mut self.output, &view)?;
        self.output.write_all(b"\n")?;
        self.output.flush()?;
        let mut data = Vec::new();
        let limit = if view.get("a2ui").is_some() {
            app_runtime::a2ui::MAX_WIRE_BYTES as u64
        } else {
            LIMIT
        };
        drop(view);
        if self
            .input
            .by_ref()
            .take(limit)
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
    let surface = desk.surface();
    let mut view = if surface.fits() {
        let mut view = json!(surface);
        if let Some(super::Overlay::Dialog(dialog)) = &desk.overlay
            && let Some(count) = dialog.manager_actions()
        {
            view["action_count"] = json!(count);
        }
        if let Some(super::Overlay::Menu(crate::desktop::Menu::Budget, _)) = &desk.overlay {
            view["action_count"] = json!(10);
            view["budget"] = json!(desk.capacity.budget_label());
        }
        if desk.imported.is_some() {
            view["local_form"] = json!(true);
        }
        if let Some(companion) = desk.companion() {
            view["companion"] = json!(companion);
            view["split_columns"] = json!(super::SPLIT);
            view["home_columns"] = json!(super::NAV);
        }
        if desk.prompt() {
            let choices = desk.notes_choices();
            if !choices.is_empty() {
                view["notes_choices"] = json!(choices);
            }
        }
        view
    } else {
        json!({
            "kind": "list", "title": "View too large", "controls": [], "rows": [],
            "notice": "Cancel with Back", "instance": surface.instance, "focus": 0,
            "theme": surface.theme, "preview": false, "navigating": false,
            "context": surface.context, "mode": surface.mode,
        })
    };
    if desk.playground {
        view["playground"] = json!(true);
        view["running"] = json!(desk.running_pages());
        // During exclusive interactions only host labels remain in the tray.
        if view.get("companion").is_none() {
            view["system"] = json!(
                desk.shortcuts
                    .iter()
                    .map(|app| app.name())
                    .collect::<Vec<_>>()
            );
        }
        if let Some(work) = &desk.library.work {
            view["networks"] = desk
                .networks
                .rows(work, usize::MAX)
                .map(|row| json!({"label": row.label, "current": row.current}))
                .collect::<Vec<_>>()
                .into();
        }
    }
    view["ticket"] = json!(ticket);
    view["copied"] = json!(copied);
    view
}

fn drive(desk: &mut Desktop, mut port: Port) -> io::Result<()> {
    let mut interaction = Interaction::window()?;
    let seed = u64::from_le_bytes(crypto::random().map_err(io::Error::other)?);
    port.file_ticket |= seed >> 2;
    let mut copied = None;
    loop {
        desk.poll();
        desk.check_preview();
        desk.poll_playback();
        desk.settle_permissions();
        if desk.playground {
            // Home is always a companion. Its focus is local to GTK, even
            // when Back or closing the last page reaches the desktop root.
            desk.navigating = false;
            desk.collapsed = false;
            if desk.page.kind == crate::desktop::PageKind::Host && desk.overlay.is_none() {
                desk.section(crate::desktop::PageKind::Applications);
            }
        }
        desk.sync_inspector_page();
        let ticket = interaction.show(desk, SIZE);
        let started = std::time::Instant::now();
        let mut frame = surface(desk, ticket, copied.take());
        let elapsed = started.elapsed();
        let form = frame["kind"] == "form";
        if form {
            desk.record_render("Window frame", elapsed);
        }
        frame["can_inspect"] = json!(desk.can_inspect());
        let inspector = desk.inspector_frame();
        if let Some(model) = &inspector {
            frame["inspector"] = json!(model);
        }
        #[cfg(feature = "test-interrupt")]
        let (frame, shown) = {
            let mut frame = frame;
            let shown = super::exchange::Displayed::attach(desk, &mut frame)?;
            (frame, shown)
        };
        let commands = inspector.map(|model| model.commands);
        let Some(input) = port.exchange_owned::<Input>(frame)? else {
            return Ok(());
        };
        if input.ticket != ticket {
            continue;
        }
        if form && let Some(ns) = input.render_ns {
            desk.record_widgets(ns);
        }
        let watch = input.watch;
        let (event, home) = if input.action == "inspect"
            && input.id.is_none()
            && input.value.is_none()
            && desk.can_inspect()
        {
            (Event::Inspect, false)
        } else if input.action == "inspect-choose" && input.value.is_none() {
            let Some(command) =
                commands.and_then(|model| model.into_iter().nth(input.id? as usize))
            else {
                continue;
            };
            (Event::InspectChoose(command), false)
        } else if let Some(home) = input.home_event() {
            (home, true)
        } else {
            #[cfg(feature = "test-interrupt")]
            let event = if input.action == "a2ui" && input.id.is_none() {
                shown.and_then(|s| s.submit(input.value.as_deref()?))
            } else {
                input.event(desk)
            };
            #[cfg(not(feature = "test-interrupt"))]
            let event = input.event(desk);
            let Some(event) = event else {
                continue;
            };
            (event, false)
        };
        use crate::desktop::inspector::Display;
        let dispatch = |desk: &mut Desktop| {
            if home {
                interaction.dispatch_home(desk, ticket, event)
            } else {
                interaction.dispatch(desk, ticket, event)
            }
        };
        let response = if watch {
            desk.progress = Display::Window(port);
            let response = dispatch(desk);
            let Display::Window(active) = std::mem::take(&mut desk.progress) else {
                unreachable!()
            };
            port = active;
            response
        } else {
            dispatch(desk)
        };
        match response {
            Response::Failed(err) => return Err(err),
            Response::Quit => return Ok(()),
            Response::Copied(value) => copied = Some(value),
            Response::Continue => {
                if desk.file_request.is_some() {
                    // Keep the request pending during projection so even
                    // the first file question cannot include another page.
                    let mut frame = surface(desk, ticket, None);
                    let (instance, request) = desk.file_request.take().unwrap();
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileInput {
    ticket: u64,
    action: String,
    answer: Option<Answer>,
}

pub(in crate::desktop) fn file_input(question: &Prompt<'_>) -> Option<io::Result<Answer>> {
    FILES.with_borrow_mut(|slot| {
        slot.as_mut().map(|review| {
            if review.closed {
                return Err(io::Error::other("File review closed"));
            }
            review.port.file_ticket = review
                .port
                .file_ticket
                .checked_add(1)
                .ok_or_else(|| io::Error::other("File tickets exhausted"))?;
            review.frame["ticket"] = json!(review.port.file_ticket);
            review.frame["rows"] = json!(review.log.lines().collect::<Vec<_>>());
            review.frame["question"] = json!(question);
            review.log.clear();
            let Some(input) = review.port.exchange::<FileInput>(&review.frame)? else {
                review.closed = true;
                return Err(io::Error::other("Window closed"));
            };
            if input.ticket != review.port.file_ticket || input.action != "answer" {
                review.closed = input.action == "quit";
                return Err(io::Error::other("File request cancelled"));
            }
            input
                .answer
                .ok_or_else(|| io::Error::other("Missing answer"))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::{Home, Overlay, PageKind};

    #[test]
    fn both_pages_follow_focus_but_neither_survives_a_review() {
        let mut desk = Desktop::new(Home::Demo("Sidebar".into()));
        assert!(surface(&desk, 1, None).get("companion").is_none());
        desk.section(PageKind::Resources);
        let active = surface(&desk, 2, None);
        assert_eq!(active["title"], "Resources");
        assert_eq!(active["companion"]["title"], "Sidebar");
        assert_eq!(active["companion"]["navigating"], true);
        assert_eq!(active["split_columns"], super::super::SPLIT);
        assert_eq!(active["home_columns"], super::super::NAV);
        desk.handle(Event::Navigation);
        let home = surface(&desk, 3, None);
        assert_eq!(home["title"], "Sidebar");
        assert_eq!(home["companion"]["rows"], active["rows"]);
        assert_eq!(home["companion"]["navigating"], false);
        desk.handle(Event::Back);
        assert_eq!(surface(&desk, 4, None)["companion"], active["companion"]);
        desk.handle(Event::Host);
        assert!(surface(&desk, 5, None).get("companion").is_none());
        desk.handle(Event::Back);
        desk.overlay = Some(Overlay::Overview {
            instance: desk.page.instance,
        });
        let prompt = surface(&desk, 6, None);
        assert_eq!(prompt["kind"], "review");
        assert!(prompt.get("companion").is_none());
        desk.overlay = None;
        desk.file_request = Some((
            desk.page.instance,
            app_runtime::files::FileRequest {
                action: app_runtime::files::FileAction::Browse,
                target: None,
            },
        ));
        assert!(surface(&desk, 7, None).get("companion").is_none());
    }

    #[test]
    fn a_home_click_requires_the_displayed_home_and_a_fresh_ticket() {
        let mut desk = Desktop::new(Home::Demo("Sidebar".into()));
        desk.section(PageKind::Resources);
        let mut gate = Interaction::default();
        let old = gate.show(&desk, SIZE);
        desk.start_home(Home::Demo("Shortcuts".into()));
        desk.handle(Event::Navigation);
        let row = desk
            .nav
            .as_ref()
            .unwrap()
            .rows
            .iter()
            .position(|s| s == "People")
            .unwrap();
        assert!(matches!(
            gate.dispatch_home(&mut desk, old, Event::SelectRow(row)),
            Response::Refresh
        ));
        assert!(!desk.navigating);
        assert_eq!(desk.page.kind, PageKind::Resources);
        let ticket = gate.show(&desk, SIZE);
        let input: Input = serde_json::from_value(json!({
            "ticket":ticket, "action":"home-choose", "id":row
        }))
        .unwrap();
        assert!(matches!(
            gate.dispatch_home(&mut desk, ticket, input.home_event().unwrap()),
            Response::Continue
        ));
        assert_eq!(desk.page.kind, PageKind::People);
        assert!(!desk.navigating);
        assert!(matches!(
            gate.dispatch_home(&mut desk, ticket, Event::SelectRow(row)),
            Response::Refresh
        ));
        desk.handle(Event::Back);
        assert_eq!(desk.page.kind, PageKind::Resources);
    }

    #[test]
    fn hidden_or_mismatched_home_actions_cannot_shift_focus() {
        let mut desk = Desktop::new(Home::None);
        desk.section(PageKind::Resources);
        let mut gate = Interaction::default();
        assert!(surface(&desk, 1, None).get("companion").is_none());
        let ticket = gate.show(&desk, SIZE);
        gate.dispatch_home(&mut desk, ticket, Event::SelectRow(0));
        assert!(!desk.navigating);
        desk.handle(Event::Navigation);
        assert_eq!(surface(&desk, 2, None)["companion"]["title"], "Resources");
        desk.handle(Event::Back);
        desk.start_home(Home::Demo("Sidebar".into()));
        desk.handle(Event::Navigation);
        for event in [Event::Activate(0), Event::SelectRow(usize::MAX)] {
            let ticket = gate.show(&desk, SIZE);
            assert!(matches!(
                gate.dispatch_home(&mut desk, ticket, event),
                Response::Refresh
            ));
            assert!(!desk.navigating);
        }
    }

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
        assert!(before.get("notes_choices").is_none());
        let hidden = Input {
            ticket: first,
            watch: false,
            render_ns: None,
            action: "notes-both".into(),
            id: None,
            value: None,
        };
        assert!(hidden.event(&desk).is_none());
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
