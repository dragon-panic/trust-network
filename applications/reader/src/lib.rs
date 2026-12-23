include!("../../../guest-kit/bindings.rs");
sandbox!(App, "../../guest-kit/wit-host");

struct App;

#[path = "../../shared/fields.rs"]
mod fields;
#[path = "../../shared/reader.rs"]
mod reader;

impl Guest for App {
    fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
        reader::step(false, state, input)
    }
}
