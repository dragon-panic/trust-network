//! The player sees only independently authorized entries in a media library.
wit_bindgen::generate!({ path:"../wit-resources",world:"workspace" });
use exports::tn::local::resources::{Guest, Model, Proposal};

struct Viewer;
impl Guest for Viewer {
    fn step(model: Model) -> Result<Proposal, ()> {
        let title = match model.page.as_str() {
            "library" => "Private IDS",
            "received" => "Open a link",
            "local" => "Offline",
            _ => return Err(()),
        };
        let mut actions = vec!["refresh".to_string()];
        if model.page == "received" {
            actions.push("open".to_string());
        }
        if model
            .selected
            .is_some_and(|h| model.entries.iter().any(|e| e.handle == h))
        {
            actions.push("play".to_string());
            actions.push(
                if model.page == "local" {
                    "remove"
                } else {
                    "download"
                }
                .to_string(),
            );
        }
        let invoke = match model.activation {
            Some(action) if actions.contains(&action) => {
                let target = if matches!(action.as_str(), "open" | "refresh") {
                    None
                } else {
                    model.selected
                };
                Some((action, target))
            }
            Some(_) => return Err(()),
            None => None,
        };
        Ok(Proposal {
            heading: format!("Viewer / {title}"),
            rows: model
                .entries
                .into_iter()
                .map(|e| format!("{}   {}", e.label, e.status))
                .collect(),
            actions,
            invoke,
        })
    }
}
export!(Viewer);
