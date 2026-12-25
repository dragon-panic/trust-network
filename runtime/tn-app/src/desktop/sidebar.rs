//! Home receives only the visible shortcut names and transient IDs. The
//! host resolves each selection, including the two local review tools.
use super::{Desktop, Kind, Pin, observe::View};
use crate::desktop::PageKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum App {
    Installed(Pin),
    Applications,
    Resources,
    Permissions,
    Observer,
}

impl Pin {
    pub(super) fn display_name(&self) -> &str {
        match self.app.as_str() {
            "Applications" => "Application Manager",
            "NetworkManager" => "Network Manager",
            name => name,
        }
    }
}

impl App {
    pub(super) fn name(&self) -> &str {
        match self {
            Self::Installed(pin) => pin.display_name(),
            Self::Applications => "Applications",
            Self::Resources => "Resources",
            Self::Permissions => "Permissions",
            Self::Observer => "Observer",
        }
    }

    pub(super) fn caption(&self) -> String {
        match self {
            Self::Installed(pin) if pin.lineage.is_some() => pin.label(),
            _ => self.name().into(),
        }
    }

    pub(super) fn review(name: &str) -> Option<Self> {
        match name {
            "Permissions" => Some(Self::Permissions),
            "Observer" => Some(Self::Observer),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Edit {
    Up,
    Down,
    Remove,
    Add,
    Reset,
}

impl Edit {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Up => "Move up",
            Self::Down => "Move down",
            Self::Remove => "Remove from sidebar",
            Self::Add => "Add to sidebar",
            Self::Reset => "Restore default sidebar",
        }
    }
}

impl Desktop {
    fn default_sidebar(&self) -> Vec<App> {
        let mut apps = self.networks.shortcuts(&self.features());
        if self.playground {
            apps.insert(0, App::Applications);
            if self.text {
                apps.insert(1, App::Resources);
            }
            apps.push(App::Observer);
            return apps;
        }
        apps.push(App::Applications);
        if self.text && !apps.contains(&App::Resources) {
            apps.push(App::Resources);
        }
        for review in [App::Permissions, App::Observer] {
            if !apps.contains(&review) {
                apps.push(review);
            }
        }
        apps
    }

    pub(super) fn load_sidebar(&self) -> Vec<App> {
        if self.playground {
            return self.default_sidebar();
        }
        let Some(work) = &self.library.work else {
            return vec![];
        };
        let Ok(Some(mut apps)) = work
            .sidebar()
            .and_then(|space| space.load::<Vec<App>>("order"))
        else {
            return self.default_sidebar();
        };
        // Never substitute a same-name package for an approved release.
        let available = self.available_apps();
        apps.retain(|app| match app {
            App::Installed(_) => available.contains(app),
            App::Resources => self.text,
            _ => true,
        });
        apps
    }

    pub(super) fn available_apps(&self) -> Vec<App> {
        let features = self.features();
        let mut apps = self
            .packages
            .as_deref()
            .map(|dir| self.discover(dir))
            .unwrap_or_default()
            .into_iter()
            .filter(|app| {
                matches!(app.kind, Kind::Application | Kind::Publications)
                    && App::review(&app.pin.app).is_none()
                    && if self.library.work.is_some() {
                        app.declaration
                            .features
                            .iter()
                            .all(|f| features.contains(&f.as_str()))
                    } else {
                        !app.declaration
                            .features
                            .iter()
                            .any(|f| matches!(f.as_str(), "files" | "recordings" | "reading"))
                    }
            })
            .map(|app| App::Installed(app.pin))
            .collect::<Vec<_>>();
        if self.library.work.is_some() {
            apps.extend([App::Permissions, App::Observer]);
        }
        apps
    }

    pub(super) fn open_app(&mut self, app: App) {
        // Browsing Applications can lead to a review. Cancel the handler
        // only when the participant actually chooses another guest.
        if matches!(app, App::Installed(_) | App::Resources) {
            self.leave_review();
            if self.page.invocation.is_some() {
                self.resume(Err("Cancelled"));
            }
        }
        match app {
            App::Installed(pin) => self.launch(pin, PageKind::Installed),
            App::Applications => self.section(PageKind::Applications),
            App::Resources => self.section(PageKind::Resources),
            App::Permissions => self.open_permissions(super::review::Section::Home),
            App::Observer => {
                self.open(PageKind::Observer, &[]);
                self.refresh_review();
            }
        }
    }

