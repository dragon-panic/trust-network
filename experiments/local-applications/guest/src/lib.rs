//! The previous validated view carries all state. A new instance can handle
//! every call, including a button press following an earlier selection.
#[cfg(feature = "interpreter")]
wit_bindgen::generate!({
    path: "../wit",
    world: "player",
    additional_derives: [serde::Serialize, serde::Deserialize],
});
#[cfg(not(feature = "interpreter"))]
wit_bindgen::generate!({ path: "../wit", world: "player" });

use exports::tn::local::application::{Event, Guest, Proposal, View};

struct List;

impl Guest for List {
    fn step(previous: Option<View>, action: Event) -> Result<Proposal, ()> {
        let mut present = None;
        let view = match action {
            Event::Open((rows, heading)) => View {
                selected: rows.first().ok_or(())?.id,
                rows,
                heading,
                button: (10, "Play selected".into()),
            },
            Event::Select(id) => {
                let mut view = previous.ok_or(())?;
                view.selected = view.rows.iter().find(|row| row.id == id).ok_or(())?.id;
                view
            }
            Event::Activate(id) => {
                let view = previous.ok_or(())?;
                if id != view.button.0 {
                    return Err(());
                }
                present = Some(
                    view.rows
                        .iter()
                        .find(|r| r.id == view.selected)
                        .ok_or(())?
                        .item,
                );
                view
            }
            Event::Playback(_) => previous.ok_or(())?,
        };
        Ok(Proposal { view, present })
    }
}

#[cfg(not(feature = "interpreter"))]
export!(List);

#[cfg(feature = "interpreter")]
mod core_adapter;
