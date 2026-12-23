//! Local choices and drafts only. The host verifies the feed, audience and
//! proposal even when the composer was reopened from its last saved state.
use super::*;

const HOME: &str = "Personal feed";
const MAX_FEEDS: usize = 8;

#[derive(Default)]
struct Feed {
    name: String,
    post: Vec<u8>,
}

impl Feed {
    fn text(&self) -> Result<String, String> {
        String::from_utf8(self.post.clone()).map_err(|_| "invalid post".into())
    }

    fn destination(&self, slot: usize) -> String {
        if slot == 0 {
            "home".into()
        } else {
            format!("feed:{}", self.name)
        }
    }
}

fn valid(name: &str) -> bool {
    name.len() <= 40
        && name.trim() == name
        && !name.eq_ignore_ascii_case(HOME)
        && name
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphanumeric)
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" .-_".contains(&b))
}

#[derive(Default, Clone, Copy, PartialEq)]
pub(super) enum Page {
    #[default]
    Choose,
    SetupHome,
    SetupNamed,
    Compose,
    Posting,
    Advanced,
}

#[derive(Default)]
pub(super) struct Feeds {
    pub page: Page,
    selected: usize,
    name: String,
    // Slot zero is reserved for the existing home address.
    slots: [Feed; MAX_FEEDS],
}

impl Feeds {
    // Keep a fixed header before the variable-length Advanced references.
    pub fn load(state: &[u8]) -> Result<(Self, Vec<String>), String> {
        if state.is_empty() {
            return Ok((Self::default(), super::blank()));
        }
        // Revalidating every saved post as UTF-8 on each keypress can
        // exhaust a turn’s instruction budget. Decode only the visible post.
        let (header, mut rest) = state.split_at_checked(3).ok_or("short header")?;
        let mut feeds = Self {
            page: match header[0] {
                b'C' => Page::Choose,
                b'H' => Page::SetupHome,
                b'N' => Page::SetupNamed,
                b'F' => Page::Compose,
                b'P' => Page::Posting,
                b'A' => Page::Advanced,
                _ => return Err("bad page".into()),
            },
            selected: header[1] as usize,
            name: String::from_utf8(take(&mut rest)?.to_owned()).map_err(|_| "bad name")?,
            ..Self::default()
        };
        feeds.slots[0].name = match header[2] {
            0 => String::new(),
            1 => HOME.into(),
            _ => return Err("bad home".into()),
        };
        for slot in &mut feeds.slots[1..] {
            slot.name = String::from_utf8(take(&mut rest)?.to_owned()).map_err(|_| "bad feed")?;
            if !slot.name.is_empty() && !valid(&slot.name) {
                return Err("bad feed name".into());
            }
        }
        for slot in &mut feeds.slots {
            slot.post = take(&mut rest)?.to_owned();
        }
        if feeds
            .slots
            .iter()
            .any(|slot| slot.name.is_empty() && !slot.post.is_empty())
        {
            return Err("unassigned post".into());
        }
        let active = feeds.slots.get(feeds.selected).ok_or("bad feed")?;
        if matches!(feeds.page, Page::Compose | Page::Posting) && active.name.is_empty() {
            return Err("missing feed".into());
        }
        let form = load(rest)?;
        let extra = form.len().checked_sub(LABELS.len()).ok_or("bad draft")?;
        if extra % WIDTH != 0 || extra > 9 * WIDTH {
            return Err("bad draft".into());
        }
        Ok((feeds, form))
    }

    pub fn save(&self, form: &[String]) -> Result<Vec<u8>, String> {
        let marker = match self.page {
            Page::Choose => b'C',
            Page::SetupHome => b'H',
            Page::SetupNamed => b'N',
            Page::Compose => b'F',
            Page::Posting => b'P',
            Page::Advanced => b'A',
        };
        // Switching pages cannot grow a full draft past its state budget.
        let home = u8::from(!self.slots[0].name.is_empty());
        let mut state = vec![marker, self.selected as u8, home];
        put(&mut state, self.name.as_bytes())?;
        for feed in &self.slots[1..] {
            put(&mut state, feed.name.as_bytes())?;
        }
        for feed in &self.slots {
            put(&mut state, &feed.post)?;
        }
        state.extend_from_slice(&save(form)?);
        if state.len() > 16383 {
            return Err("draft too long".into());
        }
        Ok(state)
    }

