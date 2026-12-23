//! A second editor with a different private format, control order and IDs.
include!("../../../guest-kit/bindings.rs");
sandbox!(App, "../../guest-kit/wit-host");

struct App;

impl Guest for App {
    fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
        let source = String::from_utf8(state).map_err(|_| "draft")?;
        let mut parts = source.splitn(3, '|');
        let mut revision = parts
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|n| *n != 0);
        let mut ready = parts.next() == Some("saved");
        let mut body = parts.next().unwrap_or_default().to_string();
        let reference = |token| Item {
            token,
            schema: "text/plain".into(),
        };
        let mut status = "Plain text";
        let proposal = match input {
            Event::Open(start) => {
                ready = false;
                revision = start.request.and_then(|r| r.input).map(|i| i.token);
                None
            }
            Event::Change((41, s)) => {
                body = s;
                ready = false;
                None
            }
            Event::Activate(42) => Some(Effect::SaveText(Write {
                value: body.clone(),
                previous: revision.map(reference),
            })),
            Event::Activate(43) if ready => Some(Effect::Finish(revision.map(reference))),
            Event::Activate(44) => {
                Some(Effect::ReadText(reference(revision.ok_or("no original")?)))
            }
            Event::Reply(Outcome::Content(s)) => {
                body = s;
                None
            }
            Event::Reply(Outcome::Completed(Some(item))) => {
                revision = Some(item.token);
                ready = true;
                status = "Saved";
                None
            }
            Event::Reply(Outcome::Refused(_)) => {
                status = "Draft retained";
                None
            }
            _ => return Err("unknown event".into()),
        };
        let state = format!(
            "{}|{}|{body}",
            revision.unwrap_or_default(),
            if ready { "saved" } else { "" }
        )
        .into_bytes();
        let mut controls = vec![
            Control::Label(status.into()),
            Control::TextField(Field {
                id: 41,
                label: "Draft".into(),
                value: body,
            }),
        ];
        if revision.is_some() {
            controls.push(Control::Button((44, "Load text".into())));
        }
        controls.push(Control::Button((42, "Save draft".into())));
        if ready {
            controls.push(Control::Button((43, "Send back".into())));
        }
        Ok(Frame {
            messages: Vec::new(),
            bindings: Vec::new(),
            state,
            controls,
            proposal,
        })
    }
}
