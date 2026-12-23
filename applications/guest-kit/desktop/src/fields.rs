//! The guest stores its own form fields. The host treats these bytes as opaque.
use super::*;

pub fn take<'a>(rest: &mut &'a [u8]) -> Result<&'a [u8], String> {
    let (length, data) = rest.split_at_checked(2).ok_or("short field")?;
    let size = u16::from_le_bytes(length.try_into().unwrap()) as usize;
    let (field, tail) = data.split_at_checked(size).ok_or("short value")?;
    *rest = tail;
    Ok(field)
}

pub fn load(state: &[u8]) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    let mut rest = state;
    while !rest.is_empty() {
        let field = take(&mut rest)?;
        fields.push(
            std::str::from_utf8(field)
                .map_err(|_| "invalid text")?
                .to_owned(),
        );
    }
    Ok(fields)
}

pub fn put(state: &mut Vec<u8>, field: &[u8]) -> Result<(), String> {
    let len = u16::try_from(field.len()).map_err(|_| "field too long")?;
    state.extend_from_slice(&len.to_le_bytes());
    state.extend_from_slice(field);
    Ok(())
}

pub fn save(fields: &[String]) -> Result<Vec<u8>, String> {
    let mut state = Vec::new();
    for field in fields {
        put(&mut state, field.as_bytes())?;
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