    pub fn resume(&mut self) {
        self.page = if self.slots[self.selected].name.is_empty() {
            Page::Choose
        } else {
            Page::Compose
        };
    }

    fn new_slot(&self) -> Result<usize, String> {
        if self.name.eq_ignore_ascii_case(HOME) {
            return Err("Choose Personal feed above or use another name.".into());
        }
        if !valid(&self.name) {
            return Err("Start with a letter or number. Use up to 40 English letters, digits, spaces, dots, hyphens or underscores.".into());
        }
        if self.slots.iter().any(|f| f.name == self.name) {
            return Err("That feed is already here. Choose its name above.".into());
        }
        (1..MAX_FEEDS)
            .find(|&i| self.slots[i].name.is_empty())
            .ok_or_else(|| "This profile already has seven named feeds.".into())
    }

    pub fn event(
        &mut self,
        input: Event,
        message: &mut String,
        address: &mut Option<String>,
    ) -> Result<Option<Effect>, String> {
        let prior = self.page;
        // A restart never resubmits a setup or a post. Only the matching
        // live reply can create a local choice or clear the current draft.
        self.page = match prior {
            Page::Posting => Page::Compose,
            Page::SetupHome | Page::SetupNamed => Page::Choose,
            page => page,
        };
        let needs_home = self.slots[0].name.is_empty();
        let feed = &mut self.slots[self.selected];
        let request = match input {
            Event::Open(_) => return Ok(None),
            Event::Activate(27) => {
                self.page = Page::Choose;
                return Ok(None);
            }
            Event::Change((118, value)) if self.page == Page::Choose => {
                if value.len() > 80 {
                    self.name.clear();
                    *message = "Use up to 40 characters for the feed name.".into();
                } else {
                    self.name = value;
                }
                return Ok(None);
            }
            Event::Activate(25) if needs_home => {
                self.page = Page::SetupHome;
                EditionRequest::SetupFeed("home".into())
            }
            Event::Activate(26) => {
                self.name = self.name.trim().to_owned();
                if let Err(error) = self.new_slot() {
                    *message = error;
                    return Ok(None);
                }
                self.page = Page::SetupNamed;
                EditionRequest::SetupFeed(format!("feed:{}", self.name))
            }
            Event::Activate(id @ (25 | 30..=36)) => {
                self.selected = if id == 25 { 0 } else { id as usize - 29 };
                self.resume();
                return Ok(None);
            }
            Event::Reply(Outcome::Completed(None)) if prior == Page::SetupHome => {
                self.slots[0].name = HOME.into();
                self.selected = 0;
                self.resume();
                return Ok(None);
            }
            Event::Reply(Outcome::Completed(None)) if prior == Page::SetupNamed => {
                self.selected = self.new_slot()?;
                self.slots[self.selected].name = std::mem::take(&mut self.name);
                self.resume();
                return Ok(None);
            }
            Event::Change((116, value)) if self.page == Page::Compose => {
                feed.post = value.into_bytes();
                return Ok(None);
            }
            Event::Activate(20) if self.page == Page::Compose => {
                let post = feed.text()?;
                if post.trim_ascii().is_empty() {
                    *message = "Write a post first.".into();
                    return Ok(None);
                }
                self.page = Page::Posting;
                EditionRequest::Work(WriteWork {
                    destination: feed.destination(self.selected),
                    entry_id: String::new(),
                    name: "post".into(),
                    expected: 0,
                    source: WorkSource::Text(post),
                    publish: Some(0),
                })
            }
            Event::Activate(21) if self.page == Page::Compose => {
                EditionRequest::Disclose(if self.selected == 0 {
                    "home-link".into()
                } else {
                    format!("feed-link:{}", feed.name)
                })
            }
            Event::Activate(7) => EditionRequest::Reconcile,
            Event::Reply(Outcome::Work(saved)) => {
                if prior == Page::Posting {
                    feed.post.clear();
                }
                *message = saved.status;
                return Ok(None);
            }
            Event::Reply(Outcome::Address(value)) if self.page == Page::Compose => {
                *address = Some(value);
                return Ok(None);
            }
            Event::Reply(Outcome::Content(text)) => {
                *message = text;
                return Ok(None);
            }
            Event::Reply(Outcome::Refused(reason)) => {
                *message = match reason {
                    Refusal::Cancelled | Refusal::Denied if self.page == Page::Choose => {
                        "Cancelled. Choose a feed when you’re ready."
                    }
                    Refusal::Cancelled | Refusal::Denied => "Cancelled. Your draft is still here.",
                    Refusal::Indeterminate => {
                        "No reply. Check last submission before trying again."
                    }
                    Refusal::Conflict => "Your feed changed. Check last submission.",
                    _ => "Could not complete that action. Your drafts are still here.",
                }
                .into();
                return Ok(None);
            }
            _ => return Err("invalid feed event".into()),
        };
        Ok(Some(Effect::Editions(request)))
    }

