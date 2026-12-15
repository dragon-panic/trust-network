//! Files chooses views and available actions. An action is a proposal for a
//! single activation. Selection, private text and side effects stay in the host.
wit_bindgen::generate!({ path:"../wit-resources",world:"workspace" });
use exports::tn::local::resources::{Guest, Model, Proposal};

struct Files;
impl Guest for Files {
    fn step(model: Model) -> Result<Proposal, ()> {
        let (title, mut menu, selection) = match model.page.as_str() {
            "shares" => (
                "Shared by me",
                vec!["new", "retry", "search", "refresh", "reindex", "history"],
                vec!["details", "edit", "link", "stop", "download", "check"],
            ),
            "library" => (
                "Private IDS",
                vec!["import", "folder", "retry", "refresh", "search", "new"],
                vec!["details", "download", "check", "retain", "replace", "share"],
            ),
            "local" => (
                "Local files",
                vec!["import", "folder", "retry", "new", "search"],
                vec!["details", "save", "share", "remove", "check"],
            ),
            "received" => (
                "Download from link",
                vec!["open"],
                vec!["details", "download", "save", "check"],
            ),
            _ => return Err(()),
        };
        let selected = model
            .selected
            .filter(|h| model.entries.iter().any(|e| e.handle == *h));
        let invoke = match model.activation {
            Some(action) if selection.contains(&action.as_str()) => {
                Some((action, Some(selected.ok_or(())?)))
            }
            Some(action) if menu.contains(&action.as_str()) => Some((action, None)),
            Some(_) => return Err(()),
            None => None,
        };
        if selected.is_some() {
            menu.extend(selection);
        }
        Ok(Proposal {
            heading: format!("Files / {title}"),
            rows: model
                .entries
                .into_iter()
                .map(|e| format!("{}   {}", e.label, e.status))
                .collect(),
            actions: menu.into_iter().map(String::from).collect(),
            invoke,
        })
    }
}
export!(Files);
