include!("../../../guest-kit/bindings.rs");
sandbox!(App, "../../guest-kit/wit-host");

#[allow(dead_code)]
#[path = "../../shared/fields.rs"]
mod fields;
use fields::button;

struct App;
const OPEN: u32 = 100;

fn group(kind: GroupKind, label: &str, count: usize) -> Control {
    Control::Group(Group {
        kind,
        label: label.into(),
        count: count as u32,
    })
}

fn item(token: u64) -> Item {
    Item {
        schema: "text/plain".into(),
        token,
    }
}

#[derive(Default)]
struct Draft {
    text: String,
    // Direct launches and Create requests share the no-input key.
    other: String,
    notebook: bool,
    token: u64,
    dirty: bool,
    saved: bool,
    listing: bool,
    rows: Vec<Entry>,
}

impl Draft {
    fn load(bytes: &[u8]) -> Result<Self, String> {
        if bytes.is_empty() {
            return Ok(Self::default());
        }
        if bytes[0] <= 1 {
            return Ok(Self {
                text: std::str::from_utf8(bytes.get(9..).ok_or("short draft")?)
                    .map_err(|_| "invalid draft")?
                    .into(),
                dirty: bytes[0] == 0,
                ..Self::default()
            });
        }
        let (header, mut rest) = bytes.split_at_checked(5).ok_or("short header")?;
        fn token(bytes: &mut &[u8]) -> Result<u64, String> {
            let (value, rest) = bytes.split_at_checked(8).ok_or("short draft")?;
            *bytes = rest;
            Ok(u64::from_le_bytes(value.try_into().unwrap()))
        }
        fn string(bytes: &mut &[u8]) -> Result<String, String> {
            Ok(std::str::from_utf8(fields::take(bytes)?)
                .map_err(|_| "invalid draft")?
                .into())
        }
        let mut draft = Self {
            notebook: header[1] != 0,
            dirty: header[2] != 0,
            saved: header[3] != 0,
            listing: header[4] != 0,
            token: token(&mut rest)?,
            text: string(&mut rest)?,
            other: string(&mut rest)?,
            rows: Vec::new(),
        };
        while !rest.is_empty() {
            draft.rows.push(Entry {
                target: item(token(&mut rest)?),
                label: string(&mut rest)?,
            });
        }
        Ok(draft)
    }

    fn encode(&self) -> Result<Vec<u8>, String> {
        let mut bytes = vec![
            2,
            self.notebook as u8,
            self.dirty as u8,
            self.saved as u8,
            self.listing as u8,
        ];
        bytes.extend(self.token.to_le_bytes());
        fields::put(&mut bytes, self.text.as_bytes())?;
        fields::put(&mut bytes, self.other.as_bytes())?;
        for row in &self.rows {
            bytes.extend(row.target.token.to_le_bytes());
            fields::put(&mut bytes, row.label.as_bytes())?;
        }
        Ok(bytes)
    }

    fn reset(&mut self) {
        self.text.clear();
        self.dirty = false;
        self.saved = false;
        self.token = 0;
        self.close_list();
    }

    fn close_list(&mut self) {
        self.listing = false;
        self.rows.clear();
    }

    fn controls(&self, status: &str) -> Vec<Control> {
        let field = Field {
            id: 7,
            label: "Text".into(),
            value: self.text.clone(),
        };
        let mut controls = Vec::new();
        if self.notebook {
            // Keep the first result first in keyboard order. The editor stays
            // available even when the list is empty or a read was refused.
            if !self.rows.is_empty() {
                controls.push(group(GroupKind::List, "My notes", self.rows.len()));
                for (index, entry) in self.rows.iter().enumerate() {
                    controls.push(button(OPEN + index as u32, &entry.label));
                }
                if self.rows.len() == 32 {
                    controls.push(Control::Label("Showing up to 32 notes.".into()));
                }
            }
            controls.push(group(GroupKind::Section, "Editor", 2));
            controls.push(Control::Heading(if self.token == 0 {
                "New note".into()
            } else {
                "Editing saved note".into()
            }));
            controls.push(Control::Multiline(field));
            let count = 2 + usize::from(self.dirty) + usize::from(!status.is_empty());
            controls.push(group(GroupKind::Section, "Save", count));
            controls.push(button(
                9,
                if self.token == 0 {
                    "Save note"
                } else {
                    "Save changes"
                },
            ));
            controls.push(Control::Label(
                "Saves to your notes collection on the active network.".into(),
            ));
            if self.dirty {
                controls.push(Control::Status("Unsaved changes".into()));
            }
        } else {
            controls.extend([Control::TextField(field), button(9, "Save")]);
            if self.token != 0 {
                controls.push(button(8, "Read original"));
            }
            if self.saved {
                controls.push(button(10, "Return saved text"));
            }
        }
        if !status.is_empty() {
            controls.push(Control::Status(status.into()));
        }
        if self.notebook {
            controls.push(group(GroupKind::Section, "Navigation", 2));
            controls.push(button(
                11,
                if self.listing {
                    "Refresh notes"
                } else {
                    "Open saved notes"
                },
            ));
            controls.push(button(12, "New note"));
            if self.listing && self.rows.is_empty() {
                controls.push(group(GroupKind::List, "My notes", 1));
                controls.push(Control::Label("No notes saved here yet.".into()));
            }
        }
        controls
    }
}

