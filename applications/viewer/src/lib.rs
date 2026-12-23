include!("../../../guest-kit/bindings.rs");
sandbox!(App, "../../guest-kit/wit-host");

struct App;

#[path = "../../shared/files.rs"]
mod files;

impl Guest for App {
    fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
        files::step(files::View::Viewer, state, input)
    }
}
