//! A second presentation of the same investigation. Never push a guest page
//! to navigate here. The worker stack may contain an unanswered invocation.
use super::{
    Button, Command, Desktop, Event, Filter, Frame, Inspector, Measurements, Selection, Tab,
    network::Panel,
};
use crate::desktop::{
    managers::{Command as Manage, Target},
    measurements::{Reading, bytes},
};
use trust_network::{Address, activity::Detail};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::desktop) enum Category {
    Messages,
    Disclosures,
    Privileged,
    Decisions,
    Outcomes,
}

impl Category {
    const ALL: [Self; 5] = [
        Self::Messages,
        Self::Disclosures,
        Self::Privileged,
        Self::Decisions,
        Self::Outcomes,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Messages => "Messages and subscriptions",
            Self::Disclosures => "Disclosures",
            Self::Privileged => "Privileged actions",
            Self::Decisions => "Decisions",
            Self::Outcomes => "Outcomes",
        }
    }

    pub(super) fn includes(self, e: &Event) -> bool {
        use Detail::*;
        match self {
            Self::Messages => matches!(e.detail, Attempted | Subscription { .. } | Sent { .. }),
            Self::Disclosures => matches!(e.detail, Sent { .. } | Access { .. }),
            Self::Privileged => matches!(
                e.detail,
                Authority(_) | Permission { .. } | OrderTerms { .. } | Charge { .. }
            ),
            Self::Decisions => matches!(e.detail, Permission { .. } | Trust { .. }),
            Self::Outcomes => matches!(e.detail, Outcome(_) | Accepted { .. } | Charge { .. }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::desktop) enum Route {
    Running,
    ManagerInfo,
    Limits,
    EditLimits(Address, Option<super::limits::Field>),
    Installed,
    Updates,
    Permissions,
    Usage,
    Network(Panel),
    Activity,
    Events(Category),
    Trust,
    Inspect,
}

impl Route {
    pub(in crate::desktop) fn connection() -> Self {
        Self::Network(Panel::Connection)
    }

    pub(super) fn selection(self) -> Selection {
        let mut current = Inspector::new(Tab::Network, Filter::All).current;
        current.route = Some(self);
        match self {
            Self::Events(category) => current.filter = Filter::Category(category),
            Self::Permissions => current.tab = Tab::Permissions,
            Self::Running => current.expanded = false,
            _ => (),
        }
        current
    }

    fn label(self) -> &'static str {
        match self {
            Self::Running | Self::ManagerInfo => "Running",
            Self::Limits | Self::EditLimits(..) => "App limits",
            Self::Installed => "Installed",
            Self::Updates => "Updates",
            Self::Permissions => "Permissions",
            Self::Usage => "Service usage",
            Self::Activity => "All activity",
            Self::Events(c) => c.label(),
            Self::Network(panel) => panel.label(),
            Self::Trust => "Inspect Trust",
            Self::Inspect => "Inspect",
        }
    }
}

impl Selection {
    pub(super) fn live(&self) -> bool {
        matches!(self.route, Some(Route::Running | Route::Installed))
            || matches!(self.route, None | Some(Route::Inspect))
                && matches!(self.tab, Tab::Overview | Tab::Performance)
    }
    pub(super) fn link(&self) -> bool {
        matches!(self.route, Some(Route::Installed | Route::Updates))
    }
}

impl Desktop {
    pub(in crate::desktop) fn in_system(&self) -> bool {
        self.inspector
            .as_ref()
            .is_some_and(|s| s.current.route.is_some())
    }

    pub(in crate::desktop) fn accepts_link(&self) -> bool {
        self.inspector.as_ref().is_some_and(|s| s.current.link())
    }

    pub(in crate::desktop) fn background_system(&mut self) {
        if !self.in_system() {
            return;
        }
        self.stop_preview();
        let mut state = self.inspector.take().unwrap();
        if self.playground && self.graphical {
            // Rebuild inventory and action bindings on return. Only the investigation
            // and its position in Running need to survive an app switch.
            state.loaded = None;
            state.inventory.clear();
            state.updates.clear();
            self.background_manager = Some(super::BackgroundManager {
                state,
                older_pages: self.workers().map(|(p, _)| p.instance).collect(),
            });
        }
    }

    pub(in crate::desktop) fn show_manager(&mut self) {
        if self.in_system() {
            self.show_inspector();
        } else if let Some(manager) = self.background_manager.take() {
            self.stop_preview();
            self.navigating = false;
            self.inspector = Some(manager.state);
            self.prepare_view();
        } else {
            self.running_apps();
        }
    }

    pub(in crate::desktop) fn open_system(&mut self, route: Route) {
        self.stop_preview();
        let mut state = Inspector::new(Tab::Overview, Filter::All);
        state.return_home = self.navigating && !self.playground;
        self.navigating = false;
        state.current = route.selection();
        self.inspector = Some(state);
        self.prepare_view();
        self.show_inspector();
    }

    pub(in crate::desktop) fn open_activity(&mut self, filter: Filter) {
        self.background_manager = None;
        self.stop_preview();
        self.navigating = false;
        let mut state = Inspector::new(Tab::Network, filter);
        state.current.route = Some(Route::Activity);
        self.inspector = Some(state);
        self.show_inspector();
    }

    pub(in crate::desktop) fn compact_inspector(&mut self) {
        let Some(state) = &mut self.inspector else {
            return;
        };
        let release = self.page.guest.as_ref().map(|g| g.pin.release_digest());
        if state.current.route == Some(Route::Inspect)
            && matches!(state.current.filter, Filter::Release(id) if Some(id) == release)
        {
            state.attached_page = Some(self.page.instance);
            state.current.route = None;
            state.history.clear();
            self.show_inspector();
        } else {
            let tab = state.current.tab;
            self.open_inspector(tab, release.map(Filter::Release).unwrap_or_default());
        }
    }

    // Inventory opens verified packages and may read local installation records.
    // Take a snapshot at entry or explicit refresh, never on a timer tick.
    pub(super) fn prepare_view(&mut self) {
        let Some(state) = self.inspector.as_ref() else {
            return;
        };
        let route = state.current.route;
        let storage = matches!(state.current.tab, Tab::Overview | Tab::Storage);
        if route.is_some() {
            self.background_manager = None;
            self.stop_preview();
        }
        if state.loaded != route {
            let updates = route == Some(Route::Updates);
            let inventory = matches!(
                route,
                Some(Route::Installed | Route::Running | Route::Limits)
            ) || (matches!(route, Some(Route::EditLimits(..)))
                && state.inventory.is_empty());
            let rows = if updates && !self.has_update_sources() {
                vec![]
            } else if inventory || updates {
                self.inventory_rows(if updates { "Updates" } else { "Installed" })
                    .unwrap_or_else(|_| {
                        self.notice =
                            "Inventory unavailable. Check the profile and installed releases.";
                        vec![]
                    })
            } else {
                vec![]
            };
            let state = self.inspector.as_mut().unwrap();
            if updates {
                state.updates = rows;
            } else if inventory {
                state.inventory = rows;
            }
            state.loaded = route;
            if inventory {
                self.refresh_capacity();
                self.reconcile_storage();
            }
        }
        if storage {
            self.reconcile_storage();
        }
    }
}

impl Frame {
    pub(super) fn workspace_header(&mut self, route: Route, current: &Selection, desk: &Desktop) {
        use Route::*;
        self.section = match route {
            Network(_) => "Network",
            Activity | Events(_) | Trust => "Activity",
            Inspect if !matches!(current.filter, Filter::Page(..) | Filter::Release(_)) => {
                "Activity"
            }
            _ => "Applications",
        };
        if route != Inspect {
            self.active = route.label().into();
        }
        let (network, persona) = desk.labels();
        let scope = match route {
            ManagerInfo => "About System Manager".into(),
            Inspect | Events(_) => current.filter.label(),
            Activity if current.filter != Filter::All => current.filter.label(),
            _ => self.active.clone(),
        };
        let global =
            if self.section == "Applications" || matches!(current.filter, Filter::Review(_)) {
                ""
            } else {
                " · All applications"
            };
        self.title = format!("System Manager · {scope}{global} · {persona} / {network}");
        for (label, dest) in [
            ("Applications", Running),
            ("Network", Route::connection()),
            ("Activity", Activity),
        ] {
            let id = self.bind(Command::Route(dest));
            self.sections.push(Button {
                label: label.into(),
                id,
            });
        }
        let section = self.section;
        let mut destination = |dest: Route| {
            let id = self.bind(Command::Route(dest));
            self.destinations.push(Button {
                label: dest.label().into(),
                id,
            });
        };
        match section {
            "Network" => Panel::ALL.map(Network).into_iter().for_each(destination),
            "Activity" => {
                destination(Activity);
                for category in Category::ALL {
                    destination(Events(category));
                }
                destination(Trust);
            }
            _ => {
                for dest in [Running, Installed, Updates, Permissions, Usage, Limits] {
                    destination(dest);
                }
                let id = self.bind(Command::Manage(Manage::Budget));
                self.destinations.push(Button {
                    label: "Desktop budget".into(),
                    id,
                });
            }
        }
        self.tool("Compact Inspector", Command::Compact);
    }

    pub(super) fn workspace_body(
        &mut self,
        state: &Inspector,
        desk: &Desktop,
        route: Route,
        events: &[Event],
        measures: &Measurements,
    ) -> bool {
        let current = &state.current;
        match route {
            Route::Network(panel) => {
                if desk.library.work.is_some() {
                    self.tool("Switch network", Command::Manage(Manage::Networks));
                }
                if panel == Panel::Compute && desk.activity.provider.is_some() {
                    self.tool(
                        "Check simulated job status",
                        Command::Manage(Manage::JobStatus),
                    );
                }
                self.network(panel, desk, current, events, measures);
            }
            Route::Limits | Route::EditLimits(..) => self.limits(desk, state, route),
            Route::ManagerInfo => {
                self.status = "Part of the desktop host".into();
                self.details.push("System Manager shares the desktop process. It uses no app worker and has no separate CPU, memory or disk readings.".into());
                self.details.push("App limits apply to guest applications. Closing System Manager leaves your apps running.".into());
            }
            Route::Running | Route::Installed | Route::Updates => self.apps(state, desk, route),
            Route::Usage => {
                self.service_usage(desk, events, measures);
                self.tool("Inspect activity", Command::Route(Route::Activity));
            }
            Route::Trust => {
                self.details.extend(crate::desktop::inspect::rows(
                    &desk.library,
                    events,
                    measures,
                ));
                self.columns = vec!["Event", "Checked evidence"];
                for e in events
                    .iter()
                    .rev()
                    .filter(|e| matches!(e.detail, Detail::Trust { .. } | Detail::Accepted { .. }))
                {
                    self.row(
                        e.sequence.to_string(),
                        vec![
                            format!("#{}", e.sequence),
                            crate::desktop::observe::describe(e),
                        ],
                        Command::Select(e.sequence),
                    );
                }
            }
            Route::Inspect => {
                if matches!(current.tab, Tab::Overview | Tab::Performance) {
                    self.app_budget(desk, current.filter);
                }
                if current.tab == Tab::Overview {
                    self.controls(desk, current.filter);
                }
                return false;
            }
            Route::Activity | Route::Events(_) | Route::Permissions => {
                if (route == Route::Activity && current.filter == Filter::All)
                    || route == Route::Events(Category::Decisions)
                {
                    self.temporary_approvals(desk);
                }
                return false;
            }
        }
        true
    }

    pub(super) fn temporary_approvals(&mut self, desk: &Desktop) {
        if desk.playground {
            self.details.push("Temporary desktop · last 64 automatic approvals in this context. Each answers one request. Explicit blocks, recipient choices and spending reviews still apply.".into());
            self.details.push("The release prefix identifies the requesting app. Check activity separately for delivery and verified acceptance.".into());
            self.details.extend(desk.permission_log.iter().cloned());
        }
    }

    fn controls(&mut self, desk: &Desktop, filter: Filter) {
        let mut workers = desk.workers().filter(|(p, g)| {
            let d = g.pin.release_digest();
            p.context == desk.context
                && (filter == Filter::Release(d) || filter == Filter::Page(d, p.instance))
        });
        let Some((page, guest)) = workers.next() else {
            return;
        };
        if workers.next().is_some() {
            self.details
                .push("Select a page to manage its worker.".into());
            return;
        }
        let target = Target::of(page, guest);
        self.details.extend(desk.worker_details(page, guest));
        self.tool(
            "Favor this release for one minute",
            Command::Manage(Manage::Favor(target)),
        );
        if desk.movable(page, guest) {
            if page.suspended || page.instance != desk.page.instance {
                self.tool("Resume this page", Command::Manage(Manage::Resume(target)));
            }
            if !page.suspended {
                self.tool(
                    "Suspend page and stop its playback",
                    Command::Manage(Manage::Suspend(target)),
                );
            }
            self.tool(
                "Close this page…",
                Command::Manage(Manage::AskClose(target)),
            );
        } else {
            self.details.push(
                if page.kind == super::PageKind::Navigation {
                    "Use F10 to stop or switch Home."
                } else {
                    "Finish or cancel the current request before moving pages."
                }
                .into(),
            );
        }
        self.tool(
            "Manage local rules",
            Command::Review(super::review::Action::Rules),
        );
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::desktop) enum Sort {
    #[default]
    Original,
    Cpu,
    Memory,
    Disk,
}

impl Sort {
    fn value(self, r: &Reading) -> Option<u64> {
        match self {
            Self::Cpu => r.cpu,
            Self::Memory => r.memory,
            Self::Disk => r.disk,
            Self::Original => None,
        }
    }
}

impl Frame {
    fn apps(&mut self, state: &Inspector, desk: &Desktop, route: Route) {
        let current = &state.current;
        let running = route == Route::Running;
        self.follow = false;
        if route == Route::Updates {
            self.columns = vec!["Updates"];
            if state.updates.is_empty() {
                self.details
                    .push("Choose a network and persona to review saved updates.".into());
            }
            for (label, row) in self.page(&state.updates, current.offset) {
                let key = row["exact"].as_str().unwrap_or("sources").into();
                self.row(key, vec![label.clone()], Command::Inventory(row.clone()));
            }
            return;
        }
        self.columns = vec!["Application", "Status", "CPU %", "Memory", "Local disk"];
        for (label, key) in [
            ("Sort by CPU", Sort::Cpu),
            ("Sort by memory", Sort::Memory),
            ("Sort by local disk", Sort::Disk),
        ] {
            self.tool(label, Command::Sort(key));
        }
        self.details.push("CPU % per release · 100% is one core. Memory is summed worker RSS and can include shared pages. — means unavailable.".into());
        let mut groups = Vec::new();
        let workers = || desk.workers().filter(|(p, _)| p.context == desk.context);
        if running {
            self.tool(
                if current.expanded {
                    "Group pages"
                } else {
                    "Expand pages"
                },
                Command::Expand,
            );
            self.details.insert(
                0,
                format!(
                    "{} workers in this desktop. CPU is shared by release.",
                    workers().count()
                ),
            );
            let mut seen = std::collections::HashSet::new();
            for (page, guest) in workers() {
                let release = guest.pin.release_digest();
                if !seen.insert(release) {
                    continue;
                }
                let pages = workers()
                    .filter(|(_, g)| g.pin.release_digest() == release)
                    .count();
                let status = if pages > 1 {
                    format!("{pages} pages")
                } else {
                    worker_status(page, guest).into()
                };
                groups.push((
                    guest.pin.display_name().to_owned(),
                    release,
                    status,
                    None,
                    desk.measurements(release),
                ));
            }
        } else {
            if state.inventory.is_empty() {
                self.details
                    .push("No reviewed applications available.".into());
            }
            for (label, row) in &state.inventory {
                let Some(release) = row["digest"]
                    .as_str()
                    .and_then(|s| s.parse::<Address>().ok())
                else {
                    continue;
                };
                let source = if row.get("starter").is_some() {
                    "Starter"
                } else {
                    "Participant"
                };
                groups.push((
                    label.clone(),
                    release,
                    source.into(),
                    Some(row),
                    desk.measurements(release),
                ));
            }
        }
        let sort = current.sort;
        groups.sort_by_key(|(.., reading)| {
            let value = sort.value(reading);
            (
                value.is_none(),
                value.map(|v| if current.reverse { v } else { u64::MAX - v }),
            )
        });
        if let Some((.., reading)) = groups.first() {
            self.details.push(reading.disk_age());
        }
        let visible = if running {
            &groups[..]
        } else {
            self.page(&groups, current.offset)
        };
        for (label, release, status, inventory, reading) in visible {
            let mut cells = vec![label.clone(), status.clone()];
            cells.extend(reading.cells());
            let filter = Filter::Release(*release);
            let command = inventory.map_or(Command::Object(filter), |row| {
                Command::Inventory(row.clone())
            });
            self.row(filter.label(), cells, command);
            self.rows.last_mut().unwrap().search = release.to_string();
            if running && current.expanded {
                for (page, guest) in workers().filter(|(_, g)| g.pin.release_digest() == *release) {
                    let filter = Filter::Page(*release, page.instance);
                    self.row(
                        filter.label(),
                        vec![
                            format!("  ↳ Page {}", page.instance),
                            worker_status(page, guest).into(),
                            String::new(),
                            bytes(desk.page_memory(page.instance)),
                            String::new(),
                        ],
                        Command::Object(filter),
                    );
                    self.rows.last_mut().unwrap().search = format!("{label} {release}");
                }
            }
        }
        if running {
            self.row(
                "system-manager".into(),
                vec![
                    "System Manager".into(),
                    "Desktop host".into(),
                    "—".into(),
                    "—".into(),
                    "—".into(),
                ],
                Command::Route(Route::ManagerInfo),
            );
        }
    }

    pub(super) fn page<'a, T>(&mut self, list: &'a [T], start: usize) -> &'a [T] {
        const PAGE: usize = 10;
        let offset = start.min(list.len().saturating_sub(1) / PAGE * PAGE);
        if offset > 0 {
            self.tool("Previous", Command::Offset(offset - PAGE));
        }
        if list.len() > offset + PAGE {
            self.tool("More", Command::Offset(offset + PAGE));
        }
        &list[offset..(offset + PAGE).min(list.len())]
    }
}

fn worker_status(page: &crate::desktop::Page, guest: &crate::desktop::Sandbox) -> &'static str {
    if page.suspended {
        "Suspended"
    } else if guest.waiting() {
        "Waiting"
    } else {
        "Running"
    }
}
