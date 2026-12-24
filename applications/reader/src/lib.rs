include!("../../../guest-kit/bindings.rs");
sandbox!(App, "../../guest-kit/wit-host");

struct App;

#[path = "../../shared/channel.rs"]
mod channel;

#[path = "../../shared/fields.rs"]
mod fields;
#[path = "../../shared/reader.rs"]
mod reader;

impl Guest for App {
    fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
        if channel::selected(&state, &input) {
            return channel::step("Reader", state, input);
        }
        reader::step(false, state, input)
    }
}
