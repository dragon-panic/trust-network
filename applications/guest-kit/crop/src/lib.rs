//! Only dimensions and a previous recipe enter the component.
wit_bindgen::generate!({ path: "../wit-host", world: "sandbox" });
use exports::tn::host_trial::application::*;

struct Crop;

impl Guest for Crop {
    fn step(mut state: Vec<u8>, input: Event) -> Result<Frame, String> {
        let mut status = String::new();
        let mut proposal = None;
        if matches!(input, Event::Open(_)) {
            state = vec![0; 9];
        }
        let mut text = String::from_utf8(state[9..].to_vec()).map_err(|_| "field")?;
        let width = u32::from_le_bytes(state[1..5].try_into().unwrap());
        let height = u32::from_le_bytes(state[5..9].try_into().unwrap());
        match input {
            Event::Open(_) => (),
            Event::Change((10, value)) => {
                text = value;
                state[0] = 1;
            }
            Event::Activate(1) => proposal = Some(ImageRequest::Select),
            Event::Activate(2) => {
                let numbers = text
                    .split_whitespace()
                    .map(str::parse::<u32>)
                    .collect::<Result<Vec<_>, _>>();
                if let Ok(numbers) = numbers
                    && let &[left, top, w, h] = numbers.as_slice()
                    && left < width
                    && top < height
                    && w > 0
                    && h > 0
                    && (cfg!(feature = "clip") || (w <= width - left && h <= height - top))
                {
                    state[0] = 1;
                    proposal = Some(ImageRequest::Preview(Rectangle {
                        left,
                        top,
                        width: w.min(width - left),
                        height: h.min(height - top),
                    }));
                } else {
                    status = "Choose four coordinates within the image".into();
                }
            }
            Event::Activate(3) => proposal = Some(ImageRequest::SaveRecipe),
            Event::Activate(4) => proposal = Some(ImageRequest::ExportRendition),
            Event::Reply(Outcome::Image(image)) => {
                state[0] = 1;
                state[1..5].copy_from_slice(&image.width.to_le_bytes());
                state[5..9].copy_from_slice(&image.height.to_le_bytes());
                text = image
                    .prior
                    .map(|r| format!("{} {} {} {}", r.left, r.top, r.width, r.height))
                    .unwrap_or_else(|| format!("0 0 {} {}", image.width, image.height));
            }
            Event::Reply(Outcome::Completed(None)) => {
                state[0] = 2;
                status = "Preview accepted".into();
            }
            Event::Reply(Outcome::Content(message)) => status = message,
            Event::Reply(Outcome::Refused(reason)) => status = format!("{reason:?}"),
            _ => return Err("invalid image turn".into()),
        }
        state.truncate(9);
        state.extend(text.bytes());
        let mut controls = vec![Control::Button((1, "Select image".into()))];
        if state[0] > 0 {
            controls.push(Control::TextField(Field {
                id: 10,
                label: "Left top width height".into(),
                value: text,
            }));
            controls.push(Control::Button((2, "Preview crop".into())));
        }
        if state[0] == 2 {
            if cfg!(feature = "clip") {
                controls.push(Control::Button((3, "Save recipe".into())));
            }
            controls.push(Control::Button((4, "Export rendition".into())));
        }
        controls.push(Control::Label(status));
        Ok(Frame {
            messages: Vec::new(),
            bindings: Vec::new(),
            state,
            controls,
            proposal: proposal.map(Effect::Image),
        })
    }
}

export!(Crop);
