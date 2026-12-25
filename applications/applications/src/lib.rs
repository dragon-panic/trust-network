include!("../../../guest-kit/bindings.rs");
sandbox!(App, "../../guest-kit/wit-host");

#[path = "../../shared/desktop.rs"]
mod desktop;

struct App;

const VIEWS: [(&str, ApplicationView); 4] = [
    ("Installed", ApplicationView::Installed),
    ("Updates", ApplicationView::Updates),
    ("Permissions", ApplicationView::Permissions),
    ("Storage", ApplicationView::Storage),
];
const LINK: u32 = 5;
const OPEN: u32 = 6;
const PANELS: &[desktop::Panel] = &[
    (7, "Running apps", "tn/desktop/running/1"),
    (8, "App limits", "tn/desktop/limits/1"),
    (9, "Service usage", "tn/desktop/usage/1"),
];
const FIRST_ROW: u32 = 100;
// A fully qualified IDS revision fits in 512 ASCII bytes. Bound repeated
// edits with a page of inventory visible under the ordinary worker fuel.
const MAX_LINK: usize = 2000;

fn fits(entries: &[Entry]) -> bool {
    // Leave room for a full link on a later edit. Each row carries a token
    // and two length-prefixed strings in the 16 KiB turn state.
    entries.len() <= 48
        && entries.iter().all(|e| e.label.len() <= 4096)
        && entries
            .iter()
            .map(|e| 12 + e.target.schema.len() + e.label.len())
            .sum::<usize>()
            <= 12 * 1024
}

fn put(state: &mut Vec<u8>, text: &str) -> Result<(), String> {
    let len = u16::try_from(text.len()).map_err(|_| "long text")?;
    state.extend(len.to_le_bytes());
    state.extend(text.bytes());
    Ok(())
}

fn take(state: &mut &[u8]) -> Result<String, String> {
    let (len, rest) = state.split_first_chunk().ok_or("short header")?;
    let (value, rest) = rest
        .split_at_checked(u16::from_le_bytes(*len) as usize)
        .ok_or("short text")?;
    *state = rest;
    String::from_utf8(value.to_vec()).map_err(|_| "invalid text".into())
}

