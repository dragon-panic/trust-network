//! An approval to browse yields references and labels. Only a separate
//! activation can propose playback, admission or reconciliation.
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
            Event::Open(start) => {
                let services =
                    cfg!(feature = "screenings") && start.available.contains(&Feature::Screening);
                state = vec![u8::from(services), 0];
            }
            Event::Reply(Outcome::Entries(entries)) => {
                state.truncate(2);
                state[1] = 0;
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
            Event::Activate(id @ 100..=131) => state[1] = (id - 100) as u8,
            Event::Activate(id) => {
                let token = rows(&state[2..])?
                    .get(state[1] as usize)
                    .ok_or("choose a recording")?
                    .0;
                let target = Item {
                    token,
                    schema: FILM.into(),
                };
                proposal = Some(if id == 2 {
                    Effect::Present(target)
                } else {
                    use ScreeningAction::*;
                    let action = match id {
                        3 => Quote,
                        4 => Admit,
                        5 => Status,
                        6 => Reconcile,
                        _ => return Err("button".into()),
                    };
                    Effect::Screening(ScreeningRequest { action, target })
                });
            }
            Event::Reply(Outcome::Completed(None)) => (),
            Event::Reply(Outcome::Refused(reason)) => status = format!("{reason:?}"),
            Event::Reply(Outcome::Content(message)) => status = message,
            _ => return Err("event".into()),
        }
        let items = rows(&state[2..])?;
        let mut controls = vec![];
        for (n, (_, name)) in items.iter().enumerate() {
            let mark = if n == state[1] as usize { "*" } else { " " };
            controls.push(Control::Button((
                100 + n as u32,
                format!("{mark} {}  {name}", n + 1),
            )));
        }
        if !items.is_empty() {
            controls.push(Control::Button((2, "Play selected".into())));
            if state[0] == 1 {
                for (id, label) in [
                    (3, "Quote"),
                    (4, "Request admission"),
                    (5, "Delivery status"),
                    (6, "Reconcile receipts"),
                ] {
                    controls.push(Control::Button((id, label.into())));
                }
            }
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
            controls,
            state,
            proposal,
        })
    }
}
