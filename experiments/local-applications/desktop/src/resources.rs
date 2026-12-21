use super::*;

impl Guest for App {
    fn step(mut state: Vec<u8>, input: Event) -> Result<Frame, String> {
        let mut proposal = None;
        match input {
            Event::Open(_) => state.clear(),
            Event::Activate(1) => proposal = Some(Effect::ListItems),
            Event::Reply(Outcome::Entries(items)) => {
                state.clear();
                for entry in items {
                    if entry.target.schema == "text/plain" {
                        state.extend(entry.target.token.to_le_bytes());
                        state.push(u8::try_from(entry.label.len()).map_err(|_| "long label")?);
                        state.extend(entry.label.bytes());
                    }
                }
            }
            Event::Reply(_) => (),
            Event::Activate(id) => {
                let token = read_rows(&state)?
                    .get(id.checked_sub(2).ok_or("row")? as usize)
                    .ok_or("row")?
                    .0;
                proposal = Some(Effect::Invoke(Intent {
                    action: Verb::Edit,
                    input: Some(Item {
                        token,
                        schema: "text/plain".into(),
                    }),
                    schema: "text/plain".into(),
                    scope: Access::Revise,
                }));
            }
            _ => return Err("event".into()),
        }
        let mut controls = Vec::new();
        for (i, (_, name)) in read_rows(&state)?.iter().enumerate() {
            controls.push(Control::Button((2 + i as u32, format!("Edit {name}"))));
        }
        controls.push(Control::Button((1, "List my notes".into())));
        Ok(Frame {
            state,
            controls,
            proposal,
        })
    }
}

fn read_rows(mut state: &[u8]) -> Result<Vec<(u64, String)>, String> {
    let mut rows = vec![];
    while !state.is_empty() {
        let token = u64::from_le_bytes(state[..8].try_into().unwrap());
        let end = state[8] as usize + 9;
        rows.push((
            token,
            String::from_utf8(state[9..end].to_vec()).map_err(|_| "label")?,
        ));
        state = &state[end..];
    }
    Ok(rows)
}
