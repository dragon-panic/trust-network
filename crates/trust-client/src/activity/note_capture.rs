//! An explicitly armed, one-message desktop preview. Keep the text outside
//! both the activity snapshot and the general inspector measurements.
use super::*;
use protocol::resources::{Collection, Content, Submission};
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

const LIFETIME: Duration = Duration::from_secs(60);
const MAX_BYTES: usize = 4000;

/// Status only. A captured attempt ends collection until the participant
/// stops and explicitly arms another preview.
#[derive(Clone, Copy, Debug)]
pub struct NoteCapture {
    pub network: Id,
    pub subject: Id,
    pub release: Address,
    pub page: u64,
    pub remaining: Duration,
    pub attempt: Option<u64>,
}

pub(super) struct Window {
    status: NoteCapture,
    after: u64,
    expires: Instant,
    text: Vec<u8>,
    // Dropping the sender wakes the timer immediately on stop or eviction.
    _cancel: mpsc::Sender<()>,
}

impl Window {
    pub(super) fn attempt(&self) -> Option<u64> {
        self.status.attempt
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        crypto::wipe(&mut self.text);
    }
}

impl Buffer {
    fn preview(&mut self) -> Option<&mut Window> {
        let now = Instant::now();
        if self.note.as_ref()?.expires <= now {
            self.note = None;
            return None;
        }
        let window = self.note.as_mut()?;
        window.status.remaining = window.expires - now;
        Some(window)
    }
}

impl Capture {
    /// After explicit consent, inspect one future flushed Notes Save for
    /// this page. Only the UTF-8 note body (up to 4,000 bytes) is eligible.
    pub fn start_note_capture(
        &self,
        network: Id,
        subject: Id,
        release: Address,
        page: u64,
    ) -> bool {
        self.arm_note(network, subject, release, page, LIFETIME)
    }

    fn arm_note(
        &self,
        network: Id,
        subject: Id,
        release: Address,
        page: u64,
        duration: Duration,
    ) -> bool {
        let Ok(mut buffer) = self.0.lock() else {
            return false;
        };
        if self.1 != Source::Desktop
            || buffer.session.is_none()
            || buffer.capacity == 0
            || page == 0
            || buffer.preview().is_some()
        {
            return false;
        }
        let expires = Instant::now() + duration;
        let weak = Arc::downgrade(&self.0);
        let (cancel, timer) = mpsc::channel();
        // Purge even on an idle desktop. A late wakeup rechecks the current
        // deadline under the lock and cannot clear a newer preview.
        let worker = std::thread::Builder::new()
            .name("note-expiry".into())
            .spawn(move || {
                if timer.recv_timeout(expires.saturating_duration_since(Instant::now()))
                    == Err(mpsc::RecvTimeoutError::Timeout)
                    && let Some(capture) = weak.upgrade()
                    && let Ok(mut buffer) = capture.lock()
                {
                    buffer.preview();
                }
            });
        if worker.is_err() {
            return false;
        }
        buffer.note = Some(Window {
            status: NoteCapture {
                network,
                subject,
                release,
                page,
                remaining: duration,
                attempt: None,
            },
            after: buffer.sequence,
            expires,
            text: Vec::new(),
            _cancel: cancel,
        });
        true
    }

    pub fn note_capture(&self) -> Option<NoteCapture> {
        Some(self.0.lock().ok()?.preview()?.status)
    }

    /// Read a temporary copy only for a retained event on the selected
    /// submission. The host must discard displayed copies on stop or expiry.
    pub fn note_text(&self, event: &Event) -> Option<String> {
        let attempt = event.attempt?;
        let mut buffer = self.0.lock().ok()?;
        if !buffer.events.contains(event) {
            return None;
        }
        let window = buffer.preview()?;
        if window.attempt() != Some(attempt) {
            return None;
        }
        Some(std::str::from_utf8(&window.text).ok()?.to_owned())
    }

    /// Stop on context exit, page close or explicit clear, including when a
    /// worker still holds another reference to the old capture.
    pub fn stop_note_capture(&self) {
        if let Ok(mut buffer) = self.0.lock() {
            buffer.note = None;
        }
    }
}

