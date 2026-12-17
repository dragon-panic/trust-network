//! A manual crop. The host collects coordinates and renders the result.
wit_bindgen::generate!({ path: "../wit-photo", world: "editor" });
use exports::tn::trial::photo::{Guest, Rectangle, Selection};

struct Crop;

impl Guest for Crop {
    fn develop(input: Selection) -> Option<Rectangle> {
        let mut crop = input.manual.or(input.prior)?;
        let right = input.width.checked_sub(crop.left)?;
        let down = input.height.checked_sub(crop.top)?;
        if cfg!(feature = "clip") {
            crop.width = crop.width.min(right);
            crop.height = crop.height.min(down);
        }
        ((1..=right).contains(&crop.width) && (1..=down).contains(&crop.height)).then_some(crop)
    }
}

export!(Crop);