impl Guest for App {
    fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
        let mut draft = Draft::load(&state)?;
        let mut proposal = None;
        let mut status = "";
        let mut confirm = None;
        match input {
            Event::Open(start) => {
                let library = start.available.contains(&Feature::Library);
                let notebook = library && start.request.is_none();
                // Never reuse restored references, even in the same persona.
                if draft.notebook && !draft.dirty {
                    draft.text.clear();
                }
                if library && notebook != draft.notebook && state.first() == Some(&2) {
                    std::mem::swap(&mut draft.text, &mut draft.other);
                }
                draft.notebook = notebook;
                draft.saved = false;
                draft.dirty = !draft.text.is_empty();
                draft.close_list();
                draft.token = start.request.and_then(|r| r.input).map_or(0, |i| i.token);
                if notebook && draft.dirty {
                    status = "Recovered draft. Saving creates a new note.";
                }
            }
            Event::Activate(8) if draft.token != 0 => {
                proposal = Some(Effect::ReadText(item(draft.token)))
            }
            Event::Activate(id @ (11 | 12)) if draft.dirty => confirm = Some(id),
            Event::Activate(13) => (),
            Event::Activate(11 | 14) => {
                draft.close_list();
                proposal = Some(Effect::ListItems);
            }
            Event::Activate(12 | 15) => draft.reset(),
            Event::Reply(Outcome::Entries(entries)) => {
                draft.reset();
                draft.listing = true;
                draft.rows = entries
                    .into_iter()
                    .filter(|e| e.target.schema == "text/plain")
                    .take(32)
                    .map(|mut entry| {
                        entry.label = entry.label.chars().take(56).collect();
                        entry
                    })
                    .collect();
            }
            Event::Activate(id) if id >= OPEN => {
                let row = draft.rows.get((id - OPEN) as usize).ok_or("missing note")?;
                draft.token = row.target.token;
                proposal = Some(Effect::ReadText(item(draft.token)));
            }
            Event::Reply(Outcome::Content(value)) => {
                draft.text = value;
                draft.dirty = false;
                draft.close_list();
            }
            Event::Change((7, value)) => {
                draft.close_list();
                draft.text = value;
                draft.dirty = true;
                draft.saved = false;
            }
            Event::Activate(10) if draft.saved => {
                proposal = Some(Effect::Finish(Some(item(draft.token))))
            }
            Event::Activate(9) if draft.notebook && draft.text.trim().is_empty() => {
                status = "Write a note first."
            }
            Event::Activate(9) => {
                proposal = Some(Effect::SaveText(Write {
                    previous: (draft.token != 0).then(|| item(draft.token)),
                    value: draft.text.clone(),
                }))
            }
            Event::Reply(Outcome::Refused(_)) if draft.listing => {
                // A row selected for reading never becomes a revision target
                // until the read succeeds.
                draft.token = 0;
                status = "Could not open that selection."
            }
            Event::Reply(Outcome::Refused(Refusal::Denied)) => status = "Denied. Draft retained",
            Event::Reply(Outcome::Refused(_)) => status = "Unavailable. Draft retained",
            Event::Reply(Outcome::Completed(Some(revision))) => {
                draft.token = revision.token;
                draft.saved = true;
                draft.dirty = false;
                status = "Saved";
            }
            _ => return Err("unknown event".into()),
        }
        let controls = if let Some(action) = confirm {
            vec![
                Control::Heading("Discard unsaved changes?".into()),
                button(13, "Keep editing"),
                button(
                    action + 3,
                    if action == 11 {
                        "Discard and browse notes"
                    } else {
                        "Discard and start a new note"
                    },
                ),
            ]
        } else if proposal.is_some() && draft.notebook {
            vec![Control::Label("Waiting for approval".into())]
        } else {
            draft.controls(status)
        };
        Ok(Frame {
            messages: Vec::new(),
            bindings: Vec::new(),
            state: draft.encode()?,
            controls,
            proposal,
        })
    }
}

#[cfg(test)]
mod tests;
