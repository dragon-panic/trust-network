//! Kerux's small screening-room application. The host supplies authorized
//! choices and reports what actually happened to each presentation request.
wit_bindgen::generate!({ path: "../wit", world: "player" });

use exports::tn::local::application::{Event, Guest, Playback, Proposal, View};

struct Kerux;

impl Guest for Kerux {
    fn step(previous: Option<View>, event: Event) -> Result<Proposal, ()> {
        const WATCH: u8 = 254;
        const LIBRARY: &str = "Kerux / Library";
        let mut present = None;
        let view = match event {
            Event::Open((rows, _)) => View {
                heading: LIBRARY.into(),
                selected: rows.first().ok_or(())?.id,
                rows,
                button: (WATCH, "Watch film".into()),
            },
            action => {
                let mut view = previous.ok_or(())?;
                match action {
                    Event::Select(id) if view.rows.iter().any(|r| r.id == id) => view.selected = id,
                    Event::Activate(WATCH) => {
                        present = Some(
                            view.rows
                                .iter()
                                .find(|r| r.id == view.selected)
                                .ok_or(())?
                                .item,
                        );
                    }
                    Event::Playback((_, state)) => {
                        view.heading = match state {
                            Playback::Playing => "Kerux / Screening",
                            Playback::Paused => "Kerux / Intermission",
                            Playback::Ended | Playback::Stopped => LIBRARY,
                        }
                        .into();
                    }
                    _ => return Err(()),
                }
                view
            }
        };
        Ok(Proposal { view, present })
    }
}

export!(Kerux);
