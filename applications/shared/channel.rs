//! The host issues fresh references on every page. Retain only the private
//! draft when reopening. A displayed row cannot select another destination.
use super::{fields::*, *};

const PREFIX: &[u8] = b"\xfctnc";
const CHANNEL: &str = "tn/channel/1";
const DRAFT: &str = "tn/channel-draft/1";

pub fn selected(state: &[u8], input: &Event) -> bool {
    match input {
        Event::Open(start) => start.request.as_ref().is_some_and(|r| r.schema == CHANNEL),
        _ => state.starts_with(PREFIX),
    }
}

fn view(item: Item) -> Effect {
    Effect::Invoke(Intent {
        schema: item.schema.clone(),
        action: Verb::View,
        input: Some(item),
        scope: Access::Read,
    })
}

pub fn step(name: &str, state: Vec<u8>, input: Event) -> Result<Frame, String> {
    let mut form = match state.strip_prefix(PREFIX) {
        Some(bytes) => load(bytes)?,
        None => vec![String::new(); 3],
    };
    if form.len() < 3 || (form.len() - 3) % 3 != 0 {
        return Err("invalid channel state".into());
    }
    let writing = name != "Reader";
    let mut proposal = None;
    match input {
        Event::Open(start) => {
            form.truncate(3);
            form[1] = start
                .request
                .and_then(|r| r.input)
                .filter(|i| i.schema == CHANNEL)
                .map(|i| i.token.to_string())
                .unwrap_or_default();
            form[2] = if form[1].is_empty() {
                "Choose a private channel in Resources. Use Open with to select Chat."
            } else {
                "Refresh to check the current audience."
            }
            .into();
        }
        Event::Change((1, text)) if writing => form[0] = text,
        Event::Activate(2) => {
            proposal = Some(view(Item {
                schema: CHANNEL.into(),
                token: form[1].parse().map_err(|_| "missing channel")?,
            }))
        }
        Event::Activate(id) => {
            let row = form[3..]
                .chunks_exact(3)
                .nth(id.checked_sub(10).ok_or("invalid action")? as usize)
                .ok_or("missing reference")?;
            let item = Item {
                schema: row[0].clone(),
                token: row[1].parse().map_err(|_| "invalid token")?,
            };
            if item.schema == DRAFT && writing {
                if form[0].trim().is_empty() {
                    form[2] = "Write a message first.".into();
                } else {
                    proposal = Some(Effect::SaveText(Write {
                        previous: Some(item),
                        value: form[0].clone(),
                    }));
                }
            } else {
                proposal = Some(view(item));
            }
        }
        Event::Reply(Outcome::Entries(entries)) => {
            form.truncate(3);
            form[2].clear();
            for entry in entries {
                form.extend([
                    entry.target.schema,
                    entry.target.token.to_string(),
                    entry.label,
                ]);
            }
        }
        Event::Reply(Outcome::Completed(None)) => {
            form.truncate(3);
            form[0].clear();
            form[2] = "Sent. Refresh to see replies.".into();
        }
        Event::Reply(Outcome::Content(text)) => form[2] = text,
        Event::Reply(Outcome::Refused(reason)) => {
            form[2] = format!("{reason:?}. Draft retained. Refresh before retrying.")
        }
        _ => return Err("unexpected channel response".into()),
    }
    let mut controls = vec![Control::Heading(format!("{name} · Private channel"))];
    if !form[2].is_empty() {
        controls.push(Control::Status(form[2].clone()));
    }
    if !form[1].is_empty() {
        controls.push(button(
            2,
            if name == "Chat" {
                "Check for messages"
            } else {
                "Refresh private feed"
            },
        ));
        if writing {
            controls.push(Control::Multiline(Field {
                id: 1,
                label: if name == "Chat" {
                    "Message"
                } else {
                    "Private draft"
                }
                .into(),
                value: form[0].clone(),
            }));
        }
    }
    for (i, row) in form[3..].chunks_exact(3).enumerate() {
        match row[0].as_str() {
            "tn/channel-label/1" => controls.push(Control::Label(row[2].clone())),
            DRAFT | "tn/channel-write/1" if !writing => (),
            _ => controls.push(button(10 + i as u32, &row[2])),
        }
    }
    let mut state = PREFIX.to_vec();
    state.extend(save(&form)?);
    Ok(Frame {
        state,
        controls,
        bindings: vec![],
        messages: vec![],
        proposal,
    })
}
