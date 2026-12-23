//! Network selection belongs to the host. Navigation guests receive shortcuts
//! only for the open installation and cannot propose switching to another one.
use super::{App, Desktop, Event, files, work::Work};
use crate::desktop::PageKind;
use std::{fs, path::PathBuf};

#[derive(Default)]
pub(super) struct Networks {
    home: PathBuf,
    shortcuts: Vec<(App, Vec<String>)>,
    offline: bool,
    quota: Option<u64>,
    names: Vec<String>,
    pub focus: Option<usize>,
}

pub(super) struct NetworkRow<'a> {
    pub label: &'a str,
    pub focused: bool,
    pub current: bool,
}

// The device has no attachment file. Spaces are invalid in network names.
pub(super) const LOCAL: &str = "This device";

pub(super) fn label(name: &str) -> &str {
    match name {
        LOCAL => "Personal",
        "home" => "Home",
        "Personal" => "Personal (network)",
        "Home" => "Home (network Home)",
        other => other,
    }
}

pub(super) fn valid_name(name: &str) -> bool {
    (1..=80).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

impl Networks {
    pub fn new(home: PathBuf, shortcuts: Vec<(App, Vec<String>)>) -> Self {
        Self {
            home,
            shortcuts,
            ..Self::default()
        }
    }

    pub fn shortcuts(&self, features: &[&str]) -> Vec<App> {
        self.shortcuts
            .iter()
            .filter(|(_, required)| required.iter().all(|f| features.contains(&f.as_str())))
            .map(|(pin, _)| pin.clone())
            .collect()
    }

    fn refresh(&mut self, work: &Work) {
        if let Some(settings) = &work.files {
            self.offline = settings.options.offline;
            self.quota = settings.options.quota;
        }
        let mut names = Vec::new();
        if work
            .files
            .as_ref()
            .is_none_or(|f| f.options.guest.is_none())
        {
            names.push(LOCAL.into());
            // Show local attachment names. Never dial a network while browsing.
            if let Ok(entries) = fs::read_dir(self.home.join("networks")) {
                for entry in entries.flatten() {
                    if let Ok(name) = entry.file_name().into_string()
                        && valid_name(&name)
                        && entry.file_type().is_ok_and(|kind| kind.is_file())
                    {
                        names.push(name);
                    }
                }
            }
        }
        names.push(work.place.clone());
        names.sort_by(|a, b| (a != LOCAL, a != "home", a).cmp(&(b != LOCAL, b != "home", b)));
        names.dedup();
        self.names = names;
        self.focus = None;
    }

    pub fn rows(&self, work: &Work, height: usize) -> impl Iterator<Item = NetworkRow<'_>> {
        let current = self
            .names
            .iter()
            .position(|n| n == &work.place)
            .unwrap_or(0);
        let focus = self.focus.unwrap_or(current);
        let start = (focus + 1).saturating_sub(height);
        self.names
            .iter()
            .enumerate()
            .skip(start)
            .take(height)
            .map(move |(i, name)| NetworkRow {
                label: label(name),
                focused: self.focus == Some(i),
                current: i == current,
            })
    }

    pub fn selection(&self) -> Option<&str> {
        self.names.get(self.focus?).map(|name| label(name))
    }
}

impl Desktop {
    pub(super) fn refresh_networks(&mut self) {
        if let Some(work) = &self.library.work {
            self.networks.refresh(work);
        }
    }

    pub(super) fn network_event(&mut self, event: &Event) -> bool {
        let Some(work) = &self.library.work else {
            return false;
        };
        if matches!(event, Event::Networks) {
            self.networks.refresh(work);
            self.networks.focus = self.networks.names.iter().position(|n| n == &work.place);
            self.collapsed = false;
            self.navigating = true;
            self.notice = "";
            return true;
        }
        if !self.navigating {
            return false;
        }
        let Some(i) = self.networks.focus else {
            if matches!(event, Event::Previous) && self.nav.as_ref().is_some_and(|n| n.focus == 0) {
                self.networks.focus = self.networks.names.len().checked_sub(1);
                return true;
            }
            return false;
        };
        match event {
            Event::Next | Event::Previous => {
                let next = if matches!(event, Event::Next) {
                    (i + 1 < self.networks.names.len()).then_some(i + 1)
                } else {
                    i.checked_sub(1)
                };
                self.networks.focus = next;
                if next.is_none()
                    && let Some(nav) = &mut self.nav
                {
                    nav.focus = 0;
                    if matches!(event, Event::Previous) {
                        nav.move_by(false);
                    }
                }
            }
            Event::Back | Event::Navigation => {
                self.networks.focus = None;
                self.navigating = self.page.kind == PageKind::Host;
                self.collapsed = false;
            }
            Event::Enter => {
                let name = self.networks.names[i].clone();
                self.networks.focus = None;
                if name == work.place {
                    if let Some(nav) = &mut self.nav {
                        nav.focus = 0;
                    }
                } else if self.open_network(&name).is_err() {
                    self.navigating = self.page.kind == PageKind::Host;
                    self.notice = "Could not open network. Kept the current desktop.";
                }
            }
            _ => {}
        }
        true
    }

    fn open_network(&mut self, name: &str) -> anyhow::Result<()> {
        use anyhow::Context;
        let profile = self.profile.directory().context("missing profile")?;
        let network = (name != LOCAL).then_some(name);
        let options = if network.is_some() {
            files::Options {
                offline: self.networks.offline,
                quota: self.networks.quota,
                ..Default::default()
            }
        } else {
            files::Options::default()
        };
        let work = Work::open(profile, &self.networks.home, network, false, options)?;
        // Bind the new agent, library and rules before replacing the old pages.
        // Never carry a worker, pending prompt, supplier or file path across.
        let mut next = Self::installed(
            self.home.clone(),
            self.packages.clone(),
            Some(work),
            std::mem::take(&mut self.networks),
            Default::default(),
            self.next_id,
        );
        next.next_invocation = self.next_invocation;
        next.profile = std::mem::take(&mut self.profile);
        next.configure_session(self.library.capture.is_some());
        *self = next;
        Ok(())
    }

    pub(super) fn configure_session(&mut self, observe: bool) {
        if !observe {
            self.library.capture = None;
        }
        if let Some(notes) = self.library.work.as_mut().and_then(|w| w.notes.as_mut()) {
            if notes.pending() {
                self.notice = "Unresolved write. Ctrl-O to reconcile save";
            }
            #[cfg(feature = "test-interrupt")]
            {
                notes.trial = self.library.capture.clone();
            }
        }
    }
}
