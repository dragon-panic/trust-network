//! Ordered controls for a guest that invokes sandbox! in its parent module.
//! Keep layout local and emit ordinary tn:host@1.0.0 records.
use super::{Binding, Control, Field, Frame, Group, GroupKind, PublicPost, Shortcut};

/// Use a leaf control directly. Groups count their descendants automatically.
/// A shortcut and a public composer each supply their own action binding.
pub enum Part {
    One(Control),
    Section(String, Vec<Part>),
    List(String, Vec<Part>),
    Details(String, Vec<Part>),
    Navigate(u32, Shortcut),
    PublicFeed(PublicPost, String),
}

/// Build a frame with no proposed effect or translation references. The guest
/// can set those fields separately. The host still checks the entire frame.
pub fn frame(state: Vec<u8>, parts: Vec<Part>) -> Result<Frame, String> {
    let mut view = Frame {
        state,
        controls: vec![],
        bindings: vec![],
        messages: vec![],
        proposal: None,
    };
    append(&mut view, parts, 0)?;
    let mut ids = Vec::new();
    for control in &view.controls {
        let id = match control {
            Control::TextField(field) | Control::Address(field) | Control::Multiline(field) => {
                field.id
            }
            Control::Button((id, _)) => *id,
            _ => continue,
        };
        if ids.contains(&id) {
            return Err("duplicate control ID".into());
        }
        ids.push(id);
    }
    Ok(view)
}

fn append(view: &mut Frame, parts: Vec<Part>, depth: usize) -> Result<(), String> {
    use Part::*;
    for part in parts {
        let index = view.controls.len();
        if index >= 64 {
            return Err("too many controls".into());
        }
        let (kind, label, children) = match part {
            One(Control::Group(_)) => return Err("use an ordered group".into()),
            One(control) => {
                view.controls.push(control);
                continue;
            }
            Navigate(button, target) => {
                view.controls.push(Control::Button((button, target.label)));
                view.bindings.push(Binding::Navigate((button, target.id)));
                continue;
            }
            Section(label, children) => (GroupKind::Section, label, children),
            List(label, children) => (GroupKind::List, label, children),
            Details(label, children) => (GroupKind::Details, label, children),
            PublicFeed(post, value) => {
                if depth != 0
                    || view
                        .bindings
                        .iter()
                        .any(|b| matches!(b, Binding::PublicPost(_)))
                {
                    return Err("expected one top-level composer".into());
                }
                // The host installs the public terms and verifies the destination.
                let children = vec![
                    One(Control::Label("Public".into())),
                    One(Control::Multiline(Field {
                        id: post.draft,
                        label: "Post".into(),
                        value,
                    })),
                    One(Control::Button((post.action, "Post publicly".into()))),
                ];
                view.bindings.push(Binding::PublicPost(post));
                (GroupKind::PublicFeed, "Public feed".into(), children)
            }
        };
        if depth == 8 || children.is_empty() {
            return Err("empty or too deeply nested group".into());
        }
        view.controls.push(Control::Group(Group {
            label,
            kind,
            count: 0,
        }));
        append(view, children, depth + 1)?;
        let count = view.controls.len() - index - 1;
        if let Control::Group(group) = &mut view.controls[index] {
            group.count = count as u32;
        }
    }
    Ok(())
}
