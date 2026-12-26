//! Navigation for the built-in Permissions app. Only actions take focus.
//! Keep the host settings menu available even without a running Home.
use super::{Desktop, observe::View};
use crate::desktop::PageKind;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    Home,
    Applications,
    Services,
}

#[derive(Clone, Copy)]
pub(super) enum Action {
    Rules,
    Trust,
    Inspect,
    LastRequest,
    Browse(Section),
    Activity(View),
}

use Action::*;

impl Section {
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Home => "Permissions",
            Self::Applications => "Permissions / By application",
            Self::Services => "Permissions / By service",
        }
    }

    pub(super) fn actions(self, desk: &Desktop) -> &'static [Action] {
        const HOME: &[Action] = &[
            Rules,
            Activity(View::Sessions),
            Browse(Section::Applications),
            Browse(Section::Services),
            Activity(View::Items),
            Trust,
            Inspect,
            LastRequest,
        ];
        match self {
            Self::Home if desk.last_permission.is_none() => &HOME[..HOME.len() - 1],
            Self::Home => HOME,
            Self::Applications => &[
                Activity(View::Files),
                Activity(View::Notes),
                Activity(View::Panels),
                Activity(View::Publisher),
                Activity(View::Readers),
                Activity(View::Resources),
            ],
            Self::Services => &[
                Activity(View::Archive),
                Activity(View::Directory),
                Activity(View::Ids),
                Activity(View::Irs),
                Activity(View::Agent),
            ],
        }
    }
}

impl Action {
    pub(super) fn label(self) -> &'static str {
        match self {
            Rules => "Manage local rules",
            Trust => "Inspect Trust",
            Inspect => "Inspect permissions",
            LastRequest => "Last text request",
            Browse(Section::Applications) => "By application",
            Browse(Section::Services) => "By service",
            Browse(Section::Home) => "Permissions",
            Activity(View::Items) => "By item",
            Activity(view) => view.title(),
        }
    }

    pub(super) fn hint(self, desk: &Desktop) -> String {
        match self {
            Rules => "Review or remove rules",
            Activity(View::Sessions) => "Playback and jobs",
            Browse(Section::Applications) => "Publisher, Reader, ...",
            Browse(Section::Services) => "Directory, Archive, ...",
            Activity(View::Items) => "One item across apps",
            Trust => "Evidence and examples",
            LastRequest => {
                return desk
                    .last_permission
                    .as_ref()
                    .map(|r| r.label())
                    .unwrap_or_default();
            }
            _ => "",
        }
        .into()
    }
}

impl Desktop {
    pub(super) fn open_permissions(&mut self, section: Section) {
        self.open(PageKind::Permissions, &[]);
        self.page.permissions = Some(section);
        self.refresh_review();
    }

    pub(super) fn settings_actions(&self) -> Vec<Action> {
        let mut actions: Vec<_> = View::MENU.into_iter().map(Activity).collect();
        actions.extend([Rules, Trust]);
        if self.last_permission.is_some() {
            actions.push(LastRequest);
        }
        actions.push(Inspect);
        actions
    }
}
