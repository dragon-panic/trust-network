//! Only the display travels to another thread. The adapter, rule checks,
//! pending journal and delivery remain serialized on the host thread.
use super::{Command, Desktop, Filter, Frame, Inspector, Tab};
use crate::desktop::console::window::Port;
use std::{
    io::{self, Write},
    sync::mpsc,
    time::Duration,
};

#[derive(Default)]
pub(in crate::desktop) enum Display {
    #[default]
    Quiet,
    Window(Port),
    Terminal,
    Line,
}

impl Desktop {
    // Only wrap work that cannot itself ask questions or change context.
    // A renderer ticket can navigate the projection, never the adapter.
    pub(in crate::desktop) fn watch_activity<T>(
        &mut self,
        label: &'static str,
        run: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let Some(capture) = self.library.capture.clone().filter(|_| {
            self.library.work.is_some()
                && !matches!(self.progress, Display::Quiet)
                && (!self.graphical || self.inspector.is_some())
        }) else {
            return run(self);
        };
        let context = self.library.activity_context();
        let (place, subject) = self.labels();
        let labels = (place.to_owned(), subject.to_owned());
        let mut transient = Inspector::new(
            Tab::Network,
            self.page
                .guest
                .as_ref()
                .map(|g| Filter::Release(g.pin.release_digest()))
                .unwrap_or_default(),
        );
        let mut inspector = self.inspector.take();
        let panel = inspector.as_mut().unwrap_or(&mut transient);
        let mut display = std::mem::take(&mut self.progress);
        let (done, wait) = mpsc::channel::<()>();
        let mut closed = false;
        let result = std::thread::scope(|scope| {
            // Failure to start the optional projection cannot prevent the operation.
            let _view = std::thread::Builder::new()
                .name("activity-inspector".into())
                .spawn_scoped(scope, || {
                    let wait = wait;
                    let mut timeout = Duration::from_millis(200);
                    let mut text = Text::default();
                    let mut first = true;
                    while matches!(
                        wait.recv_timeout(timeout),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    ) {
                        if first
                            && !matches!(
                                panel.current.tab,
                                Tab::Network | Tab::Permissions | Tab::Services
                            )
                        {
                            panel.navigate(Command::Tab(Tab::Network), Some(&capture));
                        }
                        first = false;
                        let mut frame =
                            panel.render(None, Some(&capture), context, (&labels.0, &labels.1));
                        frame.status.push_str(&format!(
                            " · {label} · closing this view leaves the operation running"
                        ));
                        let response = match &mut display {
                            Display::Window(port) => port.progress(&frame, label),
                            Display::Terminal => text.draw(frame, true, label),
                            Display::Line => text.draw(frame, false, label),
                            Display::Quiet => break,
                        };
                        let Ok(command) = response else { break };
                        if !panel.navigate(command, Some(&capture)) {
                            closed = true;
                            break;
                        }
                        timeout = Duration::from_millis(if matches!(display, Display::Line) {
                            500
                        } else {
                            40
                        });
                    }
                });
            let result = run(self);
            drop(done);
            result
        });
        self.progress = display;
        if closed {
            self.stop_preview();
        } else {
            self.inspector = inspector;
        }
        result
    }
}

#[derive(Default)]
struct Text {
    focus: Option<String>,
    details: usize,
}

impl Text {
    fn draw(&mut self, frame: Frame, keyboard: bool, label: &str) -> io::Result<Command> {
        use crate::desktop::console::{dimensions, printable};
        use crate::terminal::{byte, sequence};
        let (w, h) = if keyboard { dimensions()? } else { (140, 8) };
        let mut out = io::stdout().lock();
        if keyboard {
            write!(out, "\x1b[H\x1b[2J")?;
        }
        let mut line = |s: &str| writeln!(out, "{}\r", printable(s, w.saturating_sub(1)));
        let hint = if keyboard {
            "j/k select · Enter details · Esc back"
        } else {
            "in progress"
        };
        line(&format!("{label} · {hint}"))?;
        let rows = &frame.rows;
        let i = self
            .focus
            .as_ref()
            .and_then(|k| rows.iter().position(|r| r.key == *k))
            .unwrap_or(0);
        let visible = h.saturating_sub(2);
        let selected = frame.selected.is_some();
        if selected {
            for detail in frame.details.iter().skip(self.details).take(visible) {
                line(detail)?;
            }
        } else {
            for (n, row) in rows
                .iter()
                .enumerate()
                .skip(i.saturating_sub(visible / 2))
                .take(visible)
            {
                let prefix = if i == n { ">" } else { " " };
                // On a narrow terminal the status must survive clipping of
                // the recipient, encoded sizes and elapsed interval.
                if let [
                    _,
                    caller,
                    operation,
                    recipient,
                    sent,
                    received,
                    time,
                    _,
                    result,
                ] = row.cells.as_slice()
                {
                    line(&format!(
                        "{prefix} {operation} {result}  {caller}  {recipient}  {sent} / {received}  {time}"
                    ))?;
                } else {
                    line(&format!("{prefix} {}", row.cells.join(" ")))?;
                }
            }
        }
        out.flush()?;
        if !keyboard {
            return Ok(Command::Refresh);
        }
        let key = match byte(60)? {
            Some(27) => match sequence()?.as_slice() {
                b"A" => b'k',
                b"B" => b'j',
                [] => 27,
                _ => 0,
            },
            Some(k) => k,
            None => 0,
        };
        match key {
            27 => {
                if selected {
                    return Ok(Command::Back);
                }
                write!(out, "\x1b[H\x1b[2J{label}…")?;
                out.flush()?;
                return Ok(Command::Close);
            }
            10 | 13 if !selected && !rows.is_empty() => {
                self.details = 0;
                return Ok(frame.commands[rows[i].id].clone());
            }
            b'k' if selected => self.details = self.details.saturating_sub(1),
            b'j' if selected && self.details + 1 < frame.details.len() => self.details += 1,
            b'k' | b'j' => {
                let n = if key == b'k' {
                    i.saturating_sub(1)
                } else {
                    (i + 1).min(rows.len().saturating_sub(1))
                };
                self.focus = rows.get(n).map(|r| r.key.clone());
            }
            _ => (),
        }
        Ok(Command::Refresh)
    }
}
