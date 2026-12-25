use super::*;

fn open(state: Vec<u8>) -> Frame {
    App::step(
        state,
        Event::Open(Start {
            available: vec![Feature::Text, Feature::Library],
            request: None,
            shortcuts: vec![],
        }),
    )
    .unwrap()
}

fn listed() -> Frame {
    let initial = open(vec![]);
    assert!(initial.proposal.is_none());
    let pending = App::step(initial.state, Event::Activate(11)).unwrap();
    assert!(matches!(pending.proposal, Some(Effect::ListItems)));
    let rows = [17, 42]
        .into_iter()
        .map(|token| Entry {
            target: item(token),
            label: "Orchard".into(),
        })
        .collect();
    App::step(pending.state, Event::Reply(Outcome::Entries(rows))).unwrap()
}

#[test]
fn editing_closes_the_list_and_recovery_keeps_the_draft() {
    let frame = listed();
    assert!(matches!(
        frame.controls.as_slice(),
        [Control::Group(list), Control::Button((100, _)), Control::Button((101, _)), ..]
            if list.kind == GroupKind::List && list.count == 2
    ));
    assert!(frame.controls.iter().any(
        |c| matches!(c, Control::Multiline(field) if field.id == 7 && field.value.is_empty())
    ));
    let edited = App::step(frame.state, Event::Change((7, "Rose".into()))).unwrap();
    assert!(
        !edited
            .controls
            .iter()
            .any(|c| matches!(c, Control::Button((100.., _))))
    );
    assert!(App::step(edited.state.clone(), Event::Activate(100)).is_err());
    let recovered = open(edited.state);
    assert!(recovered.proposal.is_none());
    let confirm = App::step(recovered.state, Event::Activate(11)).unwrap();
    assert!(confirm.proposal.is_none());
    let kept = App::step(confirm.state, Event::Activate(13)).unwrap();
    let save = App::step(kept.state, Event::Activate(9)).unwrap();
    assert!(matches!(save.proposal,
        Some(Effect::SaveText(write)) if write.previous.is_none() && write.value == "Rose"));
}

#[test]
fn only_a_successful_read_selects_the_revision_target() {
    let request = App::step(listed().state, Event::Activate(101)).unwrap();
    assert!(matches!(request.proposal, Some(Effect::ReadText(target)) if target.token == 42));
    for (reply, expected) in [
        (Outcome::Refused(Refusal::Denied), None),
        (Outcome::Content("Old text".into()), Some(42)),
    ] {
        let view = App::step(request.state.clone(), Event::Reply(reply)).unwrap();
        let edited = App::step(view.state, Event::Change((7, "New text".into()))).unwrap();
        let save = App::step(edited.state, Event::Activate(9)).unwrap();
        let Some(Effect::SaveText(write)) = save.proposal else {
            panic!("missing save");
        };
        assert_eq!(write.previous.map(|target| target.token), expected);
    }
}
