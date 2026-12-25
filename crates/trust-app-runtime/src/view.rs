//! Flat portable controls. Parent ranges count records, so even a malformed
//! guest tree can be decoded and checked without recursive deserialization.
use crate::publications::{WorkSource, WriteWork};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum Binding {
    /// Guest button and host-supplied shortcut, respectively.
    Navigate((u32, u32)),
    PublicPost(PublicPost),
}

impl Binding {
    pub fn action(&self) -> u32 {
        match self {
            Self::Navigate((action, _)) => *action,
            Self::PublicPost(post) => post.action,
        }
    }
}

/// References into one validated view. The audience is always public.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PublicPost {
    pub action: u32,
    pub draft: u32,
    pub destination: String,
}

pub const PERSONAL_FEED: &str = "Personal feed";

/// The wire name determines a stable item key. The English name reserved
/// by the protocol stays reserved regardless of the current display language.
pub fn valid_feed_name(name: &str) -> bool {
    name.len() <= 40
        && name
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && name.trim() == name
        && !name.eq_ignore_ascii_case(PERSONAL_FEED)
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" .-_".contains(&b))
}

impl PublicPost {
    pub fn find(bindings: &[Binding]) -> Option<&Self> {
        bindings.iter().find_map(|binding| match binding {
            Binding::PublicPost(post) => Some(post),
            Binding::Navigate(_) => None,
        })
    }

    pub fn label(&self) -> Option<&str> {
        match self.destination.as_str() {
            "home" => Some(PERSONAL_FEED),
            other => other.strip_prefix("feed:").filter(|s| valid_feed_name(s)),
        }
    }

