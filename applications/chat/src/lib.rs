include!("../../../guest-kit/bindings.rs");
sandbox!(App, "../../guest-kit/wit-host");

struct App;

#[path = "../../shared/channel.rs"]
mod channel;
#[path = "../../shared/fields.rs"]
mod fields;

impl Guest for App {
    fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
        channel::step("Chat", state, input)
    }
}