impl Guest for App {
    fn step(state: Vec<u8>, input: Event) -> Result<Frame, String> {
        // Link and inventory are temporary. Never revive a previous session's tokens.
        let mut link = String::new();
        let mut rows = Vec::new();
        let mut panel_pending = false;
        if !matches!(input, Event::Open(_)) {
            let (&pending, mut bytes) = state.split_first().ok_or("missing state")?;
            panel_pending = pending == 1;
            link = take(&mut bytes)?;
            while !bytes.is_empty() {
                let (token, rest) = bytes.split_first_chunk().ok_or("short token")?;
                bytes = rest;
                rows.push(Entry {
                    target: Item {
                        token: u64::from_le_bytes(*token),
                        schema: take(&mut bytes)?,
                    },
                    label: take(&mut bytes)?,
                });
            }
        }
        let mut status = String::new();
        let mut proposal = None;
        match input {
            Event::Open(_) => (),
            Event::Change((LINK, text)) => {
                // Never leave an earlier link available to Open after a failed paste.
                link.clear();
                if text.len() > MAX_LINK {
                    status = "Link cleared. Use at most 2,000 characters.".into();
                } else if !text.bytes().all(|b| b.is_ascii_graphic()) {
                    status = "Link cleared. Use an ASCII release link without spaces.".into();
                } else {
                    link = text;
                }
            }
            Event::Activate(id @ 1..=4) => {
                proposal = Some(Effect::Manage(ApplicationRequest::Show(
                    VIEWS[id as usize - 1].1,
                )))
            }
            Event::Activate(OPEN) => {
                if link.is_empty()
                    || link.len() > MAX_LINK
                    || !link.bytes().all(|b| b.is_ascii_graphic())
                {
                    status = "Enter a release link without spaces.".into();
                } else {
                    proposal = Some(Effect::Manage(ApplicationRequest::OpenLink(link.clone())));
                }
            }
            Event::Activate(id @ 7..=9) => proposal = Some(desktop::open(PANELS, id)?),
            Event::Activate(id) if id >= FIRST_ROW => {
                let row = rows.get((id - FIRST_ROW) as usize).ok_or("unknown row")?;
                proposal = Some(Effect::Manage(ApplicationRequest::Inspect(
                    row.target.clone(),
                )));
            }
            Event::Reply(result) if panel_pending => status = desktop::reply(result)?,
            Event::Reply(Outcome::Entries(entries)) => {
                if entries.is_empty() {
                    status = "No applications in this view.".into();
                } else if fits(&entries) {
                    rows = entries;
                } else {
                    status = "This list is too large. Use the host chooser.".into();
                }
            }
            Event::Reply(Outcome::Content(text)) => status = text,
            Event::Reply(Outcome::Completed(None)) => status = "Review closed.".into(),
            Event::Reply(Outcome::Refused(Refusal::Denied)) => status = "Access denied.".into(),
            Event::Reply(Outcome::Refused(Refusal::Cancelled)) => status = "Cancelled.".into(),
            Event::Reply(Outcome::Refused(Refusal::Conflict)) => {
                status = "Selection changed. Open the view again.".into()
            }
            Event::Reply(Outcome::Refused(_)) => status = "Request unavailable.".into(),
            _ => return Err("unexpected event".into()),
        }
        // Review can change the installation. Require fresh rows after any request.
        if proposal.is_some() {
            rows.clear();
        }
        let mut state = vec![u8::from(matches!(proposal, Some(Effect::Invoke(_))))];
        put(&mut state, &link)?;
        let mut controls = vec![Control::Heading("Application Manager".into())];
        for (i, (title, _)) in VIEWS.iter().enumerate() {
            controls.push(Control::Button((1 + i as u32, (*title).into())));
        }
        controls.push(Control::TextField(Field {
            id: LINK,
            label: "Release link".into(),
            value: link,
        }));
        controls.push(Control::Button((OPEN, "Open link".into())));
        controls.extend(desktop::buttons(PANELS));
        if !status.is_empty() {
            controls.push(Control::Status(status));
        }
        for (i, row) in rows.into_iter().enumerate() {
            state.extend(row.target.token.to_le_bytes());
            put(&mut state, &row.target.schema)?;
            put(&mut state, &row.label)?;
            controls.push(Control::Button((FIRST_ROW + i as u32, row.label)));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn open(state: Vec<u8>) -> Frame {
        App::step(
            state,
            Event::Open(Start {
                available: vec![Feature::Applications],
                request: None,
                shortcuts: vec![],
            }),
        )
        .unwrap()
    }

    #[test]
    fn service_usage_opens_the_desktop_view_without_an_item() {
        let frame = open(vec![]);
        assert!(frame.controls.iter().any(
            |control| matches!(control, Control::Button((9, label)) if label == "Service usage")
        ));
        let request = App::step(frame.state, Event::Activate(9)).unwrap();
        assert!(matches!(request.proposal, Some(Effect::Invoke(Intent {
            action: Verb::View, scope: Access::Reference, input: None, schema,
        })) if schema == "tn/desktop/usage/1"));
    }

    #[test]
    fn only_explicit_activation_can_request_a_lookup() {
        let frame = open(vec![]);
        assert!(frame.proposal.is_none());
        for text in ["", "two links", "bad\nlink"] {
            let edited =
                App::step(frame.state.clone(), Event::Change((LINK, text.into()))).unwrap();
            assert!(edited.proposal.is_none());
            assert!(
                App::step(edited.state, Event::Activate(OPEN))
                    .unwrap()
                    .proposal
                    .is_none()
            );
        }
        let text = "x".repeat(MAX_LINK);
        let edited = App::step(frame.state, Event::Change((LINK, text.clone()))).unwrap();
        assert!(edited.proposal.is_none());
        let request = App::step(edited.state, Event::Activate(OPEN)).unwrap();
        assert!(
            matches!(request.proposal, Some(Effect::Manage(ApplicationRequest::OpenLink(value))) if value == text)
        );
    }

    #[test]
    fn a_bad_paste_cannot_reopen_an_earlier_link() {
        let good = App::step(
            open(vec![]).state,
            Event::Change((LINK, "ids://old".into())),
        )
        .unwrap();
        for text in [
            "é".repeat(MAX_LINK / 2),
            "x".repeat(MAX_LINK + 1),
            "two links".into(),
        ] {
            let edited = App::step(good.state.clone(), Event::Change((LINK, text))).unwrap();
            assert!(edited.proposal.is_none());
            assert!(
                edited.controls.iter().any(
                    |c| matches!(c, Control::TextField(f) if f.id == LINK && f.value.is_empty())
                )
            );
            assert!(
                edited
                    .controls
                    .iter()
                    .any(|c| matches!(c, Control::Status(s) if s.starts_with("Link cleared.")))
            );
            assert!(
                App::step(edited.state, Event::Activate(OPEN))
                    .unwrap()
                    .proposal
                    .is_none()
            );
        }
    }

    #[test]
    fn more_replaces_the_inventory_and_retains_a_full_link() {
        let row = |token, label| Entry {
            target: Item {
                token,
                schema: "tn/application-release/1".into(),
            },
            label,
        };
        let page = |first| {
            (first..first + 10)
                .map(|token| row(token, "x".repeat(160)))
                .collect::<Vec<_>>()
        };
        let list = App::step(open(vec![]).state, Event::Activate(1)).unwrap();
        let mut initial = page(1);
        initial.push(row(11, "More".into()));
        let shown = App::step(list.state, Event::Reply(Outcome::Entries(initial))).unwrap();
        let link = "x".repeat(MAX_LINK);
        let edit = App::step(shown.state, Event::Change((LINK, link.clone()))).unwrap();
        let more = App::step(edit.state, Event::Activate(FIRST_ROW + 10)).unwrap();
        assert!(
            matches!(more.proposal, Some(Effect::Manage(ApplicationRequest::Inspect(item))) if item.token == 11)
        );
        let next = App::step(more.state, Event::Reply(Outcome::Entries(page(12)))).unwrap();
        assert!(
            next.controls
                .iter()
                .any(|c| matches!(c, Control::TextField(f) if f.value == link))
        );
        assert!(App::step(next.state.clone(), Event::Activate(FIRST_ROW + 10)).is_err());
        let picked = App::step(next.state, Event::Activate(FIRST_ROW)).unwrap();
        assert!(
            matches!(picked.proposal, Some(Effect::Manage(ApplicationRequest::Inspect(item))) if item.token == 12)
        );
    }

    #[test]
    fn rows_are_selected_by_token_and_expire_after_review_or_restart() {
        let list = App::step(open(vec![]).state, Event::Activate(1)).unwrap();
        assert!(matches!(
            list.proposal,
            Some(Effect::Manage(ApplicationRequest::Show(
                ApplicationView::Installed
            )))
        ));
        let row = |token| Entry {
            target: Item {
                token,
                schema: "tn/application".into(),
            },
            label: "Notes".into(),
        };
        let shown = App::step(
            list.state,
            Event::Reply(Outcome::Entries(vec![row(1), row(2)])),
        )
        .unwrap();
        let select = || Event::Activate(FIRST_ROW + 1);
        assert!(App::step(open(shown.state.clone()).state, select()).is_err());
        for &(id, _, expected) in PANELS {
            let panel = App::step(shown.state.clone(), Event::Activate(id)).unwrap();
            assert!(matches!(panel.proposal, Some(Effect::Invoke(Intent {
                action: Verb::View, scope: Access::Reference, input: None, schema,
            })) if schema == expected));
            assert!(
                App::step(
                    panel.state.clone(),
                    Event::Reply(Outcome::Entries(vec![row(2)]))
                )
                .is_err()
            );
            let closed = App::step(panel.state, Event::Reply(Outcome::Completed(None))).unwrap();
            assert!(closed.proposal.is_none());
            assert!(App::step(closed.state, select()).is_err());
        }
        let review = App::step(shown.state, select()).unwrap();
        assert!(
            matches!(review.proposal, Some(Effect::Manage(ApplicationRequest::Inspect(item))) if item.token == 2 && item.schema == "tn/application")
        );
        let denied = App::step(
            review.state,
            Event::Reply(Outcome::Refused(Refusal::Denied)),
        )
        .unwrap();
        assert!(denied.proposal.is_none());
        assert!(App::step(denied.state, select()).is_err());
    }
}