    pub(super) fn refresh_review(&mut self) {
        if self.page.guest.is_some() {
            return;
        }
        match self.page.kind {
            PageKind::Permissions => {
                let Some(section) = self.page.permissions else {
                    return;
                };
                self.page.rows = section
                    .actions(self)
                    .iter()
                    .map(|a| a.label().into())
                    .collect();
            }
            PageKind::Observer => {
                self.page.rows = vec!["All observed work".into()];
                self.page.rows.extend(self.permission_log.iter().cloned());
                self.page.rows.extend(self.library.review(View::All));
            }
            _ => return,
        }
        self.page.focus = self.page.focus.min(self.page.rows.len() - 1);
    }

    pub(super) fn organize(&mut self) {
        if !self.can_organize()
            || self.page.invocation.is_some()
            || self.history.iter().any(|p| p.invocation.is_some())
        {
            self.notice = "Finish the current task before organizing";
            return;
        }
        if self.page.kind != PageKind::Organize || self.page.guest.is_some() {
            self.open(PageKind::Organize, &[]);
        }
        self.navigating = false;
        self.organizer_rows(None);
    }

    pub(super) fn can_organize(&self) -> bool {
        !self.playground
            && self
                .library
                .work
                .as_ref()
                .is_some_and(|work| work.files.as_ref().is_none_or(|f| f.signer.is_some()))
    }

    fn organizer_rows(&mut self, selected: Option<&App>) {
        let mut apps = self.shortcuts.clone();
        let mut available = self.available_apps();
        if self.text {
            available.push(App::Resources);
        }
        for app in available {
            if !apps.contains(&app) {
                apps.push(app);
            }
        }
        let mut rows: Vec<_> = apps
            .iter()
            .enumerate()
            .map(|(i, a)| {
                if i < self.shortcuts.len() {
                    format!("{}. {}", i + 1, a.caption())
                } else {
                    format!("+ {}", a.caption())
                }
            })
            .collect();
        rows.push(Edit::Reset.label().into());
        self.page.focus = selected
            .and_then(|s| apps.iter().position(|a| a == s))
            .unwrap_or(0);
        self.page.rows = rows;
        self.page.launches = apps;
    }

    pub(super) fn sidebar_options(&mut self) {
        let i = self.page.focus;
        let Some(app) = self.page.launches.get(i) else {
            return self.arrange_dialog("Use the original shortcuts?", vec![Edit::Reset]);
        };
        let mut edits = vec![];
        if i < self.shortcuts.len() {
            edits.extend([Edit::Up, Edit::Down]);
            if app != &App::Applications {
                edits.push(Edit::Remove);
            }
        } else {
            edits.push(Edit::Add);
        }
        self.arrange_dialog(&format!("Sidebar - {}", app.caption()), edits);
    }

    pub(super) fn edit_sidebar(&mut self, edit: Edit) {
        let i = self.page.focus;
        let selected = self.page.launches.get(i).cloned();
        let mut apps = self.shortcuts.clone();
        match edit {
            Edit::Up if i > 0 => apps.swap(i, i - 1),
            Edit::Down if i + 1 < apps.len() => apps.swap(i, i + 1),
            Edit::Up | Edit::Down => {
                self.notice = "Already at the edge of the sidebar";
                return;
            }
            Edit::Remove => {
                apps.remove(i);
            }
            // Leave one of the 64 guest controls available for Home.
            Edit::Add if apps.len() >= 63 => {
                self.notice = "Remove a shortcut before adding another";
                return;
            }
            Edit::Add => apps.push(selected.clone().expect("available application")),
            Edit::Reset => apps = self.default_sidebar(),
        }
        let save = || -> anyhow::Result<()> {
            let space = self
                .library
                .work
                .as_ref()
                .expect("installed desktop")
                .sidebar()?;
            if matches!(edit, Edit::Reset) {
                space.remove("order")
            } else {
                space.save("order", &apps)
            }
        };
        if save().is_err() {
            self.notice = "Could not save sidebar. Kept the previous order.";
            return;
        }
        self.shortcuts = apps;
        // Start a fresh navigation instance. Numbers from an older frame
        // must never open a different application after a move.
        self.start_home(self.home.clone());
        self.navigating = false;
        self.organizer_rows(selected.as_ref());
    }
}
