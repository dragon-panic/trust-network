use super::{Action::*, *};
use crate::render;

fn views(h: &Host) -> [String; 3] {
    [
        render::line(h),
        render::screen(h, 26, 9).join("\n"),
        render::screen(h, 90, 15).join("\n"),
    ]
}

fn idle(h: &Host, starts: u64) {
    assert!(!h.confirming() && h.presenter.session.is_none());
    for text in views(h) {
        assert!(text.contains(&format!("Starts {starts}")), "{text}");
        assert!(!text.contains("Playing") && !text.contains("Host approval"));
    }
}

#[test]
fn a_redraw_cannot_start_or_retarget_a_session() {
    let mut h = Host::new();
    let first = h.activation();
    h.handle(Next);
    let second = h.activation();
    h.handle(Redraw);
    h.activate(first);
    h.activate(Activation {
        control: 99,
        ..second
    });
    h.activate(Host::new().activation());
    idle(&h, 0);
    assert_eq!(h.activation(), second);
    h.activate(second);
    for text in views(&h) {
        assert!(text.contains("Play local item 2?"));
        assert!(!text.contains("The ferry"));
    }
    h.handle(Decide(true));
    h.handle(Tick(12));
    h.handle(Pause);
    h.handle(Tick(500));
    for text in views(&h) {
        assert!(text.contains("Paused 00:12 / 04:00"));
    }
    h.handle(Resume);
    let session = h.presenter.session.as_ref().unwrap();
    assert_eq!(session.item, second.item);
    let id = session.id;
    h.handle(Stop);
    h.activate(second);
    h.handle(Decide(true));
    h.feedback(Event::Playback(id, Playback::Playing));
    idle(&h, 1);
    for text in views(&h) {
        assert!(text.contains("> 2  The ferry"));
    }
    h.handle(Play);
    h.handle(Decide(true));
    h.feedback(Event::Playback(id, Playback::Stopped));
    assert_ne!(h.presenter.session.as_ref().unwrap().id, id);
    h.handle(Tick(u32::MAX));
    idle(&h, 2);
    assert_eq!(h.notice, "Ended");
}

#[test]
fn refusal_consumes_the_activation_even_after_recovery() {
    let mut h = Host::new();
    let original = h.activation();
    h.activate(original);
    h.handle(Decide(false));
    h.activate(original);
    idle(&h, 0);
    h.handle(ToggleAvailability);
    let unavailable = h.activation();
    h.activate(unavailable);
    idle(&h, 0);
    h.handle(ToggleAvailability);
    h.activate(unavailable);
    h.handle(Decide(true));
    idle(&h, 0);
    h.handle(Play);
    h.handle(Decide(true));
    assert_eq!(h.presenter.starts, 1);
}

#[test]
fn reissuing_the_same_row_does_not_restore_approval() {
    let mut h = Host::new();
    let old = h.activation();
    h.handle(Play);
    h.handle(Refresh);
    assert_ne!(old.item, h.view.current().item);
    h.activate(old);
    h.handle(Decide(true));
    idle(&h, 0);
    h.handle(Play);
    h.handle(Decide(true));
    let id = h.presenter.session.as_ref().unwrap().id;
    h.handle(Switch);
    h.feedback(Event::Playback(id, Playback::Playing));
    idle(&h, 1);
    h.handle(Choose(2));
    for text in views(&h) {
        assert!(text.contains("> 3  Wood thrush"));
    }
    h.handle(Play);
    h.handle(Decide(true));
    h.handle(Exit);
    assert!(h.source.is_empty());
    h.feedback(Event::Playback(id, Playback::Playing));
    idle(&h, 2);
}

#[test]
fn reject_substituted_items_and_invalid_controls_before_replacing_the_view() {
    let good = Host::new().view;
    for fault in 0..6 {
        let mut h = Host::new();
        let good = h.view.clone();
        let action = h.activation();
        let mut reply = script::step(Some(&good), Event::Activate(action.control)).unwrap();
        match fault {
            0 => reply.present = Some(good.rows[1].item),
            1 => reply.view.rows[1] = good.rows[0].clone(),
            2 => reply.view.button.0 = good.selected,
            3 => reply.view.selected = 200,
            4 => reply.view.selected = good.rows[1].id,
            _ => reply.view.heading = "a".repeat(65536),
        }
        h.commit(Some(reply), good.selected, Some(action));
        assert_eq!(h.view, good);
        h.activate(action);
        idle(&h, 0);
        assert!(h.failed());
        assert_eq!(h.notice, "Application stopped");
    }
    assert!(script::step(Some(&good), Event::Select(200)).is_none());
    assert!(script::step(Some(&good), Event::Activate(200)).is_none());
}

#[test]
fn a_request_in_open_selection_or_feedback_is_never_consent() {
    let h = Host::new();
    for event in [
        Event::Open(&h.source, "Library"),
        Event::Select(2),
        Event::Playback(1, Playback::Paused),
    ] {
        let mut reply = script::step(Some(&h.view), event).unwrap();
        reply.present = Some(reply.view.current().item);
        let selected = reply.view.selected;
        assert!(validate(Some(reply), &h.source, selected, None).is_none());
    }
}

#[test]
fn hostile_labels_stay_inside_the_app_rows() {
    let mut h = Host::new();
    let label = "bad\x1b[2J\r\n\x07\u{202e}Host";
    h.source[0].label = label.into();
    h.view.rows[0].label = label.into();
    for text in views(&h) {
        assert!(text.contains(r"bad\u{1b}"));
        assert!(!text.contains(['\x1b', '\r', '\x07', '\u{202e}']));
        assert!(!text.lines().next().unwrap().contains("bad"));
        assert!(!text.lines().last().unwrap().contains("bad"));
    }
    assert!(render::line(&h).contains(r"\u{202e}"));
    h.handle(Play);
    for text in views(&h) {
        assert!(text.contains("Host approval") && !text.contains("bad"));
    }
}

#[test]
fn losing_the_model_expires_approval_and_playback_before_restart() {
    for approved in [false, true] {
        let mut h = Host::new();
        h.handle(Next);
        h.handle(Play);
        let activation = h.pending.unwrap();
        let session = if approved {
            h.handle(Decide(true));
            h.presenter.session.as_ref().unwrap().id
        } else {
            0
        };
        let last = h.view.clone();
        h.commit(None, last.selected, None);
        for action in [Decide(true), Switch, ToggleAvailability, Play, Next] {
            h.handle(action);
            assert_eq!(h.view, last);
            assert!(h.failed());
            idle(&h, u64::from(approved));
        }
        h.handle(Refresh);
        h.handle(Next);
        assert_ne!(last.current().item, h.view.current().item);
        h.activate(activation);
        h.handle(Decide(true));
        h.feedback(Event::Playback(session, Playback::Playing));
        idle(&h, u64::from(approved));
    }
}
