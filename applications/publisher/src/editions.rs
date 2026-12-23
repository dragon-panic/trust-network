//! Build a selection from arbitrary addresses and one-use picker results.
//! Entry IDs and citation names are independent of their display order.
use super::{fields::*, *};

const LABELS: &[&str] = &[
    "Destination (home or stable address)",
    "Expected revision",
    "Form (single, set, ordered_list, feed)",
    "Title",
    "Description",
    "Entry ID",
    "Entry title",
    "Summary",
    "Reference name",
    "Target address",
    "Link (as given or follow)",
    "Attach signed review (yes/no)",
    "Public decision address",
    "Expected release sequence",
    "Directory GUID",
    "Review text",
    "Post",
    "Expected work revision",
];
const WIDTH: usize = 9;
const FILE: &str = "tn/sealed-file";

fn collect(fields: &[String]) -> Result<Selection, String> {
    let mut entries = Vec::<Announcement>::new();
    for row in fields[LABELS.len()..].chunks_exact(WIDTH) {
        let target = if row[7].is_empty() {
            CitationTarget::Address(row[4].clone())
        } else {
            CitationTarget::Selected(Item {
                schema: row[7].clone(),
                token: row[8].parse().map_err(|_| "Choose the item again")?,
            })
        };
        let reference = Citation {
            name: row[3].clone(),
            target,
            following: row[5] == "follow",
            include_review: row[6] == "yes",
        };
        if let Some(entry) = entries.iter_mut().find(|e| e.id == row[0]) {
            entry.references.push(reference);
        } else {
            entries.push(Announcement {
                id: row[0].clone(),
                title: row[1].clone(),
                summary: row[2].clone(),
                references: vec![reference],
            });
        }
    }
    Ok(Selection {
        destination: fields[0].clone(),
        expected: fields[1].parse().map_err(|_| "Enter expected revision")?,
        form: match fields[2].as_str() {
            "single" => PublicationForm::Single,
            "set" => PublicationForm::Set,
            "ordered_list" => PublicationForm::OrderedList,
            "feed" => PublicationForm::Feed,
            _ => return Err("Choose a document form".into()),
        },
        title: fields[3].clone(),
        description: fields[4].clone(),
        entries,
    })
}

fn append(fields: &mut Vec<String>, item: Option<Item>) -> Result<(), String> {
    if fields[5].is_empty() || fields[8].is_empty() || (item.is_none() && fields[9].is_empty()) {
        return Err("Supply entry ID, reference name and a target".into());
    }
    if !matches!(fields[10].as_str(), "as given" | "follow")
        || !matches!(fields[11].as_str(), "yes" | "no")
    {
        return Err("Check link and review choices".into());
    }
    let rows = &fields[LABELS.len()..];
    if rows.len() >= 9 * WIDTH {
        return Err("This editor accepts nine references".into());
    }
    if rows
        .chunks_exact(WIDTH)
        .any(|r| r[0] == fields[5] && r[3] == fields[8])
    {
        return Err("Use a distinct reference name or remove the old reference".into());
    }
    let mut row = fields[5..=11].to_vec();
    if let Some(item) = item {
        row[4].clear();
        row.extend([item.schema, item.token.to_string()]);
    } else {
        row.extend([String::new(), String::new()]);
    }
    fields.extend(row);
    Ok(())
}

fn work(id: u32, f: &[String]) -> Result<WriteWork, String> {
    let rows = &f[LABELS.len()..];
    let prior = rows
        .chunks_exact(WIDTH)
        .find(|r| r[0] == f[5] && r[3] == f[8]);
    if prior.is_none() && rows.len() >= 9 * WIDTH {
        return Err("Remove a reference first".into());
    }
    let source = if id == 16 || id == 17 {
        let row = prior.ok_or("Select text or a file for this entry and reference first")?;
        let token = Item {
            schema: row[7].clone(),
            token: row[8].parse().map_err(|_| "Choose the item again")?,
        };
        if id == 17 {
            WorkSource::Rendition(token)
        } else {
            WorkSource::Selected(token)
        }
    } else {
        if f[16].trim().is_empty() {
            return Err("Write a post first".into());
        }
        WorkSource::Text(f[16].clone())
    };
    Ok(WriteWork {
        destination: f[0].clone(),
        expected: f[17].parse().map_err(|_| "Enter expected work revision")?,
        entry_id: f[5].clone(),
        name: f[8].clone(),
        source,
        publish: if id == 14 {
            Some(f[13].parse().map_err(|_| "Enter the release sequence")?)
        } else {
            None
        },
    })
}

