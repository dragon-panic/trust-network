//! An approval to browse yields references and labels. Only a separate
//! activation can propose presentation of one bound item.
use super::*;

const FILM: &str = "video/webm";

fn rows(mut bytes: &[u8]) -> Result<Vec<(u64, &str)>, String> {
    let mut items = vec![];
    while !bytes.is_empty() {
        let header = bytes.get(..10).ok_or("row header")?;
        let end = 10 + u16::from_le_bytes(header[8..].try_into().unwrap()) as usize;
        let token = u64::from_le_bytes(header[..8].try_into().unwrap());
        let name =
            std::str::from_utf8(bytes.get(10..end).ok_or("short label")?).map_err(|_| "label")?;
        items.push((token, name));
        bytes = &bytes[end..];
    }
    Ok(items)
}

impl Guest for App {
    fn step(mut state: Vec<u8>, event: Event) -> Result<Frame, String> {
        let mut proposal = None;
        let mut status = String::new();
        match event {
            Event::Open(_) => state = vec![0],
            Event::Reply(Outcome::Entries(entries)) => {
                state.truncate(1);
                state[0] = 0;
                for entry in entries {
                    if entry.target.schema != FILM {
                        return Err("unsupported recording".into());
                    }
                    state.extend(entry.target.token.to_le_bytes());
                    state.extend(
                        u16::try_from(entry.label.len())
                            .map_err(|_| "name")?
                            .to_le_bytes(),
                    );
                    state.extend(entry.label.bytes());
                }
            }
            Event::Activate(1) => proposal = Some(Effect::Recordings),
            Event::Activate(id @ 100..=131) => state[0] = (id - 100) as u8,
            Event::Activate(2) => {
                let token = rows(&state[1..])?
                    .get(state[0] as usize)
                    .ok_or("choose a recording")?
                    .0;
                let target = Item {
                    token,
                    schema: FILM.into(),
                };
                proposal = Some(Effect::Present(target));
            }
            Event::Reply(Outcome::Completed(None)) => (),
            Event::Reply(Outcome::Refused(reason)) => status = format!("{reason:?}"),
            Event::Reply(Outcome::Content(message)) => status = message,
            _ => return Err("event".into()),
        }
        let items = rows(&state[1..])?;
        let mut controls = vec![];
        for (n, (_, name)) in items.iter().enumerate() {
            let mark = if n == state[0] as usize { "*" } else { " " };
            controls.push(Control::Button((
                100 + n as u32,
                format!("{mark} {}  {name}", n + 1),
            )));
        }
        if !items.is_empty() {
            controls.push(Control::Button((2, "Play selected".into())));
        }
        let title = if cfg!(feature = "screenings") {
            "Browse screenings"
        } else {
            "Browse recordings"
        };
        controls.push(Control::Button((1, title.into())));
        if !status.is_empty() {
            controls.push(Control::Label(status));
        }
        Ok(Frame {
            messages: Vec::new(),
            bindings: Vec::new(),
            controls,
            state,
            proposal,
        })
    }
}
