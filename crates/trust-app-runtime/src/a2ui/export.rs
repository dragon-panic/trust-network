//! Project a translated guest view. Never accept a frame, private state or live handle here.
use super::wire::{Action, Create, Event, Label, Map, Node, Path, Text};
use super::{Error, FORMS, Form};
use crate::{Binding, Control, GroupKind, PublicPost, prepare_controls, validate_controls};

fn component_id(index: usize, control: &Control) -> String {
    match control.id() {
        Some(id) => format!("c{id}"),
        None => format!("n{index}"),
    }
}

// Native controls do not pass through the JSON reader's string checks.
fn contains_nul(control: &Control) -> bool {
    match control {
        Control::Label(text)
        | Control::Heading(text)
        | Control::Status(text)
        | Control::Button((_, text)) => text.contains('\0'),
        Control::Group(group) => group.label.contains('\0'),
        Control::Address(field) | Control::Multiline(field) | Control::TextField(field) => {
            field.label.contains('\0') || field.value.contains('\0')
        }
    }
}

// The guest counts every descendant. A2UI names only the immediate children.
fn children(controls: &[Control], start: usize, end: usize) -> Vec<String> {
    let mut ids = Vec::new();
    let mut index = start;
    while index < end {
        let control = &controls[index];
        ids.push(component_id(index, control));
        if let Control::Group(group) = control {
            index += group.count as usize;
        }
        index += 1;
    }
    ids
}

impl Form {
    /// Export the already translated controls of one admitted guest. Resolving a
    /// returned action still requires the host's original instance and ticket.
    pub fn from_guest(
        surface: &str,
        controls: &[Control],
        bindings: &[Binding],
    ) -> Result<Self, Error> {
        // Bound the clone first. prepare_controls reinstalls English public terms,
        // so validate on a copy and export the wording the participant saw.
        if surface.is_empty()
            || surface.len() > 64
            || surface.contains('\0')
            || !validate_controls(controls)
            || controls.iter().any(contains_nul)
            || !prepare_controls(&mut controls.to_vec(), bindings)
        {
            return Err(Error);
        }

        let mut data_model = Map::new();
        let mut context = Map::new();
        for field in controls.iter().filter_map(Control::editable) {
            let key = format!("f{}", field.id);
            context.insert(
                key.clone(),
                Path {
                    path: format!("/{key}"),
                },
            );
            data_model.insert(key, field.value.clone());
        }

        let mut components = vec![Node::Column {
            id: "root".into(),
            children: children(controls, 0, controls.len()),
            label: None,
        }];
        for (index, control) in controls.iter().enumerate() {
            let id = component_id(index, control);
            let literal = |id: String, text: &String| Node::Text {
                id,
                text: Text::Literal(text.clone()),
                live: None,
            };
            let node = match control {
                Control::Label(text) => literal(id, text),
                Control::Heading(text) => Node::Heading {
                    id,
                    text: text.clone(),
                },
                Control::Status(text) => Node::Status {
                    id,
                    text: text.clone(),
                },
                Control::Address(field) => Node::Address {
                    id,
                    label: field.label.clone(),
                    value: field.value.clone(),
                },
                Control::TextField(field) | Control::Multiline(field) => {
                    let variant = if matches!(control, Control::TextField(_)) {
                        "shortText"
                    } else {
                        "longText"
                    };
                    Node::TextField {
                        id,
                        label: field.label.clone(),
                        value: context[&format!("f{}", field.id)].clone(),
                        variant: variant.into(),
                    }
                }
                Control::Button((number, caption)) => {
                    let child = format!("t{number}");
                    let action = Action {
                        event: Event {
                            name: "activate".into(),
                            context: context.clone(),
                        },
                    };
                    let label = literal(child.clone(), caption);
                    let button = match bindings.iter().find(|b| b.action() == *number) {
                        Some(Binding::Navigate((_, target))) => Node::Shortcut {
                            id,
                            child,
                            action,
                            target: *target,
                        },
                        _ => Node::Button { id, child, action },
                    };
                    components.push(button);
                    label
                }
                Control::Group(group) => {
                    let start = index + 1;
                    let children = children(controls, start, start + group.count as usize);
                    let label = (!group.label.is_empty()).then(|| Label {
                        label: group.label.clone(),
                    });
                    match group.kind {
                        GroupKind::Section => Node::Column {
                            id,
                            children,
                            label,
                        },
                        GroupKind::List => Node::List {
                            id,
                            children,
                            label,
                        },
                        GroupKind::Details => Node::Details {
                            id,
                            children,
                            label,
                        },
                        GroupKind::PublicFeed => {
                            let post = PublicPost::find(bindings).ok_or(Error)?;
                            Node::PublicFeed {
                                id,
                                children,
                                label,
                                draft: format!("c{}", post.draft),
                                action: format!("c{}", post.action),
                                destination: post.destination.clone(),
                            }
                        }
                    }
                }
            };
            components.push(node);
        }
        let mut form = Form::create(
            "1.0".into(),
            Create {
                surface_id: surface.into(),
                catalog_id: FORMS.into(),
                components,
                send_data_model: false,
                data_model,
            },
            true,
        )?;
        form.assign_guest_ids(controls)?;
        Ok(form)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Field, Group};
    use serde_json::{Value, json};