fn attach(f: &mut Vec<String>, saved: AcceptedWork) -> String {
    f[12] = saved.address.clone();
    f[17] = saved.revision.to_string();
    if let Some(row) = f[LABELS.len()..]
        .chunks_exact_mut(WIDTH)
        .find(|r| r[0] == saved.entry_id && r[3] == saved.name)
    {
        row[4] = saved.address;
        row[5] = "as given".into();
        row[6] = "no".into();
        row[7].clear();
        row[8].clear();
    } else if f.len() < LABELS.len() + 9 * WIDTH {
        f.extend([
            saved.entry_id,
            f[6].clone(),
            f[7].clone(),
            saved.name,
            saved.address,
            "as given".into(),
            "no".into(),
            String::new(),
            String::new(),
        ]);
    } else {
        return format!(
            "{} · Draft full. Copy the public decision address.",
            saved.status
        );
    }
    format!(
        "{} · Exact reference attached. Review the edition separately.",
        saved.status
    )
}

fn propose(id: u32, f: &mut Vec<String>) -> Result<Option<Effect>, String> {
    let decision = || -> Result<Decision, String> {
        Ok(Decision {
            address: f[12].clone(),
            expected: f[13].parse().map_err(|_| "Enter the release sequence")?,
        })
    };
    let request = match id {
        1 | 2 | 4 => {
            if f[5].is_empty() || f[8].is_empty() {
                return Err("Enter an entry ID and reference name first".into());
            }
            return Ok(Some(Effect::Invoke(Intent {
                action: if id == 1 { Verb::Create } else { Verb::Pick },
                input: None,
                schema: if id == 2 { FILE } else { "text/plain" }.into(),
                scope: if id == 2 {
                    Access::Reference
                } else {
                    Access::Read
                },
            })));
        }
        3 => {
            append(f, None)?;
            return Ok(None);
        }
        5 => {
            let row = f[LABELS.len()..]
                .chunks_exact(WIDTH)
                .rev()
                .find(|r| r[7] == "text/plain")
                .ok_or("Choose text first")?;
            return Ok(Some(Effect::ReadText(Item {
                token: row[8].parse().map_err(|_| "Choose text again")?,
                schema: row[7].clone(),
            })));
        }
        6 => EditionRequest::Submit(collect(f)?),
        14..=17 => EditionRequest::Work(work(id, f)?),
        7 => EditionRequest::Reconcile,
        18 => EditionRequest::Disclose("tn-works".into()),
        8 => EditionRequest::Disclose(f[0].clone()),
        9 => EditionRequest::Release(decision()?),
        10 => EditionRequest::Suspend(decision()?),
        11 => EditionRequest::Seed((f[12].clone(), f[14].clone())),
        12 | 13 => EditionRequest::Review(Endorsement {
            address: f[9].clone(),
            text: f[15].clone(),
            public: id == 12,
        }),
        200..=208 => {
            let start = LABELS.len() + (id - 200) as usize * WIDTH;
            if start + WIDTH <= f.len() {
                f.drain(start..start + WIDTH);
            }
            return Ok(None);
        }
        _ => return Err("Unknown control".into()),
    };
    Ok(Some(Effect::Editions(request)))
}

mod feeds;
use feeds::{Feeds, Page};

fn blank() -> Vec<String> {
    let mut f = vec![String::new(); LABELS.len()];
    for (index, value) in [
        (0, "home"),
        (1, "0"),
        (2, "feed"),
        (5, "entry-1"),
        (8, "item"),
        (10, "as given"),
        (11, "no"),
        (13, "0"),
        (17, "0"),
    ] {
        f[index] = value.into();
    }
    f
}

