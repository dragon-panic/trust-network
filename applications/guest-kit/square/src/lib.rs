//! A replacement editor with no coordinate fields.
wit_bindgen::generate!({ path: "../wit-host", world: "sandbox" });
use exports::tn::host_trial::application::*;

struct Square;

impl Guest for Square {
    fn step(mut state: Vec<u8>, input: Event) -> Result<Frame, String> {
        let mut message = String::new();
        let proposal = match input {
            Event::Open(_) => {
                state.clear();
                None
            }
            Event::Activate(1) => Some(ImageRequest::Select),
            Event::Reply(Outcome::Image(image)) => {
                let edge = image.width.min(image.height);
                state = [edge, (image.width - edge) / 2, (image.height - edge) / 2]
                    .into_iter()
                    .flat_map(u32::to_le_bytes)
                    .collect();
                message = format!("Center {edge} x {edge}");
                None
            }
            Event::Activate(2) => {
                let value = |i: usize| u32::from_le_bytes(state[i..i + 4].try_into().unwrap());
                Some(ImageRequest::Preview(Rectangle {
                    left: value(4),
                    top: value(8),
                    width: value(0),
                    height: value(0),
                }))
            }
            Event::Activate(3) => Some(ImageRequest::SaveRecipe),
            Event::Activate(4) => Some(ImageRequest::ExportRendition),
            Event::Reply(Outcome::Completed(None)) => {
                state.truncate(12);
                state.push(1);
                None
            }
            Event::Reply(Outcome::Content(s)) => {
                message = s;
                None
            }
            Event::Reply(Outcome::Refused(r)) => {
                message = format!("{r:?}");
                None
            }
            _ => return Err("invalid image event".into()),
        };
        let mut controls = vec![Control::Button((1, "Select image".into()))];
        if !state.is_empty() {
            controls.push(Control::Button((2, "Preview centered square".into())));
        }
        if state.len() == 13 {
            controls.push(Control::Button((3, "Save recipe".into())));
            controls.push(Control::Button((4, "Export rendition".into())));
        }
        controls.push(Control::Label(message));
        Ok(Frame {
            messages: Vec::new(),
            bindings: Vec::new(),
            state,
            controls,
            proposal: proposal.map(Effect::Image),
        })
    }
}

export!(Square);