    fn field(id: u32, label: &str, value: &str) -> Field {
        Field {
            id,
            label: label.into(),
            value: value.into(),
        }
    }

    fn group(kind: GroupKind, count: u32, label: &str) -> Control {
        Control::Group(Group {
            kind,
            count,
            label: label.into(),
        })
    }

    fn round_trip(surface: &str, controls: &[Control], bindings: &[Binding]) -> Value {
        let form = Form::from_guest(surface, controls, bindings).unwrap();
        assert_eq!(json!(form.controls()), json!(controls));
        assert_eq!(form.bindings(), bindings);
        let bytes = form.export().unwrap();
        let message: Value = serde_json::from_slice(&bytes).unwrap();
        // A fresh consumer has no guest handle table. The presentation must
        // still agree, including the external IDs and declared action context.
        let imported = Form::parse(&bytes).unwrap();
        let exported: Value = serde_json::from_slice(&imported.export().unwrap()).unwrap();
        assert_eq!(message, exported);
        message
    }

    #[test]
    fn notes_matches_the_independent_capture_and_trace() {
        let native: Value = serde_json::from_str(include_str!(
            "../../../../guest-kit/compat/a2ui/notes/native.json"
        ))
        .unwrap();
        let trace: Value = serde_json::from_str(include_str!(
            "../../../../guest-kit/compat/a2ui/notes/trace.json"
        ))
        .unwrap();
        // A newly introduced group may follow its children in the definitions
        // array. Compare by ID, retaining every ordered children array.
        fn by_id(mut message: Value) -> Value {
            message["createSurface"]["components"]
                .as_array_mut()
                .unwrap()
                .sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
            message
        }
        let mut expected = Form::parse(&serde_json::to_vec(&trace["initial"]).unwrap()).unwrap();
        let mut updates = trace["updates"].as_array().unwrap().iter();
        for (stage, count) in [("initial", 0), ("edited", 2), ("denied", 1)] {
            for _ in 0..count {
                expected
                    .update(&serde_json::to_vec(updates.next().unwrap()).unwrap())
                    .unwrap();
            }
            let controls: Vec<Control> = serde_json::from_value(native[stage].clone()).unwrap();
            let exported = round_trip("notebook", &controls, &[]);
            let merged = serde_json::from_slice(&expected.export().unwrap()).unwrap();
            assert_eq!(by_id(exported), by_id(merged), "{stage}");
        }
        assert!(updates.next().is_none());
    }

