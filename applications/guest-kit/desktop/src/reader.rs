//! Choosing a reader changes presentation. Follows and proofs belong to the participant.
use super::{fields::*, *};

const LABELS: &[&str] = &[
    "Address",
    "Directory GUID (empty for fresh)",
    "Maximum age (seconds)",
    "Archive GUID (if needed)",
    "Private collection GUID",
    "Follow key",
    "Label",
    "Reading state key (empty to create)",
    "Entry ID",
    "Page number",
];

fn request(id: u32, f: &[String]) -> Result<ReadingRequest, String> {
    use ReadingRequest::*;
    let address = f[0].clone();
    let directory = f[1].clone();
    let age = || f[2].parse().map_err(|_| "Enter an age in seconds");
    let collection = f[4].clone();
    Ok(match id {
        1000.. => OpenReference(id - 1000),
        14 => ReturnToList,
        1 => Direct(address),
        2 => Public(Lookup {
            address,
            directory,
            max_age: age()?,
        }),
        3 => Save((address, f[3].clone())),
        4 => Historical(address),
        5 => Extract(address),
        6 | 7 => Follow(Subscription {
            collection,
            address,
            label: f[6].clone(),
            notify: id == 6,
            max_age: age()?,
        }),
        8 | 9 => Refresh(RefreshRequest {
            collection,
            key: f[5].clone(),
            public: id == 9,
            directory,
        }),
        10 => Mark(ReadingMark {
            collection,
            key: f[7].clone(),
            address,
            entry_id: f[8].clone(),
        }),
        11 => ReadingState((collection, f[7].clone())),
        12 => Group,
        13 => Page(f[9].parse().map_err(|_| "Enter a page number")?),
        _ => return Err("unsupported action".into()),
    })
}

impl Guest for App {
    fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
        let mut fields = load(&state)?;
        if fields.is_empty() {
            fields = vec![String::new(); LABELS.len()];
            fields[2] = "0".into();
            fields[9] = "1".into();
        }
        if fields.len() != LABELS.len() {
            return Err("invalid saved form".into());
        }
        let mut message = String::new();
        let mut references = vec![];
        let mut proposal = None;
        match input {
            Event::Open(_) => (),
            Event::Change((id, text)) => fields[id as usize - 100] = text,
            Event::Activate(99) => (),
            Event::Activate(id @ (15 | 16)) => {
                let current = fields[9].parse::<u32>().unwrap_or(1);
                let page = if id == 15 {
                    current.saturating_sub(1).max(1)
                } else {
                    current.saturating_add(1)
                };
                fields[9] = page.to_string();
                proposal = Some(Effect::Reading(ReadingRequest::Page(page)));
            }
            Event::Activate(id) => match request(id, &fields) {
                Ok(request) => {
                    if !matches!(request, ReadingRequest::Page(_)) {
                        fields[9] = "1".into();
                    }
                    proposal = Some(Effect::Reading(request));
                }
                Err(e) => message = e,
            },
            Event::Reply(Outcome::Edition((text, choices))) => {
                message = text;
                references = choices;
            }
            Event::Reply(Outcome::Content(text)) => message = text,
            Event::Reply(Outcome::Refused(reason)) => {
                message = match reason {
                    Refusal::Cancelled => "Cancelled. Your address is still here.",
                    Refusal::Denied => "Denied. You can change the address or try again.",
                    Refusal::Indeterminate => "No reply. Check the current version before retrying.",
                    Refusal::Conflict => "The reading record changed. Refresh to see it.",
                    _ => "That request is unavailable. Check the address and network.",
                }
                .into();
            }
            _ => return Err("invalid reply".into()),
        }
        let saved = match save(&fields) {
            Ok(data) => data,
            Err(_) => {
                fields = load(&state)?;
                message = "Form full. Previous version retained".into();
                state
            }
        };
        let mut controls = form(LABELS, &fields);
        let mut actions = vec![
            button(1, "Open directly"),
            button(2, "Read public edition or work"),
            button(3, "Save public copy"),
            button(4, "Verify saved copy"),
            button(5, "Extract saved copy"),
            button(6, "Follow privately"),
            button(7, "Follow quietly"),
            button(8, "Refresh direct follow"),
            button(9, "Refresh public follow"),
            button(10, "Mark entry read"),
            button(11, "Read private state"),
            button(12, "Group open editions"),
            button(13, "Show page"),
            button(14, "Return to last list"),
        ];
        if cfg!(feature = "gazette") {
            actions.rotate_left(5);
            controls.insert(0, Control::Label("Gazette / Subscriptions".into()));
        }
        #[cfg(feature = "reader")]
        let more = if fields[1].is_empty() {
            let mut extra = controls.split_off(1);
            controls.push(actions.remove(1));
            extra.append(&mut actions);
            extra
        } else {
            vec![]
        };
        controls.extend(actions);
        if !references.is_empty() {
            controls.push(Control::Group(Group {
                label: "Entries".into(),
                kind: GroupKind::List,
                count: references.len() as u32,
            }));
        }
        for entry in references {
            controls.push(button(1000 + entry.id, &format!("Open {}", entry.label)));
        }
        if !message.is_empty() {
            controls.push(Control::Status(message));
            controls.push(button(15, "Previous page"));
            controls.push(button(16, "Next page"));
            controls.push(button(99, "Back to form"));
        }
        // Keep the address, public read and its results together.
        #[cfg(feature = "reader")]
        if !more.is_empty() {
            controls.push(Control::Group(Group {
                label: "More reading options".into(),
                kind: GroupKind::Details,
                count: more.len() as u32,
            }));
            controls.extend(more);
        }
        Ok(Frame {
            messages: Vec::new(),
            bindings: Vec::new(),
            state: saved,
            controls,
            proposal,
        })
    }
}