    pub fn bindings(&self) -> Vec<Binding> {
        if self.page == Page::Compose {
            vec![Binding::PublicPost(PublicPost {
                action: 20,
                draft: 116,
                destination: self.slots[self.selected].destination(self.selected),
            })]
        } else {
            vec![]
        }
    }

    pub fn controls(
        &self,
        message: String,
        address: Option<String>,
        messages: &mut Vec<Message>,
    ) -> Result<Vec<Control>, String> {
        let mut controls = Vec::new();
        let mut label = |controls: &mut Vec<Control>, key: &str, control: Control| {
            messages.push(Message {
                index: controls.len() as u32,
                key: key.into(),
                arguments: Vec::new(),
            });
            controls.push(control);
        };
        if self.page == Page::Choose {
            label(
                &mut controls,
                "feed.choose",
                Control::Heading("Choose a public feed".into()),
            );
            label(&mut controls, "feed.home", button(25, HOME));
            for (i, feed) in self.slots[1..].iter().enumerate() {
                if !feed.name.is_empty() {
                    controls.push(button(30 + i as u32, &feed.name));
                }
            }
            if self.slots[MAX_FEEDS - 1].name.is_empty() {
                label(
                    &mut controls,
                    "feed.name",
                    Control::TextField(Field {
                        id: 118,
                        label: "New feed name".into(),
                        value: self.name.clone(),
                    }),
                );
                label(
                    &mut controls,
                    "feed.create",
                    button(26, "Create public feed"),
                );
            }
        } else {
            let feed = &self.slots[self.selected];
            controls.extend([
                Control::Group(Group {
                    label: feed.name.clone(),
                    kind: GroupKind::PublicFeed,
                    count: 3,
                }),
                Control::Label("Anyone can read and keep these posts.".into()),
                Control::Multiline(Field {
                    id: 116,
                    label: "Post".into(),
                    value: feed.text()?,
                }),
                button(20, &format!("Post publicly to {}", feed.name)),
            ]);
            label(&mut controls, "feed.show", button(21, "Show my feed link"));
        }
        if let Some(value) = address {
            label(
                &mut controls,
                "feed.address",
                Control::Address(Field {
                    id: 24,
                    label: "Feed link".into(),
                    value,
                }),
            );
        }
        if !message.is_empty() {
            controls.push(Control::Status(message));
        }
        if self.page == Page::Compose {
            label(&mut controls, "feed.switch", button(27, "Switch feed"));
        }
        label(
            &mut controls,
            "feed.check",
            button(7, "Check last submission"),
        );
        label(
            &mut controls,
            "feed.advanced",
            button(22, "Advanced publishing"),
        );
        Ok(controls)
    }
}