    /// Compare the proposal to the frame the participant actually activated.
    pub fn matches(&self, controls: &[Control], work: &WriteWork) -> bool {
        self.destination == work.destination
            && work.entry_id.is_empty()
            && work.name == "post"
            && work.expected == 0
            && work.publish == Some(0)
            && matches!(&work.source, WorkSource::Text(text)
                if !text.trim().is_empty() && controls.iter().any(|c|
                    matches!(c, Control::Multiline(f) if f.id == self.draft && f.value == *text)))
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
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

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub label: String,
    pub kind: GroupKind,
    /// The next count records belong to this group, including nested groups.
    pub count: u32,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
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

    fn text_len(&self) -> Option<usize> {
        let len = match self {
            Self::Label(text)
            | Self::Button((_, text))
            | Self::Status(text)
            | Self::Heading(text) => text.len(),
            Self::Group(group) => group.label.len(),
            Self::TextField(field) | Self::Multiline(field) | Self::Address(field) => {
                return (field.label.len() <= 4096 && field.value.len() <= 4096)
                    .then(|| field.label.len() + 2 + field.value.len());
            }
        };
        (len <= 4096).then_some(len)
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
    let mut has_public_feed = false;
    let mut total = 0;
    for (i, control) in controls.iter().enumerate() {
        let Some(len) = control.text_len() else {
            return false;
        };
        total += len;
        if total > 32768 || control.id().is_some_and(|id| !ids.insert(id)) {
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
                if group.kind == GroupKind::PublicFeed {
                    let children = &controls[start..start + count];
                    if has_public_feed
                        || !ends.is_empty()
                        || count != 3
                        || !children.iter().any(|c| matches!(c, Control::Label(_)))
                        || !children.iter().any(|c| matches!(c, Control::Multiline(_)))
                        || !children.iter().any(|c| matches!(c, Control::Button(_)))
                    {
                        return false;
                    }
                    has_public_feed = true;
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

/// Validate a candidate view and install host-owned public terms. Use the
/// result only on success. The instance separately checks shortcut authority
/// and any proposed effect against the previously displayed frame.
pub fn prepare_controls(controls: &mut [Control], bindings: &[Binding]) -> bool {
    if bindings.len() > controls.len() || !validate_controls(controls) {
        return false;
    }
    let mut actions = HashSet::new();
    let mut public = None;
    for binding in bindings {
        let action = binding.action();
        if !actions.insert(action)
            || !controls
                .iter()
                .any(|c| matches!(c, Control::Button((id, _)) if *id == action))
        {
            return false;
        }
        if let Binding::PublicPost(post) = binding
            && public.replace(post).is_some()
        {
            return false;
        }
    }
    let group = controls
        .iter()
        .position(|c| matches!(c, Control::Group(g) if g.kind == GroupKind::PublicFeed));
    match (group, public) {
        (None, None) => true,
        (Some(i), Some(post)) => {
            let Some(name) = post.label() else {
                return false;
            };
            // Shape validation proved there are exactly three children.
            for control in &mut controls[i..i + 4] {
                match control {
                    Control::Group(g) => g.label = name.into(),
                    Control::Label(label) => {
                        *label = "Anyone can read and keep these posts.".into()
                    }
                    Control::Multiline(field) if field.id == post.draft => {
                        field.label = "Post".into()
                    }
                    Control::Button((id, caption)) if *id == post.action => {
                        *caption = format!("Post publicly to {name}")
                    }
                    _ => return false,
                }
            }
            validate_controls(controls)
        }
        _ => false,
    }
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
        assert!(validate_controls(&[
            label(),
            group(),
            action(),
            editor(),
            label()
        ]));
        assert!(!validate_controls(&[
            self::group(4),
            group(),
            action(),
            editor(),
            label()
        ]));
    }

    fn composer() -> Vec<Control> {
        vec![
            Control::Button((2, "Save".into())),
            Control::Group(Group {
                kind: GroupKind::PublicFeed,
                count: 3,
                label: "Personal feed".into(),
            }),
            Control::Button((41, "Save".into())),
            Control::Multiline(Field {
                id: 4,
                label: "Private diary".into(),
                value: "🌹".repeat(1000),
            }),
            Control::Label("Only you can see this.".into()),
        ]
    }

    fn post(destination: &str) -> Binding {
        Binding::PublicPost(PublicPost {
            action: 41,
            draft: 4,
            destination: destination.into(),
        })
    }

    #[test]
    fn public_terms_follow_the_binding_even_after_reordering_and_duplicate_captions() {
        let mut controls = composer();
        assert!(prepare_controls(
            &mut controls,
            &[post("feed:Canal personal")]
        ));
        assert!(matches!(&controls[0], Control::Button((2, label)) if label == "Save"));
        assert!(matches!(&controls[1], Control::Group(g) if g.label == "Canal personal"));
        assert!(
            matches!(&controls[2], Control::Button((41, label)) if label == "Post publicly to Canal personal")
        );
        assert!(
            matches!(&controls[3], Control::Multiline(f) if f.label == "Post" && f.value == "🌹".repeat(1000))
        );
        assert!(
            matches!(&controls[4], Control::Label(s) if s == "Anyone can read and keep these posts.")
        );
        assert!(prepare_controls(&mut controls, &[post("home")]));
        assert!(matches!(&controls[1], Control::Group(g) if g.label == PERSONAL_FEED));
    }

    #[test]
    fn reject_missing_ambiguous_or_unrelated_bindings() {
        assert!(!prepare_controls(&mut composer(), &[]));
        assert!(!prepare_controls(&mut composer()[..1], &[post("home")]));
        assert!(!prepare_controls(
            &mut composer(),
            &[post("home"), Binding::Navigate((41, 8))]
        ));
        assert!(!prepare_controls(
            &mut composer(),
            &[post("home"), Binding::Navigate((4, 8))]
        ));
        for (action, draft) in [(2, 4), (41, 9), (41, 2), (7, 4)] {
            assert!(!prepare_controls(
                &mut composer(),
                &[Binding::PublicPost(PublicPost {
                    destination: "home".into(),
                    action,
                    draft
                })]
            ));
        }
        for bad in [
            "feed:",
            "feed:PERSONAL feed",
            "feed: a",
            "feed:a ",
            "feed:A\nB",
            "home-link",
            "feed:A/4",
        ] {
            assert!(!prepare_controls(&mut composer(), &[post(bad)]));
        }
        let mut second = composer();
        second[2] = Control::Button((8, String::new()));
        if let Control::Multiline(f) = &mut second[3] {
            f.id = 7;
        }
        let mut controls = composer();
        controls.extend(second.into_iter().skip(1));
        assert!(!validate_controls(&controls));
    }

    #[test]
    fn field_label_and_value_have_independent_limits_but_share_the_view_budget() {
        let check = |label, value| {
            validate_controls(&[Control::Multiline(Field {
                id: 3,
                label: "x".repeat(label),
                value: "y".repeat(value),
            })])
        };
        assert!(check(4096, 4096));
        assert!(!check(4097, 0));
        assert!(!check(0, 4097));

        let mut controls = composer();
        let used: usize = controls.iter().map(|c| c.text_len().unwrap()).sum();
        for chunk in vec![b'x'; 32768 - used].chunks(4096) {
            controls.push(Control::Status("x".repeat(chunk.len())));
        }
        assert!(validate_controls(&controls));
        assert!(!prepare_controls(
            &mut controls,
            &[post("feed:Canal personal")]
        ));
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