    #[test]
    fn nested_spans_zero_and_public_terms_survive_translation() {
        let controls = [
            group(GroupKind::Section, 5, ""),
            group(GroupKind::List, 3, "Éléments"),
            group(GroupKind::Details, 1, "Adresse"),
            Control::Address(field(u32::MAX, "Copier", "tn:example/press%20office")),
            Control::TextField(field(0, "Nom", "Léa")),
            Control::Button((1, "Ouvrir".into())),
            group(GroupKind::PublicFeed, 3, "Fil personnel"),
            Control::Button((8, "Publier".into())),
            Control::Multiline(field(7, "Texte", "Une ligne\nثمّ أخرى")),
            Control::Label("Visible par tous".into()),
        ];
        let bindings = [
            Binding::Navigate((1, 0)),
            Binding::PublicPost(PublicPost {
                action: 8,
                draft: 7,
                destination: "home".into(),
            }),
        ];
        let message = round_trip("007", &controls, &bindings);
        let body = &message["createSurface"];
        let nodes = &body["components"];
        assert_eq!(nodes[0]["children"], json!(["n0", "n6"]));
        assert_eq!(nodes[1]["children"], json!(["n1", "c1"]));
        assert_eq!(nodes[2]["children"], json!(["n2", "c0"]));
        assert_eq!(nodes[3]["children"], json!(["c4294967295"]));
        assert_eq!(nodes[6]["component"], "Shortcut");
        assert_eq!(nodes[6]["target"], 0);
        assert_eq!(nodes[8]["@accessibility"]["label"], "Fil personnel");
        assert_eq!(nodes[8]["actionId"], "c8");
        assert_eq!(nodes[8]["draftId"], "c7");
        assert_eq!(
            nodes[9]["action"]["event"]["context"],
            json!({
                "f0": {"@path": "/f0"}, "f7": {"@path": "/f7"},
            })
        );
        assert!(Form::from_guest("007", &controls, &bindings[..1]).is_err());
        assert!(
            Form::from_guest(
                "007",
                &controls,
                &[Binding::Navigate((0, 0)), bindings[1].clone()]
            )
            .is_err()
        );
    }

    #[test]
    fn largest_frames_include_escaping_and_synthetic_nodes() {
        let mut buttons: Vec<_> = (0..64)
            .map(|i| Control::Button((i, "\u{0001}".repeat(512))))
            .collect();
        let message = round_trip(&"s".repeat(64), &buttons, &[]);
        assert_eq!(
            message["createSurface"]["components"]
                .as_array()
                .unwrap()
                .len(),
            129
        );
        assert!(Form::from_guest(&"s".repeat(65), &buttons, &[]).is_err());
        buttons[0] = Control::Button((0, "x".repeat(513)));
        assert!(Form::from_guest("s", &buttons, &[]).is_err());
        buttons[0] = Control::Button((0, String::new()));
        buttons.push(Control::Status(String::new()));
        assert!(Form::from_guest("s", &buttons, &[]).is_err());

        let mut nested: Vec<_> = (1..=8)
            .rev()
            .map(|n| group(GroupKind::Section, n, ""))
            .collect();
        nested.push(Control::Multiline(field(
            0,
            &"x".repeat(4096),
            &"🌹".repeat(1024),
        )));
        round_trip("s", &nested, &[]);
        nested.insert(0, group(GroupKind::List, 9, ""));
        assert!(Form::from_guest("s", &nested, &[]).is_err());
    }

    #[test]
    fn generated_field_and_button_partitions_preserve_all_reading_orders() {
        for fields in 0..=64 {
            let controls: Vec<_> = (0..64)
                .map(|i| {
                    let id = u32::MAX - i;
                    if i < fields {
                        Control::TextField(field(id, "Same", ""))
                    } else {
                        Control::Button((id, "Same".into()))
                    }
                })
                .collect();
            round_trip("7", &controls, &[]);
        }
        round_trip("empty", &[], &[]);
    }
}