impl Attempt {
    /// Called only after the checked submission has been completely flushed.
    pub(crate) fn capture_note(&self, network: Id, actor: Id, submission: &Submission) {
        let Some((action, context)) = &self.trace.0 else {
            return;
        };
        let Some(attempt) = self.entry.attempt else {
            return;
        };
        if context.guest != Some(Guest::Notes)
            || context.operation != Operation::Save
            || self.entry.operation != Operation::Submit
            || self.entry.recipient != Recipient::Ids(submission.provider)
            || !self.was_sent()
        {
            return;
        }
        let Ok(mut buffer) = action.capture.0.lock() else {
            return;
        };
        if !buffer.timings.contains_key(&attempt) || !buffer.timings.contains_key(&action.sequence)
        {
            return;
        }
        let Some(window) = buffer.preview() else {
            return;
        };
        let target = window.status;
        let body = &submission.record.body;
        if target.attempt.is_some()
            || action.sequence <= window.after
            || context.release != Some(target.release)
            || context.page != Some(target.page)
            || context.network != Some(target.network)
            || context.subject != Some(target.subject)
            || network != target.network
            || actor != target.subject
            || submission.record.issuer.id != target.subject
            || body.item.collection != Collection::named(target.subject, "notes")
            || body.schema != "personal/note/1"
        {
            return;
        }
        if let Content::Value(bytes) = &body.content
            && bytes.len() <= MAX_BYTES
            && std::str::from_utf8(bytes).is_ok()
        {
            window.text = bytes.clone();
            window.status.attempt = Some(attempt);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Result;
    use crypto::Wallet;
    use protocol::{Opening, Welcome, resources::Record};

    #[test]
    fn only_the_next_matching_flushed_note_is_visible_until_stop() -> Result<()> {
        let owner = Wallet::new()?;
        let network = Wallet::new()?.credential();
        let ids = Wallet::new()?;
        let release = Address::of(b"Notes v1");
        let other = Address::of(b"Notes v2");
        let capture = Capture::new(Source::Desktop, 128);
        let action = |release, page| {
            capture
                .action_for_release(
                    Some(Guest::Notes),
                    Some(release),
                    Operation::Save,
                    Some(network.id),
                    Some(owner.id()),
                )
                .with_page(page)
        };
        let opening = Opening::begin(network, &owner, ids.credential(), protocol::profiles::IDS)?;
        let welcome = ids.sign(Welcome {
            request: opening.request.reference()?,
            circuit: Id::new()?,
            sealed_key: crypto::deliver_key(&opening.request.body.recipient, &crypto::random()?)?,
        })?;
        let mut input = Vec::new();
        transport::send(&mut input, &serde_json::to_vec(&Ok::<_, String>(welcome))?)?;
        let mut channel = transport::Channel::open_with_dispatch(
            input.as_slice(),
            std::io::sink(),
            opening,
            None,
            || {},
            || {},
        )?;
        let mut submit = |trace: Trace, schema: &str, value: &[u8]| -> Result<Event> {
            let note = owner.sign(Record {
                item: Collection::named(owner.id(), "notes").item(Address::of(b"draft")),
                schema: schema.into(),
                revision: 1,
                content: Content::Value(value.to_owned()),
            })?;
            let mut client =
                crate::resource_channel(network, ids.credential(), &mut channel).observed(&trace);
            // The request leaves, then the reply is lost. The content was sent.
            assert!(client.submit(1, note).is_err());
            let last = capture.snapshot().events.pop().unwrap();
            assert_eq!(last.detail, Detail::Outcome(Outcome::Unknown));
            Ok(last)
        };
        let schema = "personal/note/1";
        let text = "Before sunrise\nMeet by the bridge.";
        let unarmed = submit(action(release, 5), schema, text.as_bytes())?;
        assert!(capture.note_text(&unarmed).is_none());
        let stale = action(release, 5);
        let start = || capture.start_note_capture(network.id, owner.id(), release, 5);
        assert!(start());
        assert!(!start());
        submit(stale, schema, b"started too soon")?;
        submit(action(other, 5), schema, b"other release")?;
        submit(action(release, 6), schema, b"other page")?;
        submit(
            action(release, 5).context(Id::new()?, owner.id()),
            schema,
            b"other network",
        )?;
        submit(
            action(release, 5).context(network.id, Id::new()?),
            schema,
            b"other persona",
        )?;
        submit(action(release, 5), "tn/private/1", b"wrong content type")?;
        submit(action(release, 5), schema, &[0xff])?;
        submit(action(release, 5), schema, &[b'x'; MAX_BYTES + 1])?;
        assert_eq!(capture.note_capture().unwrap().attempt, None);
        let captured = submit(action(release, 5), schema, text.as_bytes())?;
        let later = submit(action(release, 5), schema, b"another edit")?;
        assert_eq!(capture.note_capture().unwrap().attempt, captured.attempt);
        assert_eq!(capture.note_text(&captured).as_deref(), Some(text));
        assert!(capture.note_text(&later).is_none());
        let mut forged = captured.clone();
        forged.session = Id::new()?;
        assert!(capture.note_text(&forged).is_none());
        let (report, measurements) = capture.inspect();
        assert!(!format!("{measurements:?}").contains("Meet by the bridge"));
        let exported = String::from_utf8(report.encode()?)?;
        assert!(!exported.contains("Meet by the bridge"));
        assert!(!exported.contains(&serde_json::to_string(text.as_bytes())?));

        let worker = capture.clone();
        let stale = action(release, 5);
        capture.stop_note_capture();
        assert!(worker.note_text(&captured).is_none());
        assert!(start());
        submit(stale, schema, b"from old scope")?;
        assert_eq!(capture.note_capture().unwrap().attempt, None);
        let event = submit(action(release, 5), schema, &[b'x'; MAX_BYTES])?;
        assert_eq!(capture.note_text(&event).unwrap().len(), MAX_BYTES);
        for _ in 0..128 {
            capture.action(None, Operation::Save, None, None);
        }
        assert!(capture.note_capture().is_none());
        assert!(capture.note_text(&event).is_none());
        Ok(())
    }

    #[test]
    fn only_enabled_desktops_can_arm_and_idle_windows_expire() -> Result<()> {
        let network = Id::new()?;
        let subject = Id::new()?;
        let release = Address::of(b"Notes");
        for capture in [
            Capture::new(Source::Cli, 8),
            Capture::new(Source::Desktop, 0),
        ] {
            assert!(!capture.start_note_capture(network, subject, release, 1));
        }
        let capture = Capture::new(Source::Desktop, 8);
        assert!(capture.arm_note(network, subject, release, 1, Duration::from_millis(10)));
        let deadline = Instant::now() + Duration::from_secs(3);
        // Inspect storage directly so no read path can trigger expiration.
        while capture.0.lock().unwrap().note.is_some() {
            assert!(
                Instant::now() < deadline,
                "timer failed to clear the preview"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }
}
