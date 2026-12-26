//! The private window is the only renderer that can retire the plaintext
//! without leaving it in a line transcript or a terminal's scrollback.
use super::{Address, Command, Desktop, Event, Filter, Frame, Selection, Tab};
use trust_network::activity::Capture;

impl Desktop {
    fn notes_page(&self) -> Option<(Address, u64)> {
        let guest = self.page.guest.as_ref()?;
        (self.graphical
            && guest.pin.app == "Notes"
            && !self.page.suspended
            && self.library.work.as_ref()?.notes.is_some())
        .then(|| (guest.pin.release_digest(), self.page.instance))
    }

    pub(super) fn start_preview(&self, release: Address, page: u64) {
        if self.notes_page() == Some((release, page))
            && let Some(capture) = &self.library.capture
            && let (Some(network), Some(subject)) = self.library.activity_context()
        {
            capture.start_note_capture(network, subject, release, page);
        }
    }

    pub(in crate::desktop) fn stop_preview(&self) {
        if let Some(capture) = &self.library.capture {
            capture.stop_note_capture();
        }
    }

    pub(in crate::desktop) fn check_preview(&self) {
        if let Some(status) = self
            .library
            .capture
            .as_ref()
            .and_then(Capture::note_capture)
            && (self.notes_page() != Some((status.release, status.page))
                || self.library.activity_context() != (Some(status.network), Some(status.subject))
                || self.inspector.is_none())
        {
            self.stop_preview();
        }
    }
}

impl Frame {
    pub(super) fn preview(
        &mut self,
        desk: Option<&Desktop>,
        capture: &Capture,
        current: &Selection,
        selected: Option<&Event>,
    ) {
        if let Some(status) = capture.note_capture() {
            self.status.push_str(&format!(
                " · Private preview · Notes page {} · IDS Submit · {}",
                status.page,
                if status.attempt.is_some() {
                    "captured"
                } else {
                    "armed"
                }
            ));
            self.tool("Stop and clear preview", Command::StopCapture);
            if desk.is_some()
                && current.tab == Tab::Network
                && let Some(text) = selected.and_then(|e| capture.note_text(e))
            {
                self.details.push(format!(
                    "Captured request · personal/note/1 · {} UTF-8 bytes",
                    text.len()
                ));
                self.details.push(format!(
                    "  Raw text (JSON escaped) · {}",
                    serde_json::json!(text)
                ));
            }
            self.preview_ms = Some(status.remaining.as_millis() as u64);
        } else if current.tab == Tab::Network
            && let Some((release, page)) = desk.and_then(Desktop::notes_page)
            && current.filter == Filter::Release(release)
        {
            self.tool(
                &format!("Capture next Notes Submit · page {page} · 4,000 B · 60 s"),
                Command::Capture(release, page),
            );
        }
    }
}