pub fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
    let (mut feeds, mut f) = Feeds::load(&state)?;
    let mut message = String::new();
    let mut address = None;
    let mut proposal = None;
    if matches!(input, Event::Open(_)) {
        for row in f[LABELS.len()..].chunks_exact_mut(WIDTH) {
            row[8].clear();
        }
    }
    match input {
        Event::Activate(22) => feeds.page = Page::Advanced,
        Event::Activate(23) => feeds.resume(),
        input if feeds.page != Page::Advanced => {
            proposal = feeds.event(input, &mut message, &mut address)?;
        }
        Event::Open(_) => (),
        Event::Change((id @ 100..=117, value)) => {
            if matches!(id, 100 | 105 | 108) && f[id as usize - 100] != value {
                f[17] = "0".into();
            }
            f[id as usize - 100] = value;
        }
        Event::Activate(19) => {
            return Ok(Frame {
                messages: Vec::new(),
                bindings: Vec::new(),
                state,
                controls: vec![
                    Control::Label("Public server locations".into()),
                    Control::Label("Sharing a location leaves unpublished content private.".into()),
                    button(8, "Share publication location"),
                    button(18, "Share works location"),
                    button(99, "Back to form"),
                ],
                proposal: None,
            });
        }
        Event::Activate(99) => (),
        Event::Activate(id) => match propose(id, &mut f) {
            Ok(effect) => proposal = effect,
            Err(e) => message = e,
        },
        Event::Reply(Outcome::Completed(Some(item))) => match append(&mut f, Some(item)) {
            Ok(()) => message = "Reference received".into(),
            Err(e) => message = e,
        },
        Event::Reply(Outcome::Work(saved)) => message = attach(&mut f, saved),
        Event::Reply(Outcome::Content(text)) => message = text,
        Event::Reply(Outcome::Refused(reason)) => message = format!("{reason:?}"),
        _ => return Err("invalid reply".into()),
    }
    if proposal.is_some() {
        // No input is accepted until the host answers. Do not rebuild the
        // entire editing surface while lowering a large streamed selection.
        return Ok(Frame {
            messages: Vec::new(),
            bindings: Vec::new(),
            state: if feeds.page != Page::Advanced {
                feeds.save(&f)?
            } else {
                state
            },
            controls: vec![Control::Label("Awaiting host".into())],
            proposal,
        });
    }
    let saved = match feeds.save(&f) {
        Ok(s) => s,
        Err(_) => {
            (feeds, f) = Feeds::load(&state)?;
            message = "Draft full. Previous version retained".into();
            state
        }
    };
    if feeds.page != Page::Advanced {
        let mut messages = Vec::new();
        let controls = feeds.controls(message, address, &mut messages)?;
        return Ok(Frame {
            messages,
            bindings: feeds.bindings(),
            state: saved,
            controls,
            proposal,
        });
    }
    let mut controls = form(LABELS, &f);
    controls.extend([
        button(14, "Publish post for everyone"),
        button(15, "Save post without releasing"),
        button(16, "Make a separate work from selection"),
        button(17, "Make a flattened photo from selection"),
        button(1, "Write text"),
        button(4, "Choose text"),
        button(2, "Choose from Files"),
        button(3, "Add target address"),
        button(5, "Read selected text"),
        button(6, "Preview edition"),
        button(7, "Reconcile submission"),
        button(9, "Release or restore exact edition for everyone"),
        button(10, "Suspend release"),
        button(11, "Seed Directory"),
        button(12, "Review public target"),
        button(13, "Review direct target"),
        button(19, "Advanced settings"),
        button(23, "Back to my feed"),
    ]);
    for (i, row) in f[LABELS.len()..].chunks_exact(WIDTH).enumerate() {
        let target = if row[7].is_empty() {
            "address"
        } else if row[8].is_empty() {
            "expired selection"
        } else {
            &row[7]
        };
        controls.push(button(
            200 + i as u32,
            &format!("Remove {:.48} / {:.48} ({target})", row[0], row[3]),
        ));
    }
    if !message.is_empty() {
        controls.push(Control::Status(message));
        controls.push(button(99, "Back to form"));
    }
    // Keep the destination editable and preserve field IDs and saved drafts.
    if controls.len() <= 62 {
        let destination = match (f[0].as_str(), f[2].as_str()) {
            ("home", "feed") => "Your personal feed",
            ("home", _) => "Your home publication",
            ("", _) => "Enter home or a publication address",
            _ => "Publication at the address above",
        };
        controls.insert(1, Control::Label(destination.into()));
        controls.insert(
            2,
            Control::Label("If published, everyone can read it.".into()),
        );
    }
    Ok(Frame {
        messages: Vec::new(),
        bindings: Vec::new(),
        state: saved,
        controls,
        proposal,
    })
}
