//! Private file views. Only ephemeral references cross the interface.
use super::*;
use FileAction::*;
const OWNER: bool = cfg!(feature = "files");
const FILE: &str = "tn/sealed-file";
const ROW: &str = "tn/file-row";

// Button numbers are private to this component.
const BUTTONS: &[(FileAction, &str)] = &[
    (Unlock, "Open library"),
    (Setup, "Set up library"),
    (Library, "Private IDS"),
    (Shares, "Shared by me"),
    (Local, "Local files"),
    (Received, "Received"),
    (Next, "Next page"),
    (Previous, "Previous page"),
    (Refresh, "Refresh"),
    (Search, "Search"),
    (Details, "Details"),
    (Verify, "Verify"),
    (Download, "Download"),
    (Remove, "Remove local copy"),
    (Play, "Play"),
    (ImportFile, "Import file"),
    (Folder, "Import folder"),
    (Save, "Save"),
    (Replace, "Replace"),
    (Retain, "Retain"),
    (Retry, "Retry pending request"),
    (CreateShare, "New share"),
    (Share, "Share"),
    (Edit, "Edit share"),
    (Withdraw, "Stop sharing"),
    (Link, "Save link"),
    (OpenLink, "Open link"),
    (Reindex, "Rebuild index"),
    (History, "History"),
];

fn button(action: FileAction) -> Control {
    let (n, (_, label)) = BUTTONS
        .iter()
        .enumerate()
        .find(|(_, (a, _))| *a == action)
        .unwrap();
    Control::Button((n as u32 + 1, (*label).into()))
}

fn selected(action: FileAction) -> bool {
    matches!(
        action,
        Details
            | Verify
            | Download
            | Remove
            | Play
            | Save
            | Replace
            | Retain
            | Share
            | Edit
            | Withdraw
            | Link
    )
}

fn token(state: &[u8], index: usize) -> Result<Item, String> {
    let start = 2 + index * 8;
    let bytes = state.get(start..start + 8).ok_or("missing row")?;
    Ok(Item {
        token: u64::from_le_bytes(bytes.try_into().unwrap()),
        schema: if state[1] == 1 { FILE } else { ROW }.into(),
    })
}

