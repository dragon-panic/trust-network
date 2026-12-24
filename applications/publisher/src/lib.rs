include!("../../../guest-kit/bindings.rs");
sandbox!(App, "../../guest-kit/wit-host");

struct App;

#[path = "../../shared/channel.rs"]
mod channel;

mod editions;
#[path = "../../shared/fields.rs"]
mod fields;
#[path = "../../shared/invitation.rs"]
mod invitation;

impl Guest for App {
    fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
        if channel::selected(&state, &input) {
            return channel::step("Publisher", state, input);
        }
        let enabled = match &input {
            Event::Open(start) => start.available.contains(&Feature::Editions),
            _ => state.first() == Some(&0xff),
        };
        if enabled {
            let mut frame = editions::step(
                state.strip_prefix(&[0xff]).unwrap_or_default().to_vec(),
                input,
            )?;
            frame.state.insert(0, 0xff);
            return Ok(frame);
        }
        invitation::step(true, state, input)
    }
}
