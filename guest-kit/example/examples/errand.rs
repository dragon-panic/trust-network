//! A pocket shopping list. Its only storage is the guest's private state.
include!("../../bindings.rs");
sandbox!(Errand, "../wit-host");

#[path = "../../form.rs"]
pub mod form;
use form::Part::*;

struct Errand;
const ITEM: u32 = 0;
const ADD: u32 = 17;
const EDIT: u32 = 42;

impl Guest for Errand {
    fn step(state: Vec<u8>, event: Event) -> Result<Frame, String> {
        let (mode, bytes) = state.split_first().unwrap_or((&0, &[]));
        let mut listed = *mode == 1;
        let mut item = std::str::from_utf8(bytes)
            .map_err(|_| "invalid draft")?
            .to_owned();
        match event {
            Event::Open(_) => (),
            Event::Change((ITEM, text)) if !listed => item = text,
            Event::Activate(ADD) if !listed => listed = true,
            Event::Activate(EDIT) if listed => listed = false,
            _ => return Err("control is unavailable".into()),
        }

        let mut state = vec![u8::from(listed)];
        state.extend_from_slice(item.as_bytes());
        let mut rows = vec![One(Control::Heading("Shopping".into()))];
        if listed {
            rows.push(Section(
                "Today".into(),
                vec![
                    List("Market".into(), vec![One(Control::Label(item))]),
                    One(Control::Button((EDIT, "Edit".into()))),
                ],
            ));
        } else {
            rows.push(One(Control::TextField(Field {
                id: ITEM,
                label: "Item".into(),
                value: item,
            })));
            rows.push(One(Control::Button((ADD, "Add to list".into()))));
        }
        form::frame(state, rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> Event {
        Event::Open(Start {
            available: vec![],
            request: None,
            shortcuts: vec![],
        })
    }

    #[test]
    fn an_edit_survives_reopening_and_retires_the_old_button() {
        let first = Errand::step(vec![], open()).unwrap();
        let draft = Errand::step(first.state, Event::Change((ITEM, "Café".into()))).unwrap();
        let listed = Errand::step(draft.state, Event::Activate(ADD)).unwrap();
        assert!(listed.proposal.is_none());
        assert!(listed.bindings.is_empty());
        assert!(matches!(listed.controls.as_slice(), [
            Control::Heading(_),
            Control::Group(Group { kind: GroupKind::Section, count: 3, .. }),
            Control::Group(Group { kind: GroupKind::List, count: 1, .. }),
            Control::Label(text),
            Control::Button((EDIT, _)),
        ] if text == "Café"));
        assert!(Errand::step(listed.state.clone(), Event::Activate(ADD)).is_err());
        let reopened = Errand::step(listed.state, open()).unwrap();
        let editing = Errand::step(reopened.state, Event::Activate(EDIT)).unwrap();
        assert!(matches!(&editing.controls[1], Control::TextField(field)
            if field.id == ITEM && field.value == "Café"));
    }

    #[test]
    fn target_and_field_relationships_survive_duplicate_captions() {
        let view = form::frame(
            vec![],
            vec![
                Details(
                    "Places".into(),
                    vec![
                        Navigate(
                            1,
                            Shortcut {
                                id: 2,
                                label: "Home".into(),
                            },
                        ),
                        Navigate(
                            2,
                            Shortcut {
                                id: 1,
                                label: "Home".into(),
                            },
                        ),
                    ],
                ),
                PublicFeed(
                    PublicPost {
                        draft: 0,
                        action: 7,
                        destination: "home".into(),
                    },
                    "Hello".into(),
                ),
            ],
        )
        .unwrap();
        assert!(matches!(
            view.bindings.as_slice(),
            [
                Binding::Navigate((1, 2)),
                Binding::Navigate((2, 1)),
                Binding::PublicPost(PublicPost {
                    draft: 0,
                    action: 7,
                    ..
                }),
            ]
        ));
        assert!(
            matches!(&view.controls[5], Control::Multiline(f) if f.id == 0 && f.value == "Hello")
        );
        assert!(matches!(&view.controls[6], Control::Button((7, _))));
        assert!(view.proposal.is_none());
    }

    #[test]
    fn invalid_groups_and_ambiguous_input_are_refused() {
        assert!(form::frame(vec![], vec![List("Empty".into(), vec![])]).is_err());
        let button = || One(Control::Button((0, "Open".into())));
        assert!(form::frame(vec![], vec![button(), button()]).is_err());
        let nested = |depth| (0..depth).fold(button(), |row, _| Details("".into(), vec![row]));
        assert!(form::frame(vec![], vec![nested(8)]).is_ok());
        assert!(form::frame(vec![], vec![nested(9)]).is_err());
        let rows = |count| {
            (0..count)
                .map(|_| One(Control::Label("Item".into())))
                .collect()
        };
        assert!(form::frame(vec![], rows(64)).is_ok());
        assert!(form::frame(vec![], rows(65)).is_err());
    }
}