impl Guest for App {
    fn step(mut state: Vec<u8>, input: Event) -> Result<Frame, String> {
        let mut controls = Vec::new();
        let mut proposal = None;
        match input {
            Event::Open(start) => {
                state = vec![0, 0];
                if let Some(intent) = start.request {
                    match (intent.action, intent.input) {
                        (Verb::Pick, None) if OWNER => state[0] = 2,
                        (Verb::View, Some(item)) if !OWNER && item.schema == FILE => {
                            state[0] = 1;
                            state[1] = 1;
                            state.extend(item.token.to_le_bytes());
                        }
                        _ => return Err("unsupported request".into()),
                    }
                }
                controls.push(button(Unlock));
                if OWNER && state[0] == 0 {
                    controls.push(button(Setup));
                }
            }
            Event::Activate(90) => proposal = Some(Effect::Finish(Some(token(&state, 0)?))),
            Event::Activate(91) => {
                proposal = Some(Effect::Invoke(Intent {
                    action: Verb::View,
                    input: Some(token(&state, 0)?),
                    schema: FILE.into(),
                    scope: Access::Read,
                }))
            }
            Event::Activate(id) => {
                let (action, target) = if id >= 100 {
                    (Select, Some(token(&state, (id - 99) as usize)?))
                } else {
                    let action = BUTTONS.get(id.wrapping_sub(1) as usize).ok_or("button")?.0;
                    let target = if selected(action) || action == Unlock && state[0] == 1 {
                        Some(token(&state, 0)?)
                    } else {
                        None
                    };
                    (action, target)
                };
                proposal = Some(Effect::Files(FileRequest { action, target }));
            }
            Event::Reply(Outcome::Files(page)) => {
                let mode = state[0];
                state = vec![mode, u8::from(page.location == FileLocation::Library)];
                let has_row = page.selected.is_some();
                state.extend(page.selected.map_or(0, |item| item.token).to_le_bytes());
                let title = match page.location {
                    FileLocation::Library => "Private IDS",
                    FileLocation::Shares => "Shared by me",
                    FileLocation::Local if !OWNER => "Offline",
                    FileLocation::Local => "Local files",
                    FileLocation::Received => "Download from link",
                };
                let role = if OWNER {
                    "Files"
                } else if cfg!(feature = "wave") {
                    "Wave"
                } else {
                    "Viewer"
                };
                controls.push(Control::Heading(format!(
                    "{role} / {title}    {} entries",
                    page.count
                )));
                if !page.status.is_empty() {
                    controls.push(Control::Status(page.status));
                }
                if page.entries.is_empty() {
                    controls.push(Control::Label("No entries".into()));
                } else {
                    controls.push(Control::Group(Group {
                        label: "Entries".into(),
                        kind: GroupKind::List,
                        count: page.entries.len() as u32,
                    }));
                }
                for (i, entry) in page.entries.into_iter().enumerate() {
                    let mark = if entry.target.token == token(&state, 0)?.token {
                        "*"
                    } else {
                        " "
                    };
                    state.extend(entry.target.token.to_le_bytes());
                    controls.push(Control::Button((
                        100 + i as u32,
                        format!("{mark} {}  {}", i + 1, entry.label),
                    )));
                }
                let start = controls.len();
                let mut actions = Vec::new();
                if mode == 1 {
                    if cfg!(feature = "wave") {
                        actions.extend([Details, Play]);
                    } else {
                        actions.extend([Play, Download, Details]);
                    }
                } else if mode == 2 {
                    if has_row {
                        controls.push(Control::Button((90, "Return selected file".into())));
                    }
                    actions.extend([Search, Refresh]);
                } else {
                    if !page.offline && !page.visitor {
                        actions.push(Library);
                    }
                    if OWNER && !page.visitor {
                        actions.push(Shares);
                    }
                    actions.push(Local);
                    if !page.offline {
                        actions.push(Received);
                    }
                    actions.extend([Refresh, Search]);
                    if OWNER && !page.offline && !page.visitor {
                        actions.push(Retry);
                    }
                    match page.location {
                        FileLocation::Shares => {
                            actions.push(History);
                            if !page.offline {
                                actions.extend([
                                    CreateShare,
                                    Reindex,
                                    Edit,
                                    Link,
                                    Withdraw,
                                    Download,
                                    Verify,
                                ]);
                            }
                        }
                        FileLocation::Library => {
                            if OWNER {
                                actions.extend([
                                    ImportFile,
                                    Folder,
                                    CreateShare,
                                    Retain,
                                    Replace,
                                    Share,
                                ]);
                                if has_row {
                                    controls.push(Control::Button((91, "Open with".into())));
                                }
                            }
                            actions.extend([Download, Verify]);
                        }
                        FileLocation::Local => {
                            if OWNER && !page.visitor {
                                actions.extend([ImportFile, Folder]);
                                if !page.offline {
                                    actions.extend([Save, Share]);
                                }
                            }
                            actions.extend([Verify, Remove]);
                        }
                        FileLocation::Received => {
                            if !page.visitor {
                                actions.push(OpenLink);
                            }
                            actions.extend([Download, Verify]);
                            if OWNER && !page.visitor {
                                actions.push(Save);
                            }
                        }
                    }
                    if !OWNER {
                        actions.push(Play);
                    }
                    actions.push(Details);
                }
                if page.count > 12 {
                    actions.extend([Next, Previous]);
                }
                controls.extend(
                    actions
                        .into_iter()
                        .filter(|a| has_row || !selected(*a))
                        .map(button),
                );
                if controls.len() > start {
                    controls.insert(
                        start,
                        Control::Group(Group {
                            label: "Actions".into(),
                            kind: GroupKind::Section,
                            count: (controls.len() - start) as u32,
                        }),
                    );
                }
            }
            Event::Reply(Outcome::Refused(reason)) => {
                let message = match reason {
                    Refusal::Cancelled => "Cancelled. Refresh to return to your files.",
                    Refusal::Denied => "Denied. You can return to your files.",
                    Refusal::Indeterminate => "No reply. Check the last request before retrying.",
                    Refusal::Conflict => "The selection changed. Refresh to see the current version.",
                    _ => "Files unavailable. Check the network and open the library again.",
                };
                controls.push(Control::Status(message.into()));
                controls.push(button(if state.len() > 10 { Refresh } else { Unlock }));
            }
            Event::Reply(_) => controls.push(button(Refresh)),
            _ => return Err("unknown event".into()),
        }
        Ok(Frame {
            messages: Vec::new(),
            bindings: Vec::new(),
            state,
            controls,
            proposal,
        })
    }
}
