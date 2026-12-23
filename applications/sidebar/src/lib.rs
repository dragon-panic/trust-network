include!("../../../guest-kit/bindings.rs");
sandbox!(App, "../../guest-kit/wit-host");

struct App;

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
