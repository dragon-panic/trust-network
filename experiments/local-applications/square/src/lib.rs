//! A single operation on dimensions. The host shows any prior recipe first.
wit_bindgen::generate!({ path: "../wit-photo", world: "editor" });
use exports::tn::trial::photo::{Guest, Rectangle, Selection};

struct Square;

impl Guest for Square {
    fn develop(input: Selection) -> Option<Rectangle> {
        let edge = input.width.min(input.height);
        (edge > 0 && input.manual.is_none()).then_some(Rectangle {
            left: (input.width - edge) / 2,
            top: (input.height - edge) / 2,
            width: edge,
            height: edge,
        })
    }
}

export!(Square);
