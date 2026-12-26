//! Network selection belongs to the host. Navigation guests receive shortcuts
//! only for the open installation and cannot propose switching to another one.
use super::{App, Desktop, Event, files, work::Work};
use crate::desktop::PageKind;
use std::{fs, path::PathBuf};

#[derive(Default)]
pub(super) struct Networks {
    home: PathBuf,
    shortcuts: Vec<(App, Vec<String>)>,
    samples: Option<Samples>,
    offline: bool,
    quota: Option<u64>,
    names: Vec<String>,
    pub focus: Option<usize>,
}

// Only reattach the launcher's samples to the original disposable identity.
struct Samples {
    owner: super::policy::Principal,
    suppliers: Vec<trust_network::Id>,
    films: Vec<crate::media::Entry>,
    import: Option<PathBuf>,
    export: Option<PathBuf>,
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
    pub(super) fn remember_samples(&mut self) {
        let Some(files) = self.library.work.as_ref().and_then(|w| w.files.as_ref()) else {
            return;
        };
        self.networks.samples = Some(Samples {
            owner: self.principal(),
            suppliers: files.options.suppliers.clone(),
            films: self.activity.films.clone(),
            import: self.import.clone(),
            export: self.export.clone(),
        });
    }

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
                } else if self.playground {
                    self.review_network(i);
                } else if self.open_network(&name).is_err() {
                    self.navigating = self.page.kind == PageKind::Host;
                    self.notice = "Could not open network. Kept the current desktop.";
                }
            }
            _ => {}
        }
        true
    }

    // Keep these indices bound to one local scan across pages. The window
    // and text displays share the same choices and confirmation.
    pub(super) fn network_choices(&mut self, offset: usize) {
        use super::managers::Command;
        let Some(work) = &self.library.work else {
            return;
        };
        let mut choices = Vec::new();
        const PAGE: usize = 24;
        for (index, name) in self
            .networks
            .names
            .iter()
            .enumerate()
            .skip(offset)
            .take(PAGE)
        {
            let suffix = if name == &work.place {
                " · current"
            } else {
                ""
            };
            choices.push((
                format!("{}{suffix}", label(name)),
                Command::SelectNetwork(index),
            ));
        }
        if offset + PAGE < self.networks.names.len() {
            choices.push(("More networks".into(), Command::NetworkPage(offset + PAGE)));
        }
        if offset >= PAGE {
            choices.push((
                "Previous networks".into(),
                Command::NetworkPage(offset - PAGE),
            ));
        }
        self.manager_menu("Choose network · host", choices, vec![]);
    }

    pub(super) fn review_network(&mut self, index: usize) {
        let Some(name) = self.networks.names.get(index) else {
            return;
        };
        if self.library.work.as_ref().is_some_and(|w| w.place == *name) {
            self.notice = "Already on this network";
            return;
        }
        let mut rows = vec![
            format!("Switch to {}?", label(name)),
            "This closes all open pages and stops playback. Unsaved changes may be lost.".into(),
        ];
        if name != LOCAL && !self.networks.offline {
            rows.push(
                "The host will request a persona and may contact the selected network.".into(),
            );
        }
        self.confirm_network(name.clone(), rows);
    }

    pub(super) fn switch_network(&mut self, name: &str) {
        self.refresh_networks();
        if !self.networks.names.iter().any(|n| n == name) || self.open_network(name).is_err() {
            self.notice = "Could not open network. Kept the current desktop.";
        }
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
        let mut work = Work::open(profile, &self.networks.home, network, false, options)?;
        let mut activity = super::activity::Activity::default();
        let mut image = None;
        if self.playground && name != LOCAL {
            let sample = self
                .networks
                .samples
                .as_ref()
                .filter(|s| {
                    work.notes
                        .as_ref()
                        .is_some_and(|n| n.principal() == s.owner)
                })
                .context("Outside the disposable session")?;
            work.files
                .as_mut()
                .context("Missing sample library")?
                .options
                .suppliers
                .clone_from(&sample.suppliers);
            activity.films.clone_from(&sample.films);
            image = Some((sample.import.clone(), sample.export.clone()));
        }
        // Bind the new agent, library and rules before replacing the old pages.
        // Never carry a worker, pending prompt, supplier or file path across.
        let home = self.home.clone();
        let mut next = Self::installed(
            super::Home::None,
            self.packages.clone(),
            Some(work),
            std::mem::take(&mut self.networks),
            activity,
            self.playground,
            self.next_id,
        );
        if let Some((import, export)) = image {
            next.import = import;
            next.export = export;
        }
        next.next_invocation = self.next_invocation;
        next.graphical = self.graphical;
        next.progress = std::mem::take(&mut self.progress);
        self.stop_preview();
        next.capacity = std::mem::take(&mut self.capacity);
        next.profile = std::mem::take(&mut self.profile);
        let observe = self.library.capture.is_some();
        *self = next;
        self.capacity.new_context();
        self.start_home(home);
        self.configure_session(observe);
        if self.playground {
            self.section(PageKind::Applications);
        }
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
