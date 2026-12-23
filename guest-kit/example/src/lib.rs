//! A counter that needs no service, file, or network access.
include!("../../bindings.rs");
sandbox!(Hello, "../wit-host");

struct Hello;

impl Guest for Hello {
    fn step(state: Vec<u8>, event: Event) -> Result<Frame, String> {
        let mut count = state.first().copied().unwrap_or(0);
        match event {
            Event::Open(_) => (),
            Event::Activate(1) => count = count.saturating_add(1),
            _ => return Err("unknown event".into()),
        }
        Ok(Frame {
            state: vec![count],
            controls: vec![Control::Button((1, format!("Hello, {count}")))],
            messages: vec![],
            bindings: vec![],
            proposal: None,
        })
    }
}
