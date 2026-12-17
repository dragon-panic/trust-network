//! A stock proposal carries only the selected part number.
wit_bindgen::generate!({ path: "../wit-estimator", world: "estimator" });
use exports::tn::trial::estimate::{Fields, Guest, View};

struct Panels;

impl Guest for Panels {
    fn calculate(input: Fields) -> Option<View> {
        if input.quantity == 0 || input.unit == 0 {
            return None;
        }
        Some(View {
            total: input.unit.checked_mul(input.quantity.into())?,
            lookup: input.inquire.then_some(input.part),
            sufficient: input.available.map(|count| count >= input.quantity),
        })
    }
}

export!(Panels);
