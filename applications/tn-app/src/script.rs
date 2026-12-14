//! Private, synchronous fixture model. The selected row in the view is all the
//! script needs to remember. Only the host can resolve an item or run a clock.
use crate::host::Item;

#[cfg_attr(
    feature = "component",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: u8,
    pub label: String,
    pub item: Item,
    pub seconds: u32,
}

#[cfg_attr(
    feature = "component",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub heading: String,
    pub rows: Vec<Row>,
    pub selected: u8,
    pub button: (u8, String),
}

impl View {
    pub fn index(&self) -> usize {
        self.rows
            .iter()
            .position(|r| r.id == self.selected)
            .unwrap()
    }

    pub fn current(&self) -> &Row {
        &self.rows[self.index()]
    }
}

#[cfg_attr(feature = "component", derive(serde::Serialize))]
#[derive(Clone, Copy)]
pub enum Event<'a> {
    Open(&'a [Row], &'static str),
    Select(u8),
    Activate(u8),
    Playback(u64, Playback),
}

#[cfg_attr(feature = "component", derive(serde::Serialize))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Playback {
    Playing,
    Paused,
    Stopped,
    Ended,
}

#[cfg_attr(
    feature = "component",
    derive(serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct Reply {
    pub view: View,
    pub present: Option<Item>,
}

pub fn step(previous: Option<&View>, event: Event<'_>) -> Option<Reply> {
    let mut present = None;
    let view = match event {
        Event::Open(rows, heading) => View {
            heading: heading.into(),
            selected: rows.first()?.id,
            rows: rows.to_vec(),
            button: (10, "Play selected".into()),
        },
        Event::Select(id) => {
            let mut next = previous?.clone();
            next.selected = next.rows.iter().find(|r| r.id == id)?.id;
            next
        }
        Event::Activate(id) => {
            let current = previous?;
            if id != current.button.0 {
                return None;
            }
            present = Some(current.current().item);
            current.clone()
        }
        // The list stays put while the host reports playback in its own strip.
        Event::Playback(_, _) => previous?.clone(),
    };
    Some(Reply { view, present })
}

pub enum Model {
    Native,
    #[cfg(feature = "component")]
    Component(crate::worker::Worker),
}

impl Model {
    pub fn step(&mut self, view: Option<&View>, event: Event<'_>) -> Option<Reply> {
        match self {
            Self::Native => step(view, event),
            #[cfg(feature = "component")]
            Self::Component(worker) => worker.step(view, event).ok().flatten(),
        }
    }

    pub fn restart(&self) -> Option<Self> {
        match self {
            Self::Native => Some(Self::Native),
            #[cfg(feature = "component")]
            Self::Component(worker) => crate::worker::Worker::spawn(worker.release.clone())
                .ok()
                .map(Self::Component),
        }
    }
}

pub struct Fixture {
    pub heading: &'static str,
    pub items: &'static [(&'static str, u32)],
}

pub const FIXTURES: &[Fixture] = &[
    Fixture {
        heading: "Library",
        items: &[("Night screening", 40), ("The ferry", 240)],
    },
    Fixture {
        heading: "Bird calls",
        items: &[
            ("Song sparrow", 8),
            ("Mourning dove", 12),
            ("Wood thrush", 15),
        ],
    },
];
