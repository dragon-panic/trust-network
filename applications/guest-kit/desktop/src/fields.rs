//! The guest stores its own form fields. The host treats these bytes as opaque.
use super::*;

pub fn load(state: &[u8]) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    let mut rest = state;
    while !rest.is_empty() {
        let (length, data) = rest.split_at_checked(2).ok_or("short field")?;
        let size = u16::from_le_bytes(length.try_into().unwrap()) as usize;
        let (field, tail) = data.split_at_checked(size).ok_or("short value")?;
        fields.push(
            std::str::from_utf8(field)
                .map_err(|_| "invalid text")?
                .to_owned(),
        );
        rest = tail;
    }
    Ok(fields)
}

pub fn save(fields: &[String]) -> Result<Vec<u8>, String> {
    let mut state = Vec::new();
    for field in fields {
        state.extend(
            u16::try_from(field.len())
                .map_err(|_| "field too long")?
                .to_le_bytes(),
        );
        state.extend(field.bytes());
    }
    if state.len() > 16383 {
        return Err("draft too long".into());
    }
    Ok(state)
}

pub fn form(labels: &[&str], fields: &[String]) -> Vec<Control> {
    labels
        .iter()
        .enumerate()
        .map(|(n, label)| {
            Control::TextField(Field {
                id: 100 + n as u32,
                label: (*label).into(),
                value: fields[n].clone(),
            })
        })
        .collect()
}

pub fn button(n: u32, label: &str) -> Control {
    Control::Button((n, label.into()))
}

// The terminal clips each control to one row. Keep result lines short and
// provide a focus stop after them so the last line is reachable by keyboard.
pub fn result(controls: &mut Vec<Control>, text: &str) {
    let mut tail = text;
    while !tail.is_empty() {
        let mut n = tail.len().min(44);
        while !tail.is_char_boundary(n) {
            n -= 1;
        }
        controls.push(Control::Label(tail[..n].into()));
        tail = &tail[n..];
    }
}
