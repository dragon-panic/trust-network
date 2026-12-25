//! Interpret a consumer's action against exactly the guest projection it saw.
use super::{Control, Error, Form, Map, Node, Result, decode};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Returned {
    version: String,
    action: Action,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Action {
    surface_id: String,
    source_component_id: String,
    name: String,
    timestamp: String,
    context: Map<String>,
}

/// A proposed sequence of committed edits followed by a possible activation.
/// The caller must recheck the displayed frame after *each* committed edit.
pub struct Submission {
    pub changes: Vec<(u32, String)>,
    pub button: u32,
}

impl Form {
    /// Accept only the event and fields declared by this particular guest export.
    /// Neither a consumer's timestamp nor a component ID authenticates its origin.
    pub fn submission(&self, bytes: &[u8]) -> Result<Submission> {
        let Returned {
            version,
            action: input,
        } = decode(bytes)?;
        if version != "1.0"
            || input.surface_id != self.surface
            || !valid_time(&input.timestamp)
            || !self.guest
        {
            return Err(Error);
        }
        let button = *self
            .layout
            .handles
            .get(&input.source_component_id)
            .ok_or(Error)?;
        let (Node::Button { action, .. } | Node::Shortcut { action, .. }) = self.node(button)?
        else {
            return Err(Error);
        };
        if action.event.name != input.name || !action.event.context.keys().eq(input.context.keys())
        {
            return Err(Error);
        }
        let mut changes = vec![];
        let mut candidate = self.clone();
        for field in self.controls().iter().filter_map(Control::editable) {
            let value = input.context.get(&format!("f{}", field.id)).ok_or(Error)?;
            if value != &field.value {
                candidate.edit(field.id, value.clone())?;
                changes.push((field.id, value.clone()));
            }
        }
        Ok(Submission { changes, button })
    }
}

// UTC with optional fractional seconds. No normalization, clock comparison
// or replay decision based on an untrusted client clock.
pub(super) fn valid_time(s: &str) -> bool {
    let Some(body) = s.strip_suffix('Z') else {
        return false;
    };
    if !body.is_ascii() || !(19..=29).contains(&body.len()) {
        return false;
    }
    let (base, sub) = body.split_at(19);
    if !sub.is_empty()
        && (!sub.starts_with('.')
            || sub.len() == 1
            || !sub[1..].bytes().all(|b| b.is_ascii_digit()))
    {
        return false;
    }
    if !base.bytes().zip(b"0000-00-00T00:00:00").all(|(b, &t)| {
        if t == b'0' {
            b.is_ascii_digit()
        } else {
            b == t
        }
    }) {
        return false;
    }
    let number = |start, end| base[start..end].parse::<u32>().unwrap();
    let year = number(0, 4);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match number(5, 7) {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    (1..=days).contains(&number(8, 10))
        && number(11, 13) < 24
        && number(14, 16) < 60
        && number(17, 19) < 60
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Field;
    use serde_json::{Value, json};

    #[test]
    fn a_submission_is_exact_and_uses_reading_order() {
        let field = |id| {
            Control::TextField(Field {
                id,
                label: "Same".into(),
                value: String::new(),
            })
        };
        let controls = [field(10), field(0), Control::Button((5, "Allow".into()))];
        let mut form = Form::from_guest("guest", &controls, &[]).unwrap();
        let original = form.export().unwrap();
        form.edit(10, "first".into()).unwrap();
        form.edit(0, "last".into()).unwrap();
        let payload = form.action(5, "2024-02-29T12:34:56.000Z").unwrap();
        let guest = Form::from_guest("guest", &controls, &[]).unwrap();
        let submitted = guest.submission(&payload).unwrap();
        assert_eq!(submitted.button, 5);
        assert_eq!(
            submitted.changes,
            [(10, "first".into()), (0, "last".into())]
        );
        assert!(
            Form::parse(&original)
                .unwrap()
                .submission(&payload)
                .is_err()
        );
        for (key, bad) in [
            ("name", json!("allow")),
            ("surfaceId", json!("other")),
            ("sourceComponentId", json!("c10")),
            ("sourceComponentId", json!("c05")),
            ("timestamp", json!("2025-02-29T12:34:56Z")),
            ("context", json!({"f0":""})),
            ("context", json!({"f0":"","f10":"","extra":""})),
            ("context", json!({"f0":"","f10":"a".repeat(4001)})),
        ] {
            let mut msg: Value = serde_json::from_slice(&payload).unwrap();
            msg["action"][key] = bad;
            assert!(
                guest
                    .submission(&serde_json::to_vec(&msg).unwrap())
                    .is_err(),
                "{key}"
            );
        }
    }
}
