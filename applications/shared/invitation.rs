use super::*;

const TYPES: [&str; 3] = ["text/plain", "audio/ogg", "image/jpeg"];

pub fn step(publisher: bool, mut state: Vec<u8>, input: Event) -> Result<Frame, String> {
    if matches!(input, Event::Open(_)) {
        state = vec![0; 26];
    }
    let mut status = String::new();
    let item = |i: usize| {
        let token = u64::from_le_bytes(state[1 + 8 * i..9 + 8 * i].try_into().unwrap());
        if token == 0 {
            return Err("choose an item");
        }
        Ok(Item {
            token,
            schema: TYPES[i].into(),
        })
    };
    let proposal = match input {
        Event::Open(_) => None,
        Event::Activate(button @ 1..=4) => {
            let index = if button == 4 { 0 } else { button as usize - 1 };
            if !publisher && button != 1 {
                return Err("unsupported".into());
            }
            state[25] = index as u8;
            Some(Effect::Invoke(Intent {
                action: if button == 1 {
                    Verb::Create
                } else {
                    Verb::Pick
                },
                input: None,
                schema: TYPES[index].into(),
                scope: if index == 0 {
                    Access::Read
                } else {
                    Access::Reference
                },
            }))
        }
        Event::Activate(5) => Some(Effect::ReadText(item(0)?)),
        Event::Reply(Outcome::Completed(Some(received))) => {
            let i = state[25] as usize;
            if received.schema != TYPES[i] {
                return Err("wrong type".into());
            }
            state[1 + 8 * i..9 + 8 * i].copy_from_slice(&received.token.to_le_bytes());
            status = "Reference received".into();
            None
        }
        Event::Reply(Outcome::Content(text)) => {
            status = text;
            None
        }
        Event::Reply(Outcome::Completed(None)) => {
            status = "Accepted".into();
            None
        }
        Event::Reply(Outcome::Refused(reason)) => {
            status = format!("{reason:?}");
            None
        }
        _ => return Err("event".into()),
    };
    let mut controls = vec![Control::Button((1, "Write invitation".into()))];
    if publisher {
        controls.extend([
            Control::Button((4, "Choose text".into())),
            Control::Button((2, "Choose recording".into())),
            Control::Button((3, "Choose picture".into())),
        ]);
    }
    if state[1..9] != [0; 8] {
        controls.push(Control::Button((5, "Read invitation".into())));
    }
    if publisher && state[1..25].chunks_exact(8).all(|v| v != [0; 8]) {
        controls.push(Control::Label("Three references selected".into()));
    }
    controls.push(Control::Label(status));
    Ok(Frame {
        messages: Vec::new(),
        bindings: Vec::new(),
        state,
        controls,
        proposal,
    })
}
