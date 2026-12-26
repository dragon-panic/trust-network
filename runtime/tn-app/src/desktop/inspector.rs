//! One private selection for the host's keyboard and window inspectors.
//! Display indices resolve against the ticket that presented them.
mod accounting;
mod limits;
pub(super) mod network;
mod workspace;
pub(super) use workspace::{Category, Route, Sort};
mod pauses;
pub(super) use pauses::{Breakpoints, Pause};
mod evidence;
mod preview;
mod progress;
mod timeline;
pub(super) use progress::Display;

type Measurements = std::collections::BTreeMap<u64, trust_network::activity::AttemptInfo>;

use super::management::infrastructure::service;
use super::{Desktop, PageKind, review};
use serde::Serialize;
use trust_network::{
    Address, Id,
    activity::{Event, Scope, Source},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tab {
    Overview,
    Network,
    Permissions,
    Services,
    Storage,
    Performance,
    Console,
}

impl Tab {
    const ALL: [Self; 7] = [
        Self::Overview,
        Self::Network,
        Self::Permissions,
        Self::Services,
        Self::Storage,
        Self::Performance,
        Self::Console,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Filter {
    #[default]
    All,
    Release(Address),
    Page(Address, u64),
    Category(Category),
    Provider(Id),
    Item(Address),
    Identity(Id),
    Order(Id, Address),
    Collection(Id),
    Review(super::observe::View),
}

impl Filter {
    fn matches(self, event: &Event, measures: &Measurements) -> bool {
        let info = || measures.get(&event.attempt.unwrap_or(event.action));
        match self {
            Self::All => true,
            Self::Page(d, page) => info().is_some_and(|m| {
                (event.release == Some(d) && m.page == Some(page))
                    || m.recipient_page == Some((d, page))
            }),
            Self::Category(category) => category.includes(event),
            Self::Release(d) => {
                event.release == Some(d)
                    || info()
                        .and_then(|m| m.recipient_page)
                        .is_some_and(|(dest, _)| dest == d)
            }
            Self::Provider(id) => service(event.recipient).is_some_and(|(_, dest)| id == dest),
            Self::Item(id) => {
                event.scope == Scope::Item(id)
                    || info().is_some_and(|m| {
                        m.recent_notices
                            .iter()
                            .any(|(scope, ..)| *scope == Scope::Item(id))
                    })
            }
            Self::Order(desk, id) => {
                event.scope == Scope::Order(id)
                    && event.recipient == trust_network::activity::Recipient::SimulatedDesk(desk)
            }
            Self::Collection(id) => {
                event.scope == Scope::Collection(id)
                    || info()
                        .and_then(|m| m.assignment)
                        .is_some_and(|a| a.collection == id)
            }
            Self::Review(view) => view.includes(event),
            Self::Identity(id) => {
                event.subject == Some(id)
                    || network::receipt_issuer(event, measures) == Some(id)
                    || info().is_some_and(|m| [m.actor, m.signer].contains(&Some(id)))
            }
        }
    }

    fn label(self) -> String {
        match self {
            Self::All => "All activity".into(),
            Self::Page(d, page) => format!("Page {page} · release {d}"),
            Self::Category(category) => category.label().into(),
            Self::Release(d) => format!("Release {d}"),
            Self::Provider(id) => format!("Provider {id}"),
            Self::Item(id) => format!("Item {id}"),
            Self::Identity(id) => format!("Identity {id}"),
            Self::Order(desk, id) => format!("Order {id} · simulated desk {desk}"),
            Self::Collection(id) => format!("Collection {id}"),
            Self::Review(view) => view.title().into(),
        }
    }
}

#[derive(Clone)]
pub(super) enum Command {
    Row(String, Box<Command>),
    Full,
    Compact,
    Route(Route),
    Sort(Sort),
    SetLimits(Address, super::capacity::AppLimits),
    Offset(usize),
    Manage(super::managers::Command),
    Inventory(serde_json::Value),
    Object(Filter),
    Tick,
    Tab(Tab),
    Filter(Filter),
    Select(u64),
    Profile(String),
    Expand,
    Reverse,
    Follow,
    Refresh,
    Clear,
    Back,
    Close,
    Review(review::Action),
    Capture(Address, u64),
    StopCapture,
    Toggle(Address, pauses::Trigger),
}

fn selection_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone)]
struct Selection {
    query: String,
    route: Option<Route>,
    sort: Sort,
    offset: usize,
    id: u64,
    focus: Option<String>,
    tab: Tab,
    filter: Filter,
    sequence: Option<u64>,
    profile: Option<String>,
    expanded: bool,
    reverse: bool,
}

pub(super) struct BackgroundManager {
    state: Inspector,
    // Pages still behind the manager in the sidebar's recent-use order.
    pub(super) older_pages: Vec<u64>,
}

pub(super) struct Inspector {
    return_home: bool,
    inventory: Vec<(String, serde_json::Value)>,
    updates: Vec<(String, serde_json::Value)>,
    loaded: Option<Route>,
    // An app inspector follows foreground changes. Global activity and
    // independent service or resource reviews keep their chosen scope.
    attached_page: Option<u64>,
    current: Selection,
    history: Vec<Selection>,
    follow: bool,
    after: u64,
}

#[derive(Serialize)]
struct Button {
    label: String,
    id: usize,
}

#[derive(Serialize)]
struct Row {
    key: String,
    id: usize,
    cells: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    search: String,
}

#[derive(Serialize)]
pub(super) struct Frame {
    #[serde(skip_serializing_if = "Option::is_none")]
    preview_ms: Option<u64>,
    selection_id: u64,
    parent_id: Option<u64>,
    #[serde(skip)]
    focus: Option<String>,
    title: String,
    active: String,
    status: String,
    workspace: bool,
    live: bool,
    link: bool,
    section: &'static str,
    sections: Vec<Button>,
    destinations: Vec<Button>,
    tabs: Vec<Button>,
    tools: Vec<Button>,
    columns: Vec<&'static str>,
    rows: Vec<Row>,
    details: Vec<String>,
    selected: Option<String>,
    follow: bool,
    #[serde(skip)]
    pub(super) commands: Vec<Command>,
}

impl Frame {
    fn bind(&mut self, command: Command) -> usize {
        let id = self.commands.len();
        self.commands.push(command);
        id
    }

    fn tool(&mut self, label: &str, command: Command) {
        let id = self.bind(command);
        self.tools.push(Button {
            label: label.into(),
            id,
        });
    }

    fn row(&mut self, key: String, cells: Vec<String>, command: Command) {
        let id = self.bind(command);
        self.rows.push(Row {
            key,
            cells,
            id,
            search: String::new(),
        });
    }

    // Text terminals use the same actions, ordered alongside the rows.
    fn into_dialog(self, query: &str, width: usize) -> (String, Vec<String>, Vec<Command>, usize) {
        let mut lines = Vec::new();
        let mut bindings = Vec::new();
        let mut focus = 0;
        let section_count = self.sections.len();
        for (index, button) in self
            .sections
            .into_iter()
            .chain(self.destinations)
            .chain(self.tabs)
            .chain(self.tools)
            .enumerate()
        {
            if index >= section_count && button.label == self.active {
                focus = lines.len();
                lines.push(format!("[{}]", button.label));
            } else {
                lines.push(button.label);
            }
            bindings.push(self.commands[button.id].clone());
        }
        let mut title = format!(
            "{} · {}",
            if self.workspace {
                "System Manager"
            } else {
                "Inspect"
            },
            self.active
        );
        if !query.is_empty() {
            title.push_str(&format!(" · Find {query}"));
        }
        if self.workspace && self.title.starts_with("System Manager · ") {
            let scope = self.title.trim_start_matches("System Manager · ");
            if !scope.starts_with(&self.active) {
                title.push_str(&format!(" · {scope}"));
            }
        }
        let query = query.to_lowercase();
        if self.workspace
            && matches!(self.active.as_str(), "Installed" | "App limits")
            && !self.rows.is_empty()
        {
            focus = lines.len();
        }
        for row in self.rows {
            if !query.is_empty()
                && !row
                    .cells
                    .iter()
                    .chain(std::iter::once(&row.search))
                    .any(|value| value.to_lowercase().contains(&query))
            {
                continue;
            }
            if self.focus.as_ref() == Some(&row.key) {
                focus = lines.len();
            }
            // Keep result and operation within reach on a narrow terminal.
            let line = match row.cells.as_slice() {
                [
                    id,
                    caller,
                    op,
                    dest,
                    sent,
                    received,
                    elapsed,
                    direction,
                    result,
                ] if self.columns.first() == Some(&"Action") => format!(
                    "{id} {op} {result}  {caller}  {direction} {dest}  {sent} / {received}  {elapsed}"
                ),
                [app, workers, cpu, playback, policy] if self.active == "App limits" => format!(
                    "{app}  Workers {workers}  CPU {cpu}/100 ms  Background {playback}  {policy}"
                ),
                [setting, value, effective] if self.active == "App limits" => {
                    format!("{setting} · {value} · {effective}")
                }
                [app, status, cpu, memory, disk] if self.live && self.active != "Overview" => {
                    if cpu.is_empty() {
                        format!("{app} · {status}  RSS {memory}")
                    } else {
                        format!("{app} · {status}  CPU {cpu}%  RSS {memory}  Disk {disk}")
                    }
                }
                cells => cells.join("  "),
            };
            for part in super::console::guest_rows(&line, width) {
                lines.push(part);
                bindings.push(Command::Row(
                    row.key.clone(),
                    Box::new(self.commands[row.id].clone()),
                ));
            }
        }
        let info = [self.title, self.status].into_iter().chain(self.details);
        if self.selected.is_some() && self.focus.is_none() {
            focus = lines.len();
        }
        lines.extend(info.flat_map(|line| super::console::guest_rows(&line, width.min(56))));
        (title, lines, bindings, focus)
    }
}

impl Desktop {
    pub(super) fn can_inspect(&self) -> bool {
        self.overlay.is_none()
            && self.networks.focus.is_none()
            && self.imported.is_none()
            && self.file_request.is_none()
    }

    pub(super) fn inspect_current(&mut self) {
        let filter = self
            .page
            .guest
            .as_ref()
            .map(|g| Filter::Release(g.pin.release_digest()))
            .unwrap_or_default();
        self.open_inspector(Tab::Network, filter);
    }

    pub(super) fn open_inspector(&mut self, tab: Tab, filter: Filter) {
        self.stop_preview();
        self.navigating = false;
        let mut inspector = Inspector::new(tab, filter);
        if matches!(filter, Filter::Release(_)) {
            inspector.attached_page = Some(self.page.instance);
        }
        self.inspector = Some(inspector);
        self.prepare_view();
        self.show_inspector();
    }

    pub(super) fn sync_inspector_page(&mut self) {
        if let Some(manager) = &mut self.background_manager {
            manager.older_pages.retain(|id| *id != self.page.instance);
        }
        if let Some(state) = &mut self.inspector
            && state
                .attached_page
                .is_some_and(|page| page != self.page.instance)
            && let Some(guest) = &self.page.guest
        {
            // A new root also retires the previous app's query, details and
            // Back stack. Navigating to a filter would keep the old event.
            let filter = match state.current.filter {
                Filter::All => Filter::All,
                _ => Filter::Release(guest.pin.release_digest()),
            };
            *state = Inspector::new(state.current.tab, filter);
            state.attached_page = Some(self.page.instance);
        }
    }

    pub(super) fn search_inspector(&mut self, event: super::Event) {
        let Some(state) = &mut self.inspector else {
            return;
        };
        if state.current.link()
            && let super::Event::Text(ref uri) = event
            && uri.len() <= 4000
            && uri
                .parse::<trust_network::resources::address::ResourceAddress>()
                .is_ok()
        {
            self.overlay = None;
            self.open_release_link(uri);
            return;
        }
        let query = &mut state.current.query;
        match event {
            super::Event::Clear => query.clear(),
            super::Event::Erase => {
                query.pop();
            }
            super::Event::Text(text)
                if !text.contains(char::is_control) && query.len() + text.len() <= 256 =>
            {
                query.push_str(&text)
            }
            _ => (),
        }
        self.overlay = None;
        self.show_inspector();
    }

    pub(super) fn refresh_inspector_dialog(&mut self, resized: bool) -> bool {
        if !self.inspector_dialog_open()
            || !self
                .inspector
                .as_ref()
                .is_some_and(|s| resized || s.current.live())
        {
            return false;
        }
        let Some(super::Overlay::Dialog(dialog)) = self.overlay.take() else {
            unreachable!()
        };
        let previous = dialog.focus;
        let key = dialog.inspector_key();
        self.refresh_capacity();
        self.show_inspector();
        if let Some(super::Overlay::Dialog(d)) = &mut self.overlay {
            d.restore_inspector_focus(previous, key);
        }
        true
    }

    pub(super) fn show_inspector(&mut self) {
        if !self.graphical
            && let Some(frame) = self.inspector_frame()
        {
            let width =
                super::console::dimensions().map_or(132, |(w, _)| w.saturating_sub(6).max(26));
            let query = &self.inspector.as_ref().unwrap().current.query;
            let (title, rows, actions, focus) = frame.into_dialog(query, width);
            self.inspector_dialog(title, rows, actions, focus);
        }
    }

    pub(super) fn inspect_command(&mut self, command: Command) {
        let Some(state) = self.inspector.as_mut() else {
            return;
        };
        match command {
            Command::Row(key, action) => {
                state.current.focus = Some(key);
                return self.inspect_command(*action);
            }
            Command::SetLimits(id, value) => {
                if let Some(Route::EditLimits(selected, field)) = state.current.route
                    && selected == id
                {
                    self.capacity.set_app_limits(id, value);
                    if field.is_some() {
                        return self.inspect_command(Command::Back);
                    }
                }
            }
            Command::Compact => return self.compact_inspector(),
            Command::Manage(command) => {
                use super::managers::Command::*;
                if matches!(command, JobStatus) {
                    self.inspector = None;
                }
                self.manager_command(command);
                self.show_inspector();
                return;
            }
            Command::Inventory(row) => return self.select_application(row),
            Command::Review(action) => return self.permission_selection(action),
            Command::Capture(release, page) => self.start_preview(release, page),
            Command::StopCapture => self.stop_preview(),
            Command::Toggle(release, trigger) => self.toggle_pause(release, trigger),
            Command::Refresh => {
                state.loaded = None;
                self.refresh_capacity();
                self.reconcile_storage();
            }
            Command::Tick => {
                self.refresh_capacity();
                self.show_inspector();
                return;
            }
            _ if !state.navigate(command.clone(), self.library.capture.as_ref()) => {
                if self.graphical {
                    self.stop_preview();
                }
                self.navigating =
                    self.inspector.as_ref().is_some_and(|s| s.return_home) && self.nav.is_some();
                self.inspector = None;
                return;
            }
            _ => (),
        }
        self.prepare_view();
        self.show_inspector();
    }

    pub(super) fn inspector_frame(&self) -> Option<Frame> {
        let state = self.inspector.as_ref().filter(|_| self.can_inspect())?;
        if state.current.live() {
            self.sample_resources();
        }
        Some(state.render(
            Some(self),
            self.library.capture.as_ref(),
            self.library.activity_context(),
            self.labels(),
        ))
    }
}

impl Inspector {
    fn new(tab: Tab, filter: Filter) -> Self {
        Inspector {
            return_home: false,
            inventory: vec![],
            updates: vec![],
            loaded: None,
            attached_page: None,
            current: Selection {
                query: String::new(),
                route: None,
                sort: Sort::default(),
                offset: 0,
                id: selection_id(),
                focus: None,
                tab,
                filter,
                sequence: None,
                profile: None,
                expanded: true,
                reverse: false,
            },
            history: vec![],
            follow: true,
            after: 0,
        }
    }
    fn navigate(
        &mut self,
        command: Command,
        capture: Option<&trust_network::activity::Capture>,
    ) -> bool {
        let state = self;
        let mut previous = state.current.clone();
        let current = &mut state.current;
        let mut push = false;
        match command {
            Command::Full => {
                // Promotion preserves the exact selection, query and Back stack.
                state.attached_page = None;
                for entry in state
                    .history
                    .iter_mut()
                    .chain(std::iter::once(&mut *current))
                {
                    entry.route = Some(Route::Inspect);
                }
            }
            Command::Route(route) => {
                if current.route != Some(route) || current.filter != Filter::All {
                    *current = route.selection();
                    state.follow = true;
                    push = true;
                }
            }
            Command::Object(filter) => {
                previous.focus.get_or_insert_with(|| filter.label());
                current.route = Some(Route::Inspect);
                current.tab = Tab::Overview;
                current.sequence = None;
                current.filter = filter;
                current.profile = None;
                push = true;
            }
            Command::Offset(offset) => {
                current.offset = offset;
                push = true;
            }
            Command::Sort(sort) => {
                current.reverse = current.sort == sort && !current.reverse;
                current.sort = sort;
                current.offset = 0;
            }
            Command::Row(..)
            | Command::SetLimits(..)
            | Command::Tick
            | Command::Compact
            | Command::Manage(_)
            | Command::Inventory(_) => {}
            Command::Tab(tab) => {
                if tab != current.tab {
                    current.tab = tab;
                    current.profile = None;
                    push = true;
                }
            }
            Command::Filter(filter) => {
                if current.route.is_some() {
                    current.route = Some(if filter == Filter::All {
                        Route::Activity
                    } else {
                        Route::Inspect
                    });
                }
                current.tab = Tab::Network;
                current.filter = filter;
                current.profile = None;
                push = true;
            }
            Command::Select(sequence) => {
                if matches!(
                    current.route,
                    Some(Route::Network(_) | Route::Trust | Route::Activity | Route::Events(_))
                ) {
                    current.route = Some(Route::Inspect);
                    current.tab = Tab::Network;
                }
                if current.tab == Tab::Services {
                    current.tab = Tab::Network;
                }
                previous.focus.get_or_insert_with(|| sequence.to_string());
                current.sequence = Some(sequence);
                current.profile = None;
                state.follow = false;
                push = true;
            }
            Command::Profile(name) => {
                if current.route.is_some() {
                    current.route = Some(Route::Inspect);
                }
                previous.focus.get_or_insert_with(|| name.clone());
                current.tab = Tab::Services;
                current.profile = Some(name);
                push = true;
            }
            Command::Reverse => current.reverse = !current.reverse,
            Command::Expand => current.expanded = !current.expanded,
            Command::Follow => state.follow = !state.follow,
            Command::Refresh => {}
            Command::Clear => {
                // A display watermark leaves the participant's history and audit intact.
                if let Some(e) = capture.and_then(|c| c.snapshot().events.pop()) {
                    state.after = e.sequence;
                }
                current.sequence = None;
                state.history.clear();
            }
            Command::Back if !state.history.is_empty() => *current = state.history.pop().unwrap(),
            Command::Back | Command::Close => {
                return false;
            }
            Command::StopCapture => {
                if let Some(c) = capture {
                    c.stop_note_capture();
                }
            }
            Command::Toggle(..) | Command::Capture(..) | Command::Review(_) => {}
        }
        if push {
            if state.history.len() == 32 {
                state.history.remove(0);
            }
            if current.filter != previous.filter {
                current.query.clear();
            }
            state.current.id = selection_id();
            state.current.focus = None;
            state.history.push(previous);
        }
        true
    }

    fn render(
        &self,
        desk: Option<&Desktop>,
        capture: Option<&trust_network::activity::Capture>,
        context: (Option<Id>, Option<Id>),
        (network, persona): (&str, &str),
    ) -> Frame {
        let state = self;
        let current = &state.current;
        let mut frame = Frame {
            workspace: current.route.is_some(),
            live: current.live() && desk.is_some(),
            link: current.link(),
            section: "",
            sections: vec![],
            destinations: vec![],
            preview_ms: None,
            selection_id: current.id,
            parent_id: state.history.last().map(|s| s.id),
            focus: current.focus.clone(),
            title: format!("{} · {persona} / {network}", current.filter.label()),
            status: "Session recording is off".into(),
            tabs: vec![],
            tools: vec![],
            active: format!("{:?}", current.tab),
            columns: vec![],
            rows: vec![],
            details: vec![],
            commands: vec![],
            selected: current.sequence.map(|seq| seq.to_string()),
            follow: state.follow,
        };
        if let Some(route) = current.route
            && let Some(desk) = desk
        {
            frame.workspace_header(route, current, desk);
        } else if desk.is_some() {
            frame.tool("Open in System Manager", Command::Full);
        }
        for tab in Tab::ALL {
            if current
                .route
                .is_some_and(|route| !matches!(route, Route::Inspect))
                && desk.is_some()
            {
                break;
            }
            if desk.is_none() && !matches!(tab, Tab::Network | Tab::Permissions | Tab::Services) {
                continue;
            }
            let id = frame.bind(Command::Tab(tab));
            frame.tabs.push(Button {
                label: format!("{tab:?}"),
                id,
            });
        }
        if !state.history.is_empty() {
            frame.tool("Back", Command::Back);
        }
        frame.tool("Close", Command::Close);
        frame.tool("Refresh", Command::Refresh);
        if current.filter != Filter::All && current.route.is_none() {
            frame.tool("All activity", Command::Filter(Filter::All));
        }
        let (mut snapshot, mut measures) = capture.map(|c| c.inspect()).unwrap_or_default();
        if capture.is_some() {
            frame.status = format!(
                "Partial session · {} dropped · {} gaps",
                snapshot.truncated, snapshot.gaps
            );
        }

        snapshot.events.retain(|e| {
            e.source == Source::Desktop
                && (e.network, e.subject) == context
                && e.sequence > state.after
        });
        measures.retain(|seq, _| {
            snapshot
                .events
                .binary_search_by_key(seq, |e| e.sequence)
                .is_ok()
        });
        if state.after > 0 {
            frame.status.push_str(" · earlier rows hidden");
        }
        if let Some(desk) = desk
            && let Some(route) = current.route
            && frame.workspace_body(state, desk, route, &snapshot.events, &measures)
        {
            return frame;
        }
        if current.tab == Tab::Network && capture.is_some() {
            let mut history = trust_network::activity::Review::default();
            if history.import(&snapshot).is_ok() {
                let totals = history.totals(|e| current.filter.matches(e, &measures));
                frame.status.push_str(&format!(
                    " · {} attempts · {} sends · {} accepted revisions",
                    totals.attempts, totals.sent, totals.accepted
                ));
                if totals.simulated_orders > 0 {
                    frame.details.push(format!(
                        "Simulated desk · {} verified decisions · {} credits",
                        totals.simulated_orders, totals.simulated_credits
                    ));
                }
            }
        }
        let selected = current
            .sequence
            .and_then(|seq| snapshot.events.iter().find(|e| e.sequence == seq));
        if current.sequence.is_some() && selected.is_none() {
            frame
                .details
                .push("Selection expired. Choose another event.".into());
        }
        match current.tab {
            Tab::Network | Tab::Permissions | Tab::Console => {
                if current.tab == Tab::Permissions
                    && let Some(desk) = desk
                {
                    use review::Action::*;
                    for action in [Rules, Activity(super::observe::View::Sessions)] {
                        frame.tool(action.label(), Command::Review(action));
                    }
                    frame.tool(
                        Trust.label(),
                        if current.route.is_some() {
                            Command::Route(Route::Trust)
                        } else {
                            Command::Review(Trust)
                        },
                    );
                    if desk.last_permission.is_some() {
                        frame.tool("Last text request", Command::Review(LastRequest));
                    }
                    if let Some(request) =
                        selected.and_then(|event| desk.permission_request(event, &snapshot))
                    {
                        frame
                            .details
                            .extend(request.inspector_rows(desk, &snapshot));
                    }
                    frame.pause_tools(desk, current.filter);
                    if current.filter == Filter::All {
                        frame.temporary_approvals(desk);
                    }
                }
                if current.tab == Tab::Console
                    && let Some(desk) = desk
                {
                    frame.diagnostics(desk, current, &snapshot.events, &measures);
                }
                frame.timeline(current, &snapshot.events, &measures);
            }
            Tab::Services => frame.services(desk, current, selected, &snapshot.events, &measures),
            Tab::Storage | Tab::Overview | Tab::Performance => {
                let Some(desk) = desk else { return frame };

                frame.accounting(desk, current, &snapshot.events, &measures);
            }
        }
        if let Some(e) = selected {
            let action = snapshot
                .events
                .iter()
                .filter(|entry| entry.action == e.action);
            if let Some(start) = action.clone().find(|entry| entry.sequence == e.action) {
                frame
                    .details
                    .push(format!("Action #{} · {:?}", start.action, start.operation));
            }
            for related in action.filter(|entry| {
                entry.sequence != e.sequence
                    && (entry.attempt == e.attempt && e.attempt.is_some()
                        || matches!(
                            entry.detail,
                            trust_network::activity::Detail::Permission { .. }
                        ))
            }) {
                frame
                    .details
                    .push(format!("  {}", super::observe::describe(related)));
            }
            frame.links(e, &snapshot.events, &measures);
            frame.details.extend(evidence::details(e));
            frame.measurement(e, &measures);
            frame.provenance(e, &snapshot.events, &measures);
        }
        if current.route.is_none()
            && let Some(capture) = capture
        {
            frame.preview(desk, capture, current, selected);
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::{Home, Overlay};
    use trust_network::activity::{Capture, Guest, Operation, Recipient, Rule};

    #[test]
    fn selecting_a_call_keeps_the_original_event_through_sort_and_expiry() {
        let mut desk = Desktop::new(Home::Failed);
        desk.graphical = true;
        let capture = Capture::new(Source::Desktop, 5);
        desk.library.capture = Some(capture.clone());
        let ids = Id::from_bytes([7; 16]);
        let editor = Address::of(b"editor");
        let trace = capture
            .action_for_release(
                Some(Guest::Notes),
                Some(editor),
                Operation::Save,
                None,
                None,
            )
            .with_page(8);
        trace.permission(Operation::ReviseText, Scope::Session, Rule::Once, true);
        trace.attempt(
            Operation::Submit,
            Recipient::Ids(ids),
            Scope::Item(Address::of(b"letter")),
        );
        // The same provider in a different persona is outside the review.
        capture.action(Some(Guest::Reader), Operation::Refresh, None, Some(ids));
        desk.open_inspector(Tab::Network, Filter::Release(editor));
        let frame = desk.inspector_frame().unwrap();
        assert_eq!(frame.rows.len(), 3);
        let submit = frame.commands[frame.rows[2].id].clone();
        desk.inspect_command(submit);
        desk.inspect_command(Command::Tab(Tab::Permissions));
        desk.inspect_command(Command::Reverse);
        desk.inspect_command(Command::Filter(Filter::Provider(ids)));
        let view = desk.inspector_frame().unwrap();
        assert_eq!(view.selected.as_deref(), Some("3"));
        assert!(view.details.join(" ").contains("Initiating page 8"));
        assert!(view.rows.iter().any(|row| row.cells[2] == "ReviseText"));
        desk.inspect_command(Command::Back);
        assert_eq!(desk.inspector_frame().unwrap().active, "Permissions");
        for _ in 0..5 {
            capture.action(Some(Guest::Files), Operation::Cache, None, None);
        }
        let expired = desk.inspector_frame().unwrap();
        assert!(expired.details.join(" ").contains("expired"));
        assert!(expired.tools.iter().all(|b| b.label != "Same provider"));
        assert!(expired.rows.is_empty());
        desk.switch(1, 0);
        assert!(desk.inspector_frame().is_none());
    }

    #[test]
    fn promotion_and_back_keep_the_selected_event_until_expiry() {
        let mut desk = Desktop::new(Home::None);
        desk.graphical = true;
        let capture = Capture::new(Source::Desktop, 3);
        desk.library.capture = Some(capture.clone());
        let trace = capture.action(Some(Guest::Notes), Operation::Save, None, None);
        trace.permission(
            Operation::ReviseText,
            Scope::Session,
            Rule::BlockOperation,
            false,
        );
        let previous = desk.page.instance;
        desk.inspect_current();
        desk.inspect_command(Command::Select(2));
        desk.inspect_command(Command::Full);
        desk.inspect_command(Command::Route(Route::Running));
        desk.inspect_command(Command::Back);
        let frame = desk.inspector_frame().unwrap();
        assert!(frame.workspace);
        assert_eq!(frame.selected.as_deref(), Some("2"));
        assert!(frame.details.join(" ").contains("BlockOperation"));
        for _ in 0..4 {
            capture.action(None, Operation::Read, None, None);
        }
        assert!(
            desk.inspector_frame()
                .unwrap()
                .details
                .join(" ")
                .contains("expired")
        );
        desk.inspect_command(Command::Close);
        assert_eq!(desk.page.instance, previous);
        assert!(desk.inspector.is_none());
    }

    #[test]
    fn signer_and_delivered_notice_filters_use_attempt_metadata() {
        let capture = Capture::new(Source::Desktop, 12);
        let signer = Id::from_bytes([7; 16]);
        let item = Address::of(b"topic");
        let trace = capture.action(None, Operation::Follow, None, None);
        trace.attempt(Operation::Poll, Recipient::Ids(signer), Scope::Session);
        let (snapshot, mut measures) = capture.inspect();
        let attempt = &snapshot.events[1];
        assert!(!Filter::Identity(signer).matches(attempt, &measures));
        let info = measures.get_mut(&attempt.sequence).unwrap();
        info.signer = Some(signer);
        info.recent_notices
            .push_back((Scope::Item(item), 2, std::time::Duration::ZERO));
        assert!(Filter::Identity(signer).matches(attempt, &measures));
        assert!(Filter::Item(item).matches(attempt, &measures));
        assert!(!Filter::Item(item).matches(&snapshot.events[0], &measures));
    }

    #[test]
    fn opening_and_clearing_a_view_never_changes_recording_or_an_approval() {
        let mut desk = Desktop::new(Home::None);
        desk.graphical = true;
        let capture = desk.library.capture.clone().unwrap();
        capture.action(None, Operation::List, None, None);
        desk.handle(super::super::Event::Inspect);
        desk.inspect_command(Command::Clear);
        assert_eq!(capture.snapshot().events.len(), 1);
        assert!(desk.inspector_frame().unwrap().rows.is_empty());
        capture.action(None, Operation::Save, None, None);
        assert_eq!(desk.inspector_frame().unwrap().rows.len(), 1);
        desk.overlay = Some(Overlay::Overview {
            instance: desk.page.instance,
        });
        assert!(!desk.can_inspect());
        assert!(desk.inspector_frame().is_none());
        desk.overlay = None;
        desk.library.capture = None;
        assert!(desk.inspector_frame().unwrap().status.contains("off"));
    }
}
