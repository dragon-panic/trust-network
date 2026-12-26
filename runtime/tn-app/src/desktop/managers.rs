//! The requesting component gets only an acknowledgement. The host draws the
//! next view and binds its choices independently of the guest's button IDs.
use super::inspector::{Route, network::Panel};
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
    Budget,
    Networks,
    JobStatus,
    NetworkPage(usize),
    SelectNetwork(usize),
    Network(Panel),
    Usage,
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
        "tn/desktop/usage/1" => Usage,
        "tn/desktop/networks/1" => Networks,
        "tn/desktop/connection/1" => Network(Panel::Connection),
        "tn/desktop/providers/1" => Network(Panel::Providers),
        "tn/desktop/activity/1" => Network(Panel::Traffic),
        "tn/desktop/compute/1" => Network(Panel::Compute),
        _ => return Err("Unavailable"),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RunningTarget {
    Worker(Target),
    SystemManager,
}

// Only the host window receives these summaries. The target stays in Rust.
#[derive(serde::Serialize)]
pub(super) struct RunningPage<'a> {
    name: &'a str,
    page: Option<u64>,
    active: bool,
    suspended: bool,
    pub(super) movable: bool,
    #[serde(skip)]
    pub(super) target: RunningTarget,
}

impl Desktop {
    pub(super) fn running_pages(&self) -> Vec<RunningPage<'_>> {
        let active = self.in_system();
        let mut pages: Vec<_> = self
            .workers()
            .filter(|(p, _)| p.kind != PageKind::Navigation && p.context == self.context)
            .map(|(p, g)| RunningPage {
                name: g.pin.display_name(),
                page: Some(p.instance),
                active: !active && self.page.instance == p.instance,
                suspended: p.suspended,
                movable: self.movable(p, g),
                target: RunningTarget::Worker(Target::of(p, g)),
            })
            .collect();
        if active || self.background_manager.is_some() {
            let index = self.background_manager.as_ref().map_or(0, |manager| {
                pages
                    .iter()
                    .position(|p| p.page.is_some_and(|id| manager.older_pages.contains(&id)))
                    .unwrap_or(pages.len())
            });
            pages.insert(
                index,
                RunningPage {
                    name: "System Manager",
                    page: None,
                    active,
                    suspended: false,
                    movable: true,
                    target: RunningTarget::SystemManager,
                },
            );
        }
        pages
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

    pub(super) fn running_apps(&mut self) {
        self.open_system(Route::Running);
    }

    pub(super) fn selected_page(&self, target: Target) -> Option<(&Page, &Sandbox)> {
        self.workers()
            .find(|(p, g)| p.context == self.context && Target::of(p, g) == target && g.live())
    }

    // Moving either half independently could deliver a result to the wrong
    // caller. Leave the pair to the existing cancellation and return paths.
    pub(super) fn movable(&self, page: &Page, guest: &Sandbox) -> bool {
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
            Network(panel) => return self.open_system(Route::Network(panel)),
            Usage => return self.open_system(Route::Usage),
            JobStatus => return self.activity_page(false, false),
            Networks => {
                self.refresh_networks();
                return self.network_choices(0);
            }
            NetworkPage(offset) => return self.network_choices(offset),
            SelectNetwork(index) => return self.review_network(index),
            Limits => return self.open_system(Route::Limits),
            Budget => {
                self.refresh_capacity();
                self.overlay = Some(Overlay::Menu(Menu::Budget, 0));
                return;
            }
            Favor(t) | Suspend(t) | Resume(t) | AskClose(t) | Close(t) => t,
        };
        self.refresh_capacity();
        let Some((page, guest)) = self.selected_page(target) else {
            self.notice = "Page changed. Refresh running apps";
            return;
        };
        let movable = self.movable(page, guest);
        match command {
            Favor(_) => {
                self.capacity.favor(target.release);
                self.refresh_capacity();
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
                        self.show_inspector();
                        self.notice = "Page suspended. Its worker and draft stay in memory";
                    }
                    Resume(_) => {
                        self.background_system();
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
