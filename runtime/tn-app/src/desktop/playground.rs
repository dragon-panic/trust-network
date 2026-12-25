//! One-time answers in the disposable desktop. Keep the ordinary validation,
//! permission tickets, explicit blocks and provider checks in the path.
use super::{Desktop, Event, Overlay};

fn record(log: &mut std::collections::VecDeque<String>, app: &str, action: &str) {
    log.push_front(format!("Auto-approved · {app} · {action}"));
    log.truncate(64);
}

impl Desktop {
    pub(super) fn log_permission(&mut self, action: &str) {
        let Some(guest) = &self.page.guest else {
            return;
        };
        // Never copy review rows. They can contain draft text, paths or keys.
        let app = super::App::Installed(guest.pin.clone());
        record(
            &mut self.permission_log,
            app.name(),
            &format!(
                "{action} · release {:.12}",
                guest.pin.release_digest().to_string()
            ),
        );
    }

    pub(super) fn settle_permissions(&mut self) {
        if !self.playground || self.activity.screening.is_some() {
            return;
        }
        // A feed operation can have several distinct disclosure decisions.
        // Leave any unexpected continuation for explicit review.
        for _ in 0..8 {
            let Some(Overlay::Dialog(dialog)) = &self.overlay else {
                break;
            };
            let Some(action) = dialog.playground_permission() else {
                break;
            };
            if self.page.context != self.context
                || !self
                    .page
                    .guest
                    .as_ref()
                    .is_some_and(|guest| guest.waiting() && guest.live())
            {
                break;
            }
            let Some(Overlay::Dialog(dialog)) = self.overlay.take() else {
                break;
            };
            self.log_permission(action);
            self.decide_dialog(*dialog, Event::Answer(true));
        }
    }
}

#[test]
fn playground_keeps_only_recent_approvals() {
    let mut log = Default::default();
    for n in 0..65 {
        record(&mut log, &format!("test-{n}"), "Read text");
    }
    assert_eq!(log.len(), 64);
    assert_eq!(log[0], "Auto-approved · test-64 · Read text");
    assert_eq!(log[63], "Auto-approved · test-1 · Read text");
}
