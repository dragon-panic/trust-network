//! The requesting component gets only an acknowledgement. The host draws the
//! next view and binds its choices independently of the guest's button IDs.
use super::{Desktop, Input, Menu, Outcome, Overlay, Page, PageKind, Sandbox, sandbox::Intent};
use trust_network::Address;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Target {
    instance: u64,
    generation: u64,
    release: Address,
}

impl Target {
    pub(super) fn of(page: &Page, guest: &Sandbox) -> Self {
        Self {
            instance: page.instance,
            generation: guest.generation(),
            release: guest.pin.release_digest(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Command {
    Running,
    Limits,
    Networks,
    JobStatus,
    NetworkPage(usize),
    SelectNetwork(usize),
    Network(&'static str),
    Usage(Option<Address>),
    Inspect(Target),
    Favor(Target),
    Suspend(Target),
    Resume(Target),
    AskClose(Target),
    Close(Target),
}

fn panel(intent: &Intent) -> Result<Command, &'static str> {
    if intent.action != "View" || intent.input.is_some() || intent.scope != "Reference" {
        return Err("Denied");
    }
    use Command::*;
    Ok(match intent.schema.as_str() {
        "tn/desktop/running/1" => Running,
        "tn/desktop/limits/1" => Limits,
        "tn/desktop/usage/1" => Usage(None),
        "tn/desktop/networks/1" => Networks,
        "tn/desktop/connection/1" => Network("connection"),
        "tn/desktop/providers/1" => Network("providers"),
        "tn/desktop/activity/1" => Network("activity"),
        "tn/desktop/compute/1" => Network("compute"),
        _ => return Err("Unavailable"),
    })
}

// Only the host window receives these summaries. The target stays in Rust.
#[derive(serde::Serialize)]
pub(super) struct RunningPage<'a> {
    name: &'a str,
    page: u64,
    active: bool,
    suspended: bool,
    pub(super) movable: bool,
    #[serde(skip)]
    pub(super) target: Target,
}

impl Desktop {
    pub(super) fn running_pages(&self) -> impl Iterator<Item = RunningPage<'_>> {
        self.workers()
            .filter(|(p, _)| p.kind != PageKind::Navigation && p.context == self.context)
            .map(|(p, g)| RunningPage {
                name: g.pin.display_name(),
                page: p.instance,
                active: self.page.instance == p.instance,
                suspended: p.suspended,
                movable: self.movable(p, g),
                target: Target::of(p, g),
            })
    }

    pub(super) fn manager_intent(&mut self, intent: Intent) {
        self.page.application_rows.clear();
        let command = match panel(&intent) {
            Ok(Command::Networks) if self.library.work.is_none() => {
                return self.refuse("Unavailable");
            }
            Ok(command) => command,
            Err(reason) => return self.refuse(reason),
        };
        let instance = self.page.instance;
        self.send(false, Input::Reply(Outcome::Completed(None)));
        if self.page.instance == instance && !self.page.lost() {
            self.manager_command(command);
        }
    }

    pub(super) fn network_panel(&mut self, section: &'static str) {
        use Command::*;
        let mut choices = vec![("Refresh this view".into(), Network(section))];
        for (label, destination) in [
            ("Connection", "connection"),
            ("Providers and storage", "providers"),
            ("All application traffic", "activity"),
            ("Compute and costs", "compute"),
        ] {
            if destination != section {
                choices.push((label.into(), Network(destination)));
            }
        }
        if section == "compute" && self.activity.provider.is_some() {
            choices.push(("Check simulated job status".into(), JobStatus));
        }
        if self.library.work.is_some() {
            choices.push(("Switch network".into(), Networks));
        }
        let rows = self.infrastructure_rows(section);
        self.manager_menu("Network Manager · host", choices, rows);
    }

    pub(super) fn running_apps(&mut self) {
        self.refresh_capacity();
        let mut choices = vec![];
        for (page, guest) in self.workers() {
            let state = if page.suspended {
                "suspended"
            } else if guest.waiting() {
                "waiting for a reply"
            } else if page.kind == PageKind::Navigation {
                "Home"
            } else if page.instance == self.page.instance {
                "open"
            } else {
                "in background"
            };
            let playing = if self.activity.playing_for(page.instance) {
                " · playback"
            } else {
                ""
            };
            let memory = guest.footprint().map_or_else(
                || "RSS unknown".into(),
                |(rss, _, _)| format!("{} MiB resident", rss.div_ceil(1024)),
            );
            choices.push((
                format!(
                    "{} · page {} · {state}{playing} · {memory}",
                    guest.pin.app, page.instance
                ),
                Command::Inspect(Target::of(page, guest)),
            ));
        }
        let total = choices.len();
        choices.extend([
            ("Refresh running apps".into(), Command::Running),
            ("App limits".into(), Command::Limits),
            ("Service usage".into(), Command::Usage(None)),
        ]);
        self.manager_menu(
            "Running apps · host",
            choices,
            vec![
                format!("{total} workers in this desktop. CPU is shared by release."),
                "Select a page for CPU, priority, activity and controls.".into(),
            ],
        );
    }

    fn selected_page(&self, target: Target) -> Option<(&Page, &Sandbox)> {
        self.workers()
            .find(|(p, g)| p.context == self.context && Target::of(p, g) == target && g.live())
    }

    // Moving either half independently could deliver a result to the wrong
    // caller. Leave the pair to the existing cancellation and return paths.
    fn movable(&self, page: &Page, guest: &Sandbox) -> bool {
        page.kind != PageKind::Navigation
            && page.invocation.is_none()
            && !guest.waiting()
            && self.page.invocation.is_none()
            && self.history.iter().all(|p| p.invocation.is_none())
    }

    pub(super) fn manager_command(&mut self, command: Command) {
        use Command::*;
        let target = match command {
            Running => return self.running_apps(),
            Network(section) => return self.network_panel(section),
            Usage(release) => {
                let mut choices = vec![("Refresh this view".into(), Usage(release))];
                if release.is_some() {
                    choices.push(("All app service usage".into(), Usage(None)));
                }
                choices.push(("Running apps".into(), Running));
                return self.manager_menu(
                    "Service usage · host",
                    choices,
                    self.service_usage_rows(release),
                );
            }
            JobStatus => return self.activity_page(false, false),
            Networks => {
                self.refresh_networks();
                return self.network_choices(0);
            }
            NetworkPage(offset) => return self.network_choices(offset),
            SelectNetwork(index) => return self.review_network(index),
            Limits => {
                self.refresh_capacity();
                self.overlay = Some(Overlay::Menu(Menu::Limits, 0));
                return;
            }
            Inspect(t) | Favor(t) | Suspend(t) | Resume(t) | AskClose(t) | Close(t) => t,
        };
        self.refresh_capacity();
        let Some((page, guest)) = self.selected_page(target) else {
            self.notice = "Page changed. Refresh running apps";
            return;
        };
        let movable = self.movable(page, guest);
        match command {
            Inspect(_) => {
                let mut rows = self.worker_details(page, guest);
                let mut choices = vec![
                    ("Favor this release for one minute".into(), Favor(target)),
                    (
                        "Service usage for this release".into(),
                        Usage(Some(target.release)),
                    ),
                ];
                if movable {
                    if page.suspended || page.instance != self.page.instance {
                        choices.push(("Resume this page".into(), Resume(target)));
                    }
                    if !page.suspended {
                        choices
                            .push(("Suspend page and stop its playback".into(), Suspend(target)));
                    }
                    choices.push(("Close this page…".into(), AskClose(target)));
                } else if page.kind == PageKind::Navigation {
                    rows.push("Use F10 to stop or switch Home.".into());
                } else {
                    rows.push("Finish or cancel the current request before moving pages.".into());
                }
                choices.push(("All running apps".into(), Running));
                self.manager_menu(
                    &format!("{} · page {}", guest.pin.app, target.instance),
                    choices,
                    rows,
                );
            }
            Favor(_) => {
                self.capacity.favor(target.release);
                self.manager_command(Inspect(target));
            }
            AskClose(_) if movable => {
                let warning = if guest.pin.is_run_once() {
                    "Run once. Closing discards this temporary draft."
                } else {
                    "Unsaved changes may be lost. Only the last recovery copy can be reopened."
                };
                self.confirm_close(
                    target,
                    vec![
                        guest.pin.label(),
                        format!("Page {}", target.instance),
                        warning.into(),
                        "Closing stops playback. Provider operations may continue.".into(),
                        "An interrupted save still needs reconciliation.".into(),
                    ],
                );
            }
            Close(_) | Resume(_) | Suspend(_) if movable => {
                let index = self
                    .history
                    .iter()
                    .position(|p| p.instance == target.instance);
                if !matches!(command, Resume(_)) && self.activity.playing_for(target.instance) {
                    self.control_playback(super::activity::Transport::Stop);
                }
                match command {
                    Close(_) => {
                        if let Some(index) = index {
                            self.history.remove(index);
                        } else if self.history.is_empty() {
                            self.page = self.build(PageKind::Host, vec![]);
                        } else {
                            self.back();
                        }
                        self.refresh_capacity();
                        self.notice = "Page closed";
                    }
                    Suspend(_) => {
                        let page = match index {
                            Some(i) => &mut self.history[i],
                            None => &mut self.page,
                        };
                        page.suspended = true;
                        self.running_apps();
                        self.notice = "Page suspended. Its worker and draft stay in memory";
                    }
                    Resume(_) => {
                        if let Some(index) = index {
                            let page = self.history.remove(index);
                            self.history.push(std::mem::replace(&mut self.page, page));
                        }
                        self.page.suspended = false;
                        self.navigating = false;
                        self.notice = "Page resumed";
                    }
                    _ => unreachable!(),
                }
            }
            _ => self.notice = "Finish the request before changing pages",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_never_accepts_a_selection_or_a_wider_request() {
        let mut intent = Intent {
            action: "View".into(),
            input: None,
            scope: "Reference".into(),
            schema: "tn/desktop/running/1".into(),
        };
        assert_eq!(panel(&intent), Ok(Command::Running));
        intent.input = Some(super::super::sandbox::Item {
            token: 7,
            schema: intent.schema.clone(),
        });
        assert_eq!(panel(&intent), Err("Denied"));
        intent.input = None;
        intent.scope = "Read".into();
        assert_eq!(panel(&intent), Err("Denied"));
        intent.scope = "Reference".into();
        intent.action = "Edit".into();
        assert_eq!(panel(&intent), Err("Denied"));
        intent.action = "View".into();
        intent.schema = "tn/desktop/stop/1".into();
        assert_eq!(panel(&intent), Err("Unavailable"));
    }
}
