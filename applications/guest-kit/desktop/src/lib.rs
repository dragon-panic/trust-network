wit_bindgen::generate!({ path: "../wit-host", world: "sandbox" });
use exports::tn::host_trial::application::*;

struct App;

#[cfg(feature = "shortcuts")]
mod shortcuts;

#[cfg(feature = "sidebar")]
impl Guest for App {
    fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
        let mut proposal = None;
        let mut state = state;
        match input {
            Event::Open(start) => {
                state.clear();
                for shortcut in start.shortcuts {
                    state.extend(shortcut.id.to_le_bytes());
                    state.push(u8::try_from(shortcut.label.len()).map_err(|_| "long shortcut")?);
                    state.extend(shortcut.label.bytes());
                }
            }
            Event::Activate(0) => proposal = Some(Effect::Overview),
            Event::Activate(id) => proposal = Some(Effect::Navigate(id)),
            Event::Reply(_) => (),
            _ => return Err("unknown event".into()),
        }
        let mut controls = vec![];
        let mut bindings = vec![];
        let mut data = state.as_slice();
        while !data.is_empty() {
            let id = u32::from_le_bytes(data[..4].try_into().unwrap());
            let length = data[4] as usize;
            let name =
                String::from_utf8(data[5..5 + length].to_vec()).map_err(|_| "bad shortcut")?;
            data = &data[5 + length..];
            bindings.push(Binding::Navigate((id, id)));
            controls.push(Control::Button((id, name)));
        }
        controls.push(Control::Button((0, "Library overview".into())));
        Ok(Frame {
            messages: Vec::new(),
            bindings,
            state,
            controls,
            proposal,
        })
    }
}

#[cfg(feature = "notes")]
impl Guest for App {
    fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
        let mut saved = state.first() == Some(&1);
        let (mut token, mut text) = if state.is_empty() {
            (0, String::new())
        } else {
            let (prefix, rest) = state[1..].split_at_checked(8).ok_or("short draft")?;
            (
                u64::from_le_bytes(prefix.try_into().unwrap()),
                String::from_utf8(rest.to_vec()).map_err(|_| "invalid draft")?,
            )
        };
        let item = |token| Item {
            schema: "text/plain".into(),
            token,
        };
        let mut proposal = None;
        let mut status = "";
        match input {
            Event::Open(start) => {
                saved = false;
                token = start.request.and_then(|r| r.input).map_or(0, |i| i.token)
            }
            Event::Activate(8) if token != 0 => proposal = Some(Effect::ReadText(item(token))),
            Event::Reply(Outcome::Content(value)) => text = value,
            Event::Change((7, value)) => {
                text = value;
                saved = false;
            }
            Event::Activate(10) if saved => proposal = Some(Effect::Finish(Some(item(token)))),
            Event::Activate(9) => {
                proposal = Some(Effect::SaveText(Write {
                    previous: (token != 0).then(|| item(token)),
                    value: text.clone(),
                }))
            }
            Event::Reply(Outcome::Refused(Refusal::Denied)) => status = "Denied. Draft retained",
            Event::Reply(Outcome::Refused(_)) => status = "Unavailable. Draft retained",
            Event::Reply(Outcome::Completed(Some(revision))) => {
                token = revision.token;
                saved = true;
                status = "Saved";
            }
            _ => return Err("unknown event".into()),
        }
        let mut controls = vec![
            Control::TextField(Field {
                id: 7,
                label: "Text".into(),
                value: text.clone(),
            }),
            Control::Button((9, "Save".into())),
            Control::Label(status.into()),
        ];
        if token != 0 {
            controls.push(Control::Button((8, "Read original".into())));
        }
        if saved {
            controls.push(Control::Button((10, "Return saved text".into())));
        }
        let mut state = vec![saved as u8];
        state.extend(token.to_le_bytes());
        state.extend(text.bytes());
        Ok(Frame {
            messages: Vec::new(),
            bindings: Vec::new(),
            state,
            controls,
            proposal,
        })
    }
}

#[cfg(feature = "publisher")]
mod editions;
#[cfg(any(feature = "publisher", feature = "reader", feature = "gazette"))]
mod fields;
#[cfg(any(feature = "files", feature = "viewer"))]
mod files;
#[cfg(any(feature = "player", feature = "screenings"))]
mod player;
#[cfg(any(feature = "publisher", feature = "caller"))]
mod publisher;
#[cfg(feature = "quill")]
mod quill;
#[cfg(any(feature = "reader", feature = "gazette"))]
mod reader;
#[cfg(feature = "resources")]
mod resources;
#[cfg(any(
    feature = "sidebar",
    feature = "shortcuts",
    feature = "notes",
    feature = "publisher",
    feature = "reader",
    feature = "gazette",
    feature = "quill",
    feature = "resources",
    feature = "files",
    feature = "viewer",
    feature = "player",
    feature = "screenings",
    feature = "caller"
))]
export!(App);
