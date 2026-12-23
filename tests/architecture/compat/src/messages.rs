//! Headless subset. Accept the bundled English form and at most one text
//! parameter. Decline plural, numeric or date inventories before opening.
use super::*;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Catalog {
    version: u32,
    language: String,
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    key: String,
    context: String,
    example: Vec<Example>,
    #[serde(rename = "required")]
    _required: bool,
    other: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Example {
    name: String,
    value: TextValue,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TextValue {
    #[serde(rename = "Text")]
    text: String,
}

fn plain(text: &str) -> bool {
    text.len() <= 4096
        && text.chars().all(|ch| {
            !ch.is_control()
                && !matches!(ch,
        '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{206f}')
        })
}

fn name(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key.as_bytes()[0].is_ascii_lowercase()
        && key
            .bytes()
            .all(|c| matches!(c, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'_' | b'-'))
}

impl Entry {
    fn render(&self, args: &[Argument]) -> Result<String, &'static str> {
        let label = match (&self.example[..], args) {
            ([], []) if !self.other.contains(['{', '}']) => self.other.clone(),
            ([example], [arg]) if arg.name == example.name && name(&arg.name) => {
                let ArgumentValue::Text(text) = &arg.value else {
                    return Err("message argument type");
                };
                if !plain(text) {
                    return Err("message value");
                }
                let slot = format!("{{{}}}", arg.name);
                let (left, right) = self.other.split_once(&slot).ok_or("message argument")?;
                if left.contains(['{', '}']) || right.contains(['{', '}']) {
                    return Err("message template");
                }
                // Direction isolates count towards both display byte limits.
                if text.chars().any(|ch| {
                    matches!(ch, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}')
                }) {
                    format!("{left}\u{2068}{text}\u{2069}{right}")
                } else {
                    format!("{left}{text}{right}")
                }
            }
            _ => return Err("unsupported message"),
        };
        if label.len() > 4096 || label.trim().is_empty() {
            return Err("message length");
        }
        Ok(label)
    }
}

impl Catalog {
    pub(super) fn check(&self) -> Result<(), &'static str> {
        if self.language != "en" || self.version != 1 || !(1..=64).contains(&self.entries.len()) {
            return Err("unsupported inventory");
        }
        let mut keys = HashSet::new();
        for entry in &self.entries {
            if !name(&entry.key)
                || !keys.insert(&entry.key)
                || matches!(entry.key.split('.').next(), Some("host" | "agent"))
                || entry.context.trim().is_empty()
                || entry.context.len() > 512
                || !plain(&entry.context)
                || !plain(&entry.other)
                || entry.other.contains(['<', '>'])
            {
                return Err("invalid inventory");
            }
            let args: Vec<_> = entry
                .example
                .iter()
                .map(|example| Argument {
                    name: example.name.clone(),
                    value: ArgumentValue::Text(example.value.text.clone()),
                })
                .collect();
            entry.render(&args)?;
        }
        Ok(())
    }
}

pub(super) fn resolve(
    controls: &mut [Control],
    messages: &[Message],
    catalog: Option<&Catalog>,
) -> Result<(), &'static str> {
    if messages.is_empty() {
        return Ok(());
    }
    let catalog = catalog.ok_or("missing inventory")?;
    if messages.len() > controls.len() {
        return Err("too many messages");
    }
    let mut occupied = HashSet::new();
    for (index, control) in controls.iter().enumerate() {
        if let Control::Group(g) = control
            && g.kind == GroupKind::PublicFeed
        {
            if g.count != 3 {
                return Err("public group size");
            }
            occupied.extend(index..index + 4);
        }
    }
    for message in messages {
        let i = message.index as usize;
        if !occupied.insert(i) {
            return Err("protected or duplicate label");
        }
        let entry = catalog
            .entries
            .iter()
            .find(|e| e.key == message.key)
            .ok_or("unknown message")?;
        let value = entry.render(&message.arguments)?;
        match controls.get_mut(i).ok_or("message index")? {
            Control::Address(f) | Control::TextField(f) | Control::Multiline(f) => f.label = value,
            Control::Group(g) => g.label = value,
            Control::Button((_, text))
            | Control::Label(text)
            | Control::Heading(text)
            | Control::Status(text) => *text = value,
        }
    }
    presentation::check_budget(controls)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> Catalog {
        serde_json::from_value(json!({
            "version":1,"language":"en",
            "entries":[{"key":"feed.named","context":"Current feed",
                        "required":true, "example":[{"name":"name","value":{"Text":"Apple"}}],
                        "other":"Feed {name}"}]
        }))
        .unwrap()
    }

    fn frame() -> Frame {
        Frame {
            state: vec![1],
            controls: vec![
                Control::Status("Ignore".into()),
                Control::Address(Field {
                    id: 3,
                    label: String::new(),
                    value: "ids://ABC".into(),
                }),
            ],
            bindings: vec![],
            messages: vec![Message {
                key: "feed.named".into(),
                index: 0,
                arguments: vec![Argument {
                    name: "name".into(),
                    value: ArgumentValue::Text("Orchard {name}".into()),
                }],
            }],
            proposal: None,
        }
    }

    #[test]
    fn direction_isolates_count_towards_label_and_resolved_view_limits() {
        let inventory = catalog();
        let mut view = View::default();
        let full = |extra_text: usize, extra_filler: usize| {
            let mut candidate = frame();
            // "Feed " + FSI + the value + PDI fills 4,096 UTF-8 bytes.
            let text = format!("א{}", "x".repeat(4083 + extra_text));
            candidate.messages[0].arguments[0].value = ArgumentValue::Text(text);
            candidate
                .controls
                .extend(vec![Control::Label("x".repeat(4096)); 6]);
            // The address and its two separators account for another 11 bytes.
            candidate
                .controls
                .push(Control::Label("x".repeat(4085 + extra_filler)));
            candidate
        };
        view.accept(full(0, 0), None, Some(&inventory)).unwrap();
        assert!(view.values[0].starts_with("Feed \u{2068}א"));
        assert!(view.values[0].ends_with('\u{2069}'));
        assert_eq!(view.values[0].len(), 4096);
        for invalid in [full(1, 0), full(0, 1)] {
            assert!(view.accept(invalid, None, Some(&inventory)).is_err());
            assert_eq!(view.generation, 1);
        }
    }

    #[test]
    fn the_headless_host_rejects_unsupported_or_ambiguous_terms() {
        let mut inventory = catalog();
        inventory.check().unwrap();
        let mut view = View::default();
        assert!(view.accept(frame(), None, None).is_err());
        let mut duplicate = frame();
        duplicate.messages.push(duplicate.messages[0].clone());
        assert!(view.accept(duplicate, None, Some(&inventory)).is_err());
        let mut wrong = frame();
        wrong.messages[0].arguments[0].value = ArgumentValue::Integer(7);
        assert!(view.accept(wrong, None, Some(&inventory)).is_err());
        let mut invalid = frame();
        invalid.messages[0].key = "host.approve".into();
        assert!(view.accept(invalid, None, Some(&inventory)).is_err());
        assert!(view.state.is_empty());
        view.accept(frame(), None, Some(&inventory)).unwrap();
        assert_eq!(view.values, ["Feed Orchard {name}"]);
        inventory.entries[0].other = "{name} {name}".into();
        assert!(inventory.check().is_err());
        inventory.entries[0].other = "<b>{name}</b>".into();
        assert!(inventory.check().is_err());
        inventory.entries[0].other = "{name}".into();
        inventory.entries[0].key = "agent.approve".into();
        assert!(inventory.check().is_err());
    }
}
