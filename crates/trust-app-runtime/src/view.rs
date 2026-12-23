//! Flat portable controls. Parent ranges count records, so even a malformed
//! guest tree can be decoded and checked without recursive deserialization.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub id: u32,
    pub label: String,
    pub value: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupKind {
    Section,
    List,
    Details,
    /// A candidate public action. The host must bind the displayed field,
    /// destination and action to a matching gesture and admitted proposal.
    PublicFeed,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub label: String,
    pub kind: GroupKind,
    /// The next count records belong to this group, including nested groups.
    pub count: u32,
}

#[derive(Serialize, Deserialize)]
pub enum Control {
    Label(String),
    TextField(Field),
    Button((u32, String)),
    Address(Field),
    Multiline(Field),
    Status(String),
    Heading(String),
    Group(Group),
}

impl Control {
    /// A focus target. Address focus permits a host copy, never guest activation.
    pub fn id(&self) -> Option<u32> {
        match self {
            Self::Label(_) | Self::Heading(_) | Self::Status(_) | Self::Group(_) => None,
            Self::TextField(field) | Self::Multiline(field) | Self::Address(field) => {
                Some(field.id)
            }
            Self::Button((id, _)) => Some(*id),
        }
    }

    pub fn editable(&self) -> Option<&Field> {
        match self {
            Self::TextField(field) | Self::Multiline(field) => Some(field),
            _ => None,
        }
    }

    fn text_len(&self) -> usize {
        match self {
            Self::Label(text)
            | Self::Button((_, text))
            | Self::Status(text)
            | Self::Heading(text) => text.len(),
            Self::Group(group) => group.label.len(),
            Self::TextField(field) | Self::Multiline(field) | Self::Address(field) => {
                field.label.len() + 2 + field.value.len()
            }
        }
    }
}

/// Check the entire view before installing its state or considering its effect.
/// A displayable address is untrusted text. Opening it requires a separate decision.
pub fn validate_controls(controls: &[Control]) -> bool {
    if controls.len() > 64 {
        return false;
    }
    let mut ids = HashSet::new();
    let mut ends = Vec::new();
    let mut total = 0;
    for (i, control) in controls.iter().enumerate() {
        let len = control.text_len();
        total += len;
        if len > 4096 || total > 32768 || control.id().is_some_and(|id| !ids.insert(id)) {
            return false;
        }
        while ends.last() == Some(&i) {
            ends.pop();
        }
        match control {
            Control::Group(group) => {
                let limit = ends.last().copied().unwrap_or(controls.len());
                let start = i + 1;
                let count = group.count as usize;
                if ends.len() == 8 || count == 0 || count > limit - start {
                    return false;
                }
                if group.kind == GroupKind::PublicFeed
                    && (i != 0
                        || !matches!(
                            &controls[start..start + count],
                            [Control::Label(_), Control::Multiline(_), Control::Button(_)]
                        ))
                {
                    return false;
                }
                ends.push(start + count);
            }
            Control::Address(field)
                if field.value.is_empty() || !field.value.bytes().all(|b| b.is_ascii_graphic()) =>
            {
                return false;
            }
            _ => {}
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(count: u32) -> Control {
        Control::Group(Group {
            label: "Post".into(),
            kind: GroupKind::Section,
            count,
        })
    }

    #[test]
    fn only_a_complete_public_composer_can_claim_the_group_role() {
        let group = || {
            Control::Group(Group {
                label: "Garden".into(),
                kind: GroupKind::PublicFeed,
                count: 3,
            })
        };
        let label = || Control::Label("Public".into());
        let editor = || {
            Control::Multiline(Field {
                label: "Post".into(),
                value: "Draft".into(),
                id: 1,
            })
        };
        let action = || Control::Button((2, "Publish".into()));
        assert!(validate_controls(&[group(), label(), editor(), action()]));
        assert!(!validate_controls(&[group(), label(), label(), action()]));
        assert!(!validate_controls(&[
            label(),
            group(),
            label(),
            editor(),
            action()
        ]));
    }

    #[test]
    fn groups_must_fit_inside_the_parent_and_depth_limit() {
        let label = || Control::Label(String::new());
        assert!(validate_controls(&[
            group(2),
            group(1),
            label(),
            group(1),
            label()
        ]));
        assert!(!validate_controls(&[group(2), group(2), label(), label()]));
        assert!(!validate_controls(&[group(0), label()]));
        assert!(!validate_controls(&[group(u32::MAX), label()]));

        let mut nested = (1..=8).rev().map(group).collect::<Vec<_>>();
        nested.push(label());
        assert!(validate_controls(&nested));
        nested.insert(0, group(9));
        assert!(!validate_controls(&nested));
    }

    #[test]
    fn text_budgets_count_utf8_bytes_and_all_nodes() {
        let mut controls: Vec<_> = (0..64).map(|_| Control::Heading(String::new())).collect();
        assert!(validate_controls(&controls));
        controls.push(Control::Status(String::new()));
        assert!(!validate_controls(&controls));

        let mut page: Vec<_> = (0..8).map(|_| Control::Status("🌹".repeat(1024))).collect();
        assert!(validate_controls(&page));
        page.push(Control::Label("x".into()));
        assert!(!validate_controls(&page));
        assert!(!validate_controls(&[Control::Heading("🌹".repeat(1025))]));
    }

    #[test]
    fn address_cannot_alias_a_button_or_embed_whitespace_and_control_codes() {
        let address = |value: &str| {
            Control::Address(Field {
                id: 24,
                label: "Feed".into(),
                value: value.into(),
            })
        };
        for invalid in ["", "x y", "x\n", "x\x7f", "x\x1b[7m", "xé"] {
            assert!(!validate_controls(&[address(invalid)]));
        }
        let link = format!("ids://example/{}?schema=tn/publication/1", "0".repeat(64));
        assert!(validate_controls(&[address(&link)]));
        assert!(!validate_controls(&[
            address(&link),
            Control::Button((24, "Open".into()))
        ]));
        let json = serde_json::to_value(address(&link)).unwrap();
        assert_eq!(json["Address"]["value"], link);
        assert!(serde_json::from_str::<Control>(r#"{"Approval":"yes"}"#).is_err());
    }
}
