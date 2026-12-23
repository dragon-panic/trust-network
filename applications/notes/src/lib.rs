include!("../../../guest-kit/bindings.rs");
sandbox!(App, "../../guest-kit/wit-host");

struct App;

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
