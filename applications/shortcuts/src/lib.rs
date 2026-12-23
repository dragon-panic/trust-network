//! A flat launcher. Local button numbers are independent of shortcut IDs.
include!("../../../guest-kit/bindings.rs");
sandbox!(App, "../../guest-kit/wit-host");

struct App;

impl Guest for App {
    fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
        let (saved, button) = match input {
            Event::Open(start) => {
                let mut data = String::new();
                for shortcut in start.shortcuts {
                    if shortcut.label.contains('\n') {
                        return Err("multi-line shortcut".into());
                    }
                    data.push_str(&format!("{} {}\n", shortcut.id, shortcut.label));
                }
                (data.into_bytes(), None)
            }
            Event::Activate(id) => (state, Some(id)),
            Event::Reply(_) => (state, None),
            Event::Change(_) => return Err("no fields".into()),
        };
        let mut controls = Vec::new();
        let mut bindings = Vec::new();
        let mut proposal = None;
        for (n, line) in std::str::from_utf8(&saved)
            .map_err(|_| "state")?
            .lines()
            .enumerate()
        {
            let (id, name) = line.split_once(' ').ok_or("shortcut")?;
            let id = id.parse().map_err(|_| "number")?;
            let key = 100 + n as u32;
            bindings.push(Binding::Navigate((key, id)));
            controls.push(Control::Button((key, format!("Go to {name}"))));
            if button == Some(key) {
                proposal = Some(Effect::Navigate(id));
            }
        }
        Ok(Frame {
            messages: Vec::new(),
            bindings,
            state: saved,
            controls,
            proposal,
        })
    }
}
