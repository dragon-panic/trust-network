include!("../../../guest-kit/bindings.rs");
sandbox!(App, "../../guest-kit/wit-host");

struct App;

impl Guest for App {
    fn step(mut state: Vec<u8>, input: Event) -> Result<Frame, String> {
        let mut proposal = None;
        match input {
            Event::Open(start) => state = vec![u8::from(start.available.contains(&Feature::Files))],
            Event::Activate(1) => proposal = Some(Effect::ListItems),
            Event::Activate(102) => {
                proposal = Some(Effect::Invoke(Intent {
                    action: Verb::Pick,
                    input: None,
                    schema: "tn/channel/1".into(),
                    scope: Access::Reference,
                }))
            }
            Event::Activate(100) => {
                proposal = Some(Effect::Files(FileRequest {
                    action: FileAction::Browse,
                    target: None,
                }))
            }
            Event::Activate(101) => {
                proposal = Some(Effect::Invoke(Intent {
                    action: Verb::Pick,
                    input: None,
                    schema: "tn/sealed-file".into(),
                    scope: Access::Reference,
                }))
            }
            Event::Reply(Outcome::Completed(Some(item))) if item.schema == "tn/sealed-file" => {
                state.truncate(1);
                state.push(1);
                state.extend(item.token.to_le_bytes());
                let label = b"selected file";
                state.extend((label.len() as u16).to_le_bytes());
                state.extend(label);
            }
            Event::Reply(Outcome::Entries(items)) => {
                state.truncate(1);
                for entry in items {
                    let file = match entry.target.schema.as_str() {
                        "text/plain" => 0,
                        "tn/sealed-file" => 1,
                        "tn/channel/1" => 2,
                        _ => continue,
                    };
                    state.push(file);
                    state.extend(entry.target.token.to_le_bytes());
                    state.extend(
                        u16::try_from(entry.label.len())
                            .map_err(|_| "long label")?
                            .to_le_bytes(),
                    );
                    state.extend(entry.label.bytes());
                }
            }
            Event::Reply(_) => (),
            Event::Activate(id) => {
                let rows = read_rows(&state[1..])?;
                let &(file, token, _) = rows
                    .get(id.checked_sub(2).ok_or("row")? as usize)
                    .ok_or("row")?;
                let schema = match file {
                    1 => "tn/sealed-file",
                    2 => "tn/channel/1",
                    _ => "text/plain",
                };
                proposal = Some(Effect::Invoke(Intent {
                    action: if file != 0 { Verb::View } else { Verb::Edit },
                    input: Some(Item {
                        token,
                        schema: schema.into(),
                    }),
                    schema: schema.into(),
                    scope: if file == 2 {
                        Access::Reference
                    } else if file == 1 {
                        Access::Read
                    } else {
                        Access::Revise
                    },
                }));
            }
            _ => return Err("event".into()),
        }
        let mut controls = Vec::new();
        for (i, (file, _, name)) in read_rows(&state[1..])?.iter().enumerate() {
            let verb = if *file != 0 { "View" } else { "Edit" };
            controls.push(Control::Button((2 + i as u32, format!("{verb} {name}"))));
        }
        controls.push(Control::Button((1, "List my notes".into())));
        if state[0] == 1 {
            controls.push(Control::Button((100, "List my files".into())));
            controls.push(Control::Button((101, "Choose a file".into())));
            controls.push(Control::Button((102, "List private channels".into())));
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

fn read_rows(mut state: &[u8]) -> Result<Vec<(u8, u64, &str)>, String> {
    let mut rows = vec![];
    while !state.is_empty() {
        let header = state.get(..11).ok_or("short header")?;
        let token = u64::from_le_bytes(header[1..9].try_into().unwrap());
        let end = u16::from_le_bytes(header[9..11].try_into().unwrap()) as usize + 11;
        rows.push((
            header[0],
            token,
            std::str::from_utf8(state.get(11..end).ok_or("short row")?)
                .map_err(|_| "invalid label")?,
        ));
        state = &state[end..];
    }
    Ok(rows)
}
