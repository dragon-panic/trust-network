//! The host owns the stack, keyboard focus and the exclusive settings/approval surface.
mod activity;
mod authority;
mod capacity;
mod channels;
mod commerce;
mod console;
mod dispatch;
mod distribution;
mod files;
mod images;
mod inspect;
mod inspector;
mod installed;
pub mod language;
mod library;
pub mod management;
mod managers;
mod measurements;
mod networks;
mod observe;
mod permissions;
mod playground;
mod policy;
mod publications;
pub mod publisher;
pub mod releases;
mod review;
mod rules;
pub use rules::manage;
mod sandbox;
mod sidebar;
use sidebar::App;
mod theme;
mod work;
use app_runtime::admission::{Inventory, Kind};
pub use console::{A2UI_USAGE, USAGE, run};
use library::{Library, Operation, Revision};
use policy::{Pin, Profile};
use sandbox::{Control, Effect, Input, Outcome, Sandbox, Shortcut};

use std::{collections::HashMap, path::PathBuf};

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
enum Home {
    Demo(String),
    Installed(Pin),
    Failed,
    None,
}

impl Home {
    fn name(&self) -> &str {
        match self {
            Home::Demo(name) => name,
            Home::Installed(pin) => &pin.app,
            _ => "Host navigation",
        }
    }

    fn choices(dir: Option<&std::path::Path>) -> Vec<Self> {
        match dir {
            Some(dir) => sandbox::discover(dir)
                .into_iter()
                .filter(|app| app.kind == Kind::Home)
                .map(|app| Self::Installed(app.pin))
                .collect(),
            None => ["Sidebar", "Shortcuts"]
                .into_iter()
                .map(|n| Self::Demo(n.into()))
                .collect(),
        }
    }

    fn initial(dir: Option<&std::path::Path>, name: Option<&str>) -> Self {
        if name == Some("none") {
            return Self::None;
        }
        if name == Some("failed") {
            return Self::Failed;
        }
        let choices = Self::choices(dir);
        if let Some(name) = name {
            return choices
                .into_iter()
                .find(|h| h.name().eq_ignore_ascii_case(name))
                .unwrap_or(Self::Failed);
        }
        // A missing preferred Home must leave recovery visible.
        if dir.is_some() {
            let Ok(inventory) = Inventory::installed() else {
                return Self::Failed;
            };
            let Some(first) = inventory.0.iter().find(|a| a.kind == Kind::Home) else {
                return Self::None;
            };
            return choices
                .into_iter()
                .find(|h| h.name() == first.app)
                .unwrap_or(Self::Failed);
        }
        choices.into_iter().next().unwrap_or(Self::None)
    }
}

const PLACES: [&str; 4] = ["Personal", "Networks", "Jazz Club", "Workshop"];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PageKind {
    Host,
    Navigation,
    Installed,
    Resources,
    Applications,
    Services,
    People,
    Publications,
    Access,
    Membership,
    Activity,
    Permissions,
    Organize,
    Viewer,
}

const SECTIONS: [PageKind; 7] = [
    PageKind::Resources,
    PageKind::Applications,
    PageKind::Services,
    PageKind::People,
    PageKind::Publications,
    PageKind::Access,
    PageKind::Activity,
];
const PERSONAS: [&str; 2] = ["Dragon", "Nightingale"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
struct Context {
    place: usize,
    persona: usize,
}

impl Context {
    fn section(self, index: usize) -> PageKind {
        if SECTIONS[index] == PageKind::Access && self.place >= 2 {
            PageKind::Membership
        } else {
            SECTIONS[index]
        }
    }
}

enum Event {
    Host,
    Inspect,
    InspectChoose(inspector::Command),
    System(inspector::Route),
    ApplicationLink(String),
    Networks,
    SelectNetwork(usize),
    SwitchPage(managers::RunningTarget),
    ReviewClose(managers::RunningTarget),
    Organize,
    Navigation,
    Next,
    Previous,
    Enter,
    Back,
    Answer(bool),
    Rule(rules::Answer),
    Quit,
    Text(String),
    Erase,
    Clear,
    Copy(Option<u32>),
    PasteAddress,
    PasteInto(u32),
    Scroll(bool),
    InspectorFocus(usize),
    Language(Option<String>),
    RemoveTranslation,
    Theme(console::ThemeAction),
    SelectRow(usize),
    Change(u32, String),
    Activate(u32),
    FrameButton(u64, u64, u32),
    #[cfg(feature = "test-interrupt")]
    Exchange(Box<console::exchange::Activation>),
    OpenWith,
    Playback(activity::Transport),
    Wait,
    Provider(String),
    Redraw,
    Invalid,
}

impl Event {
    // Terminal keystrokes and whole-field edits have the same meaning on
    // imported and signed forms. Their destinations remain separate.
    fn edit(&self, focus: Option<&Control>) -> Result<Option<(u32, String)>, &'static str> {
        match (self, focus) {
            (Self::Change(id, text), _) => Ok(Some((*id, text.clone()))),
            (Self::Text(text), Some(Control::TextField(_))) if text.contains('\n') => {
                Err("Use a single line for this field")
            }
            (Self::Enter, Some(Control::Multiline(f))) => {
                Ok(Some((f.id, format!("{}\n", f.value))))
            }
            (
                Self::Text(_) | Self::Erase | Self::Clear,
                Some(Control::TextField(f) | Control::Multiline(f)),
            ) => {
                let mut value = f.value.clone();
                if let Self::Text(text) = self {
                    value.push_str(text);
                } else if matches!(self, Self::Clear) {
                    value.clear();
                } else {
                    console::erase_grapheme(&mut value);
                }
                Ok(Some((f.id, value)))
            }
            _ => Ok(None),
        }
    }
}

struct Page {
    suspended: bool,
    kind: PageKind,
    release: String,
    launches: Vec<App>,
    application_rows: Vec<(sandbox::Item, management::controls::Selection)>,
    permissions: Option<review::Section>,
    rendering: console::Rendering,
    instance: u64,
    context: Context,
    rows: Vec<String>,
    focus: usize,
    guest: Option<Sandbox>,
    files: Option<Box<files::Desk>>,
    publications: publications::Session,
    channel: channels::Session,
    image: Option<Box<images::Selection>>,
    invocation: Option<dispatch::Invocation>,
    text_revision: Option<Revision>,
}

impl PageKind {
    fn title(self) -> &'static str {
        match self {
            Self::Host => "Host",
            Self::Resources => "Resources",
            Self::Applications => "Applications",
            Self::Services => "Services",
            Self::People => "People",
            Self::Publications => "Publications",
            Self::Access => "Access",
            Self::Membership => "Membership",
            Self::Activity => "Activity",
            Self::Permissions => "Permissions",
            Self::Organize => "Organize sidebar",
            Self::Viewer => "Viewer",
            Self::Navigation => "Navigation",
            Self::Installed => "Application",
        }
    }
}

impl Page {
    fn shortcut(&self) -> Option<App> {
        match self.kind {
            PageKind::Applications => Some(App::Applications),
            PageKind::Resources => Some(App::Resources),
            PageKind::Permissions => Some(App::Permissions),
            _ => self.guest.as_ref().map(|g| App::Installed(g.pin.clone())),
        }
    }

    fn move_by(&mut self, forward: bool) {
        for _ in 0..self.rows.len() {
            self.focus = cycle(self.focus, self.rows.len(), forward);
            if self
                .guest
                .as_ref()
                .is_none_or(|g| g.controls()[self.focus].id().is_some())
            {
                break;
            }
        }
    }

    fn refresh(&mut self) {
        let Some(g) = &self.guest else { return };
        self.rows = g.controls().iter().map(sandbox::display).collect();
        if g.controls().get(self.focus).and_then(Control::id).is_none() {
            self.focus = g
                .controls()
                .iter()
                .position(|c| c.id().is_some())
                .unwrap_or(0);
        }
    }

    // The sample Sidebar appends a simulation-only overview after its
    // shortcuts. Keep the signed controls and their focus indices aligned.
    fn refresh_navigation(&mut self, playground: bool) {
        self.refresh();
        if playground && let Some(guest) = &self.guest {
            let end = guest.controls().iter().rposition(|c| {
                guest.bindings().iter().any(|binding| {
                    matches!(
                        binding, app_runtime::Binding::Navigate((id, _)) if c.id() == Some(*id)
                    )
                })
            });
            self.rows.truncate(end.map_or(0, |i| i + 1));
            self.focus = self.focus.min(self.rows.len().saturating_sub(1));
        }
    }

    fn resolve(&self, item: &sandbox::Item) -> Option<&Revision> {
        self.guest.as_ref()?.resolve(item)
    }

    fn lost(&self) -> bool {
        self.guest.as_ref().is_some_and(|g| !g.live())
    }
}

fn cycle(current: usize, len: usize, forward: bool) -> usize {
    if len == 0 {
        return 0;
    }
    (current + if forward { 1 } else { len - 1 }) % len
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Menu {
    Host,
    Budget,
    Persona,
    Home,
}

impl Menu {
    fn rows(self, desk: &Desktop) -> Vec<String> {
        let entries = match self {
            Self::Host => {
                let mut entries = vec![
                    "Persona",
                    "Default applications",
                    "Permissions",
                    "Stop Home",
                    "Switch Home",
                    "Navigation",
                    "Stop page · unsaved changes may be lost",
                    "Reconcile save",
                ];
                if desk
                    .library
                    .work
                    .as_ref()
                    .is_some_and(|w| w.notes.is_some())
                {
                    entries.push("Review competing saves");
                }
                entries.push("Inspect");
                entries.push("All activity");
                entries.push("App limits");
                if desk.library.work.is_some() {
                    entries.push("Manage applications");
                }
                entries.push("Network connection");
                entries.push("System Manager");
                entries.push("Desktop budget");
                entries.push("Exit");
                entries
            }
            Self::Persona => PERSONAS.to_vec(),
            Self::Budget => return desk.budget_rows(),
            Self::Home => desk
                .homes
                .iter()
                .map(Home::name)
                .chain(["No Home"])
                .collect(),
        };
        entries.into_iter().map(str::to_owned).collect()
    }

    fn title(self) -> &'static str {
        match self {
            Self::Host => "Host settings",
            Self::Budget => "Desktop budget · all apps",
            Self::Persona => "Choose persona",
            Self::Home => "Choose Home",
        }
    }
}

enum Overlay {
    Dialog(Box<dispatch::Dialog>),
    Menu(Menu, usize),
    Overview { instance: u64 },
}

struct Desktop {
    inspector: Option<inspector::Inspector>,
    background_manager: Option<inspector::BackgroundManager>,
    progress: inspector::Display,
    breakpoints: inspector::Breakpoints,
    capacity: capacity::Capacity,
    context: Context,
    personas: [usize; 4],
    next_id: u64,
    next_invocation: u64,
    profile: Profile,
    themes: theme::Preferences,
    languages: language::Languages,
    graphical: bool,
    playground: bool,
    permission_log: std::collections::VecDeque<String>,
    library: Library,
    activity: activity::Activity,
    text: bool,
    last_permission: Option<authority::Request>,
    earlier_permissions: std::collections::VecDeque<authority::Request>,
    packages: Option<PathBuf>,
    shortcuts: Vec<App>,
    networks: networks::Networks,
    drafts: HashMap<(Context, Pin, Option<Revision>), Vec<u8>>,
    homes: Vec<Home>,
    home: Home,
    nav: Option<Page>,
    navigating: bool,
    collapsed: bool,
    page: Page,
    history: Vec<Page>,
    overlay: Option<Overlay>,
    notice: &'static str,
    scroll: isize,
    imported: Option<Box<console::Imported>>,
    #[cfg(feature = "test-interrupt")]
    exchange: bool,
    import: Option<PathBuf>,
    export: Option<PathBuf>,
    channel_attachment: Option<channels::Photo>,
    file_request: Option<(u64, app_runtime::files::FileRequest)>,
}

impl Desktop {
    fn new(home: Home) -> Self {
        Self::installed(
            home,
            None,
            None,
            networks::Networks::default(),
            activity::Activity::default(),
            false,
            1,
        )
    }

    fn installed(
        home: Home,
        packages: Option<PathBuf>,
        work: Option<work::Work>,
        networks: networks::Networks,
        activity: activity::Activity,
        playground: bool,
        next_id: u64,
    ) -> Self {
        let online = work.as_ref().is_some_and(|w| w.notes.is_some());
        let mut desk = Self {
            inspector: None,
            background_manager: None,
            progress: Default::default(),
            breakpoints: Default::default(),
            capacity: Default::default(),
            context: Context::default(),
            personas: [0; 4],
            next_id,
            networks,
            next_invocation: 1 << 32,
            profile: Profile::default(),
            themes: theme::Preferences::default(),
            languages: language::Languages::default(),
            graphical: false,
            playground,
            permission_log: Default::default(),
            library: Library::open(work),
            shortcuts: Vec::new(),
            activity,
            text: online,
            last_permission: None,
            earlier_permissions: Default::default(),
            packages,
            drafts: HashMap::new(),
            home: Home::None,
            homes: vec![],
            nav: None,
            navigating: false,
            collapsed: false,
            page: Page {
                kind: PageKind::Host,
                release: "Host".into(),
                launches: vec![],
                application_rows: vec![],
                suspended: false,
                permissions: None,
                rendering: Default::default(),
                instance: 0,
                context: Context::default(),
                rows: vec![],
                focus: 0,
                guest: None,
                files: None,
                publications: Default::default(),
                channel: Default::default(),
                image: None,
                invocation: None,
                text_revision: None,
            },
            history: vec![],
            overlay: None,
            notice: "",
            scroll: 0,
            imported: None,
            #[cfg(feature = "test-interrupt")]
            exchange: false,
            import: None,
            export: None,
            channel_attachment: None,
            file_request: None,
        };
        desk.refresh_networks();
        desk.shortcuts = desk.load_sidebar();
        desk.start_home(home);
        desk
    }

    fn build(&mut self, kind: PageKind, rows: Vec<String>) -> Page {
        let instance = self.next_id;
        self.next_id += 1;
        Page {
            kind,
            release: kind.title().into(),
            launches: vec![],
            application_rows: vec![],
            suspended: false,
            permissions: None,
            rendering: Default::default(),
            instance,
            context: self.context,
            rows,
            focus: 0,
            guest: None,
            files: None,
            publications: Default::default(),
            channel: Default::default(),
            image: None,
            invocation: None,
            text_revision: None,
        }
    }

    fn labels(&self) -> (&str, &str) {
        if let Some(w) = &self.library.work {
            (networks::label(&w.place), &w.subject)
        } else {
            (PLACES[self.context.place], PERSONAS[self.context.persona])
        }
    }

    fn draft(&self, pin: &Pin, input: Option<&Revision>) -> anyhow::Result<Vec<u8>> {
        if let Some(work) = &self.library.work {
            return work.load(pin, input);
        }
        Ok(self
            .drafts
            .get(&(self.context, pin.clone(), input.cloned()))
            .cloned()
            .unwrap_or_default())
    }

    fn shortcut_count(&self) -> usize {
        if self.library.work.is_some() {
            self.shortcuts.len()
        } else {
            PLACES.len() + SECTIONS.len()
        }
    }

    fn features(&self) -> Vec<&'static str> {
        let mut enabled = vec!["navigation"];
        if let Some(work) = &self.library.work {
            enabled.extend(["images", "recipes", "prices", "applications"]);
            if work.files.is_some() {
                enabled.extend(["files", "organize", "intents"]);
            }
            if work.files.as_ref().is_some_and(|f| f.signer.is_some()) {
                enabled.push("reading");
            }
            if work.notes.is_some() {
                enabled.extend(["text", "library", "editions", "orders"]);
            }
        } else if self.text {
            enabled.extend(["text", "library", "intents", "applications"]);
            if self.activity.provider.is_some() {
                enabled.push("jobs");
            }
        }
        if !self.activity.films.is_empty() || self.activity.screening.is_some() {
            enabled.push("presentation");
            if self.library.work.is_some() {
                enabled.push("recordings");
            }
        }
        enabled
    }

    fn start_home(&mut self, home: Home) {
        self.nav = None;
        self.home = home.clone();
        self.notice = match home {
            Home::Failed => "Home failed. F10 for settings",
            Home::None => "No Home. F10 for settings",
            _ => "",
        };
        let name = home.name();
        let mut rows = Vec::new();
        if self.library.work.is_some() {
            rows.extend(self.shortcuts.iter().map(|app| app.name().to_owned()));
        } else {
            rows.extend(PLACES.iter().map(|x| x.to_string()));
            rows.extend((0..SECTIONS.len()).map(|i| self.context.section(i).title().to_owned()));
        }
        if let Home::Installed(pin) = &home {
            let Some(dir) = self.packages.as_deref() else {
                return self.start_home(Home::Failed);
            };
            let shortcuts = rows
                .iter()
                .enumerate()
                .map(|(i, label)| Shortcut {
                    id: i as u32 + 1,
                    label: label.clone(),
                })
                .collect();
            match sandbox::selected(dir, pin).and_then(|app| {
                if app.kind != Kind::Home {
                    return Err(std::io::ErrorKind::PermissionDenied.into());
                }
                self.start_guest(app, shortcuts, None)
            }) {
                Ok(guest) => {
                    let mut nav = self.build(PageKind::Navigation, vec![]);
                    nav.release = name.into();
                    nav.guest = Some(guest);
                    nav.refresh_navigation(self.playground);
                    self.nav = Some(nav);
                    self.navigating = true;
                    self.collapsed = false;
                }
                Err(_) => self.start_home(Home::Failed),
            }
            return;
        }
        if matches!(home, Home::Demo(_)) && self.packages.is_none() {
            rows.push("Library overview".into());
        }
        let mut nav = self.build(PageKind::Navigation, rows);
        nav.release = name.into();
        self.nav = Some(nav);
        self.navigating = matches!(home, Home::Demo(_)) && self.packages.is_none();
        self.collapsed = !self.navigating;
    }

    fn switch(&mut self, place: usize, persona: usize) {
        self.activity.playback = None;
        self.overlay = None;
        self.personas[place] = persona;
        self.context = Context { place, persona };
        self.library.rules.reset();
        self.library.reset_capture();
        self.breakpoints.clear();
        self.permission_log.clear();
        self.inspector = None;
        self.background_manager = None;
        self.last_permission = None;
        self.earlier_permissions.clear();
        self.history.clear();
        self.page = self.build(PageKind::Host, vec![]);
        self.nav = None;
        self.capacity.new_context();
        self.start_home(self.home.clone());
        if let Some(nav) = &mut self.nav {
            nav.focus = if let Some(g) = &nav.guest {
                // A replacement Home can reorder or omit sections.
                let first_section = PLACES.len() as u32 + 1;
                g.bindings()
                    .iter()
                    .find_map(|b| match b {
                        app_runtime::Binding::Navigate((button, target))
                            if *target == first_section =>
                        {
                            g.controls().iter().position(|c| c.id() == Some(*button))
                        }
                        _ => None,
                    })
                    .unwrap_or(nav.focus)
            } else {
                PLACES.len()
            };
            self.collapsed = false;
            self.navigating = true;
        }
    }

    fn open(&mut self, kind: PageKind, rows: &[&str]) {
        let page = self.build(kind, rows.iter().map(|s| s.to_string()).collect());
        if self.history.len() == 16 {
            self.history.remove(0);
        }
        self.history.push(std::mem::replace(&mut self.page, page));
        self.navigating = false;
        self.notice = "";
    }

    // Only host pages (the catalogue and reviews) may cover a live handler.
    // Keep its waiting caller immediately below it for resume, even when
    // repeatedly switching review tools with a bounded page history.
    fn leave_review(&mut self) {
        if let Some(i) = self.history.iter().rposition(|p| p.invocation.is_some()) {
            self.history.truncate(i + 1);
            self.page = self.history.pop().unwrap();
            self.navigating = false;
        }
    }

    fn select(&mut self, index: usize) {
        if self.library.work.is_some() {
            if let Some(app) = self.shortcuts.get(index).cloned() {
                if app != App::SystemManager {
                    self.leave_review();
                }
                self.open_app(app);
            }
            return;
        }
        if index < PLACES.len() {
            self.switch(index, self.personas[index]);
            return;
        }
        if index == PLACES.len() + SECTIONS.len() {
            if let Some(nav) = &self.nav {
                self.overlay = Some(Overlay::Overview {
                    instance: nav.instance,
                });
            }
            return;
        }
        if self.page.invocation.is_some() {
            self.resume(Err("Cancelled"));
        }
        self.section(self.context.section(index - PLACES.len()));
    }

    fn section(&mut self, section: PageKind) {
        let rows: &[&str] = match section {
            PageKind::Activity if self.activity.provider.is_some() => {
                return self.activity_page(false, false);
            }
            PageKind::Resources | PageKind::Publications if self.text => {
                let kind = if section == PageKind::Resources {
                    Kind::Resources
                } else {
                    Kind::Publications
                };
                if let Some(app) = self.packages.as_deref().and_then(|dir| {
                    sandbox::discover(dir)
                        .into_iter()
                        .find(|app| app.kind == kind)
                }) {
                    self.launch(app.pin, section);
                } else {
                    self.notice = "Package unavailable";
                }
                return;
            }
            PageKind::Applications if self.packages.is_some() => {
                let mut apps = self.available_apps();
                if self.playground {
                    if self.text {
                        apps.push(App::Resources);
                    }
                    apps.sort_by(|a, b| a.name().cmp(b.name()));
                }
                self.open(section, &[]);
                self.page.rows = apps.iter().map(|app| app.caption()).collect();
                if self.can_organize() {
                    self.page.rows.push("Organize sidebar".into());
                }
                self.page.launches = apps;
                return;
            }
            PageKind::Resources => &["Friday note", "Trio recording", "Hall photograph"],
            PageKind::Applications => &["Notes", "Publisher"],
            PageKind::Services => &["Identity Data Service", "Archive"],
            PageKind::People => &["Jo", "Mira"],
            PageKind::Publications => &["Friday invitation"],
            PageKind::Membership => &["Member list", "Projectionist"],
            PageKind::Access => &["Private library"],
            _ => &["No running jobs"],
        };
        self.open(section, rows);
    }

    fn activate(&mut self) {
        if self.navigating {
            if let Some(nav) = &self.nav {
                self.select(nav.focus);
            }
        } else if self.page.kind == PageKind::Host {
            self.overlay = Some(Overlay::Menu(Menu::Host, 0));
        } else if self.page.kind == PageKind::Applications && self.packages.is_some() {
            if let Some(app) = self.page.launches.get(self.page.focus) {
                self.open_app(app.clone());
            } else if self.can_organize() {
                self.organize();
            } else {
                self.notice = "No applications installed";
            }
        } else if self.page.kind == PageKind::Organize && self.page.guest.is_none() {
            self.sidebar_options();
        } else if let Some(section) = self.page.permissions {
            if let Some(action) = section.actions(self).get(self.page.focus) {
                self.permission_selection(*action);
            }
        } else if self.page.kind == PageKind::Activity && self.activity.provider.is_some() {
            self.activity_page(true, self.page.focus == 1);
        } else if self.page.kind == PageKind::Resources {
            self.overlay = Some(Overlay::Overview {
                instance: self.page.instance,
            });
        } else {
            self.notice = "Read only";
        }
    }

    fn launch(&mut self, pin: Pin, kind: PageKind) {
        let Some(dir) = &self.packages else { return };
        self.capacity.last_refusal = None;
        if self.playground {
            let running = self
                .workers()
                .find(|(p, g)| p.context == self.context && g.pin == pin)
                .map(|(p, g)| managers::Target::of(p, g));
            if let Some(target) = running {
                return self.manager_command(managers::Command::Resume(target));
            }
        }
        match self.selected(dir, &pin).and_then(|app| {
            let list = app.declaration.list_on_open;
            self.start_guest(app, vec![], None)
                .map(|guest| (guest, list))
        }) {
            Ok((guest, list)) => {
                self.open(kind, &[]);
                self.page.release = pin.app;
                self.library.admission(&guest, self.page.instance);
                self.page.guest = Some(guest);
                self.page.refresh();
                if let Some(button) = list {
                    self.list_on_open(button);
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Unsupported => {
                self.notice = "Required feature unavailable"
            }
            Err(_) => {
                self.notice = self
                    .capacity
                    .last_refusal
                    .unwrap_or("Package or restricted worker unavailable")
            }
        }
    }

    fn lost(&mut self, nav: bool) {
        if !nav || matches!(self.overlay, Some(Overlay::Overview { .. })) {
            self.overlay = None;
        }
        if nav {
            self.start_home(Home::Failed);
        } else {
            if self.page.invocation.is_some() {
                self.resume(Err("Failed"));
            } else {
                self.back();
            }
            self.notice = "Worker lost. Reopen for last draft";
        }
    }

    fn poll(&mut self) -> bool {
        let nav = self.nav.as_ref().is_some_and(Page::lost);
        // Handle loss as a pair before reaping suspended workers. A caller
        // must not be left waiting or replaced by an unrelated history entry.
        if self
            .history
            .windows(2)
            .any(|pair| pair[1].invocation.is_some() && (pair[0].lost() || pair[1].lost()))
        {
            self.leave_review();
        }
        if self.page.invocation.is_some() && self.history.last().is_some_and(Page::lost) {
            self.overlay = None;
            self.resume(Err("Failed"));
            self.back();
            self.notice = "Caller lost. Invocation closed";
            return true;
        }
        // Reap other suspended workers. If either side of an invocation
        // dies during this scan, handle the pair together on the next poll.
        let before = self.history.len();
        self.history.retain(|page| {
            page.invocation.is_some()
                || page.guest.as_ref().is_some_and(Sandbox::waiting)
                || !page.lost()
        });
        let page = self.page.lost();
        if nav {
            self.lost(true);
        }
        if page {
            self.lost(false);
        }
        nav || page || self.history.len() != before
    }

    fn send(&mut self, nav: bool, input: Input) -> Option<Effect> {
        self.send_checked(nav, input, || {})
    }

    fn send_checked(&mut self, nav: bool, input: Input, received: impl FnOnce()) -> Option<Effect> {
        self.refresh_capacity();
        let page = if nav {
            self.nav.as_mut()?
        } else {
            &mut self.page
        };
        let guest = page.guest.as_mut()?;
        let draft = !nav && matches!(input, Input::Change(_));
        let composing = app_runtime::PublicPost::find(guest.bindings()).is_some();
        let focused = match &input {
            Input::Change((id, _)) => Some(*id),
            _ => None,
        };
        let entries = matches!(input, Input::Reply(Outcome::Entries(_)));
        let library_action = matches!(input, Input::Activate(_)) && guest.supports("Library");
        let address = !nav && matches!(input, Input::Reply(Outcome::Address(_)));
        match self.capacity.turn(guest, input) {
            Ok(effect) => {
                received();
                let input = page.invocation.as_ref().and_then(|v| v.original.as_ref());
                if let Some(work) = &self.library.work {
                    if !nav
                        && !guest.supports("Applications")
                        && work.save(&guest.pin, input, guest.state()).is_err()
                    {
                        self.lost(false);
                        self.notice = "Draft write failed. Last saved state retained";
                        return None;
                    }
                } else {
                    self.drafts.insert(
                        (page.context, guest.pin.clone(), input.cloned()),
                        guest.state().to_vec(),
                    );
                }
                if draft {
                    self.library.draft(&guest.pin, page.instance);
                }
                if let Some(operation) = guest.refused_operation()
                    && let Some(reason) = guest.refusal()
                {
                    self.library.refused(guest, operation, page.instance);
                    self.notice = reason;
                }
                // Keep the edited field through a reorder. A fresh result
                // list starts at its first selectable item. Entering a
                // composer always starts on the draft, even if the action
                // comes first or reuses an ID from another surface.
                let post = app_runtime::PublicPost::find(guest.bindings());
                if !nav && composing != post.is_some() {
                    page.focus = post
                        .and_then(|p| {
                            guest
                                .controls()
                                .iter()
                                .position(|c| c.id() == Some(p.draft))
                        })
                        .unwrap_or(0);
                } else if entries {
                    page.focus = 0;
                } else if library_action
                    && effect.is_none()
                    && let Some(index) = guest
                        .controls()
                        .iter()
                        .position(|c| matches!(c, Control::Multiline(f) if f.value.is_empty()))
                {
                    // Starting a blank note should leave the caret in the editor.
                    page.focus = index;
                } else if let Some(id) = focused
                    && let Some(index) = guest.controls().iter().position(|c| c.id() == Some(id))
                {
                    page.focus = index;
                }
                if address
                    && let Some(index) = guest
                        .controls()
                        .iter()
                        .position(|c| matches!(c, Control::Address(_)))
                {
                    page.focus = index;
                }
                if nav {
                    page.refresh_navigation(self.playground);
                } else {
                    page.refresh();
                }
                effect
            }
            Err(e) if e.kind() == std::io::ErrorKind::InvalidInput => {
                self.notice = "Expired or invalid control";
                None
            }
            Err(_) => {
                self.lost(nav);
                None
            }
        }
    }

    fn guest_event(&mut self, event: &Event) -> bool {
        let nav = self.navigating;
        let page = if nav {
            self.nav.as_ref().unwrap()
        } else {
            &self.page
        };
        let Some(guest) = &page.guest else {
            return false;
        };
        if page.suspended && !matches!(event, Event::Back | Event::Navigation | Event::Quit) {
            if matches!(
                event,
                Event::Enter
                    | Event::OpenWith
                    | Event::Activate(_)
                    | Event::FrameButton(..)
                    | Event::Change(..)
                    | Event::Text(_)
                    | Event::Clear
                    | Event::Erase
            ) {
                self.running_apps();
                self.notice = "Page suspended. Select it to resume.";
                return true;
            }
            return false;
        }
        let focus = guest.controls().get(page.focus);
        let instance = page.instance;
        let input = match (event, focus) {
            (Event::FrameButton(target, generation, id), _) => {
                if *target != instance || *generation != guest.generation() {
                    self.notice = "Expired or invalid control";
                    return true;
                }
                Input::Activate(*id)
            }
            (Event::Activate(id), _) => Input::Activate(*id),
            (Event::Enter | Event::OpenWith, Some(Control::Button((id, _)))) => {
                Input::Activate(*id)
            }
            _ => match event.edit(focus) {
                Ok(Some(change)) => Input::Change(change),
                Ok(None) => return matches!(event, Event::Enter),
                Err(notice) => {
                    self.notice = notice;
                    return true;
                }
            },
        };
        if nav
            && self.playground
            && let Input::Activate(id) = input
            && !guest.controls()[..page.rows.len()]
                .iter()
                .any(|c| c.id() == Some(id))
        {
            return true;
        }
        let gesture = if !nav && let Input::Activate(id) = input {
            publications::Gesture::capture(guest.controls(), guest.bindings(), id)
        } else {
            None
        };
        // The public binding rejects Unicode whitespace alone. Keep the form
        // live even if the guest's own blank check only recognizes ASCII.
        if gesture
            .as_ref()
            .is_some_and(publications::Gesture::is_blank)
        {
            self.notice = if self.languages.host() == "es" {
                "Escribe una publicación primero."
            } else {
                "Write a post first."
            };
            return true;
        }
        if let Input::Activate(id) = input
            && let Some(index) = guest
                .controls()
                .iter()
                .position(|c| matches!(c,Control::Button((button,_)) if *button==id))
        {
            if nav {
                self.nav.as_mut().unwrap().focus = index;
            } else {
                self.page.focus = index;
            }
        }
        self.notice = "";
        let effect = self.send(nav, input);
        let manual = matches!(event, Event::OpenWith);
        if !nav
            && let Some(proposal) = effect.as_ref()
            && let Some(stop) = self.pause_before(proposal)
        {
            self.review_pause(stop.with_effect(effect.unwrap(), manual, gesture));
        } else {
            self.dispatch_effect(instance, nav, effect, manual, gesture);
        }
        true
    }

    fn dispatch_effect(
        &mut self,
        instance: u64,
        nav: bool,
        effect: Option<Effect>,
        manual: bool,
        gesture: Option<publications::Gesture>,
    ) {
        match effect {
            Some(Effect::Navigate(id))
                if nav && (1..=self.shortcut_count() as u32).contains(&id) =>
            {
                self.send(nav, Input::Reply(Outcome::Completed(None)));
                if self.nav.as_ref().is_some_and(|p| p.instance == instance) {
                    self.select(id as usize - 1);
                }
            }
            Some(Effect::Invoke(intent)) if !nav && intent.schema.starts_with("tn/desktop/") => {
                self.manager_intent(intent)
            }
            Some(Effect::Manage(request)) if !nav => self.manage_request(request),
            Some(Effect::Price(part)) if !nav => self.ask_price(part),
            Some(Effect::Order(request)) if !nav => self.ask_order(request),
            Some(Effect::Image(request)) if !nav => self.ask_image(request),
            Some(Effect::Files(request)) if !nav => self.file_request = Some((instance, request)),
            Some(Effect::Recordings) if !nav => self.ask_recordings(),
            Some(Effect::Present(item)) if !nav => self.request_session(Some(item)),
            Some(Effect::StartJob) if !nav => self.request_session(None),
            Some(Effect::ListItems) if !nav && self.text => self.ask_list(),
            Some(Effect::Invoke(intent)) if !nav && intent.schema.starts_with("tn/channel") => {
                self.channel_intent(intent, manual)
            }
            Some(Effect::SaveText {
                previous: Some(item),
                value,
            }) if !nav && item.schema == "tn/channel-draft/1" => self.channel_write(item, value),
            Some(Effect::Invoke(intent)) if !nav && self.text => self.invoke(intent, manual),
            Some(Effect::SaveText { previous, value }) if !nav && self.text => {
                self.ask_save(previous, value)
            }
            Some(Effect::Finish(item)) if !nav && self.text => self.ask_return(item),
            Some(Effect::Editions(request)) if !nav => self.propose_edition(request, gesture),
            Some(Effect::Reading(request)) if !nav => {
                self.propose_publication(publications::Request::Read(request))
            }
            Some(Effect::ReadText(item)) if !nav && self.text => self.ask_read(item),
            Some(Effect::Overview) if nav && self.library.work.is_none() => {
                self.overlay = Some(Overlay::Overview { instance })
            }
            Some(_) => {
                self.send(nav, Input::Reply(Outcome::Refused("Unavailable".into())));
            }
            None => {}
        }
    }

    fn choose(&mut self, menu: Menu, index: usize) -> bool {
        use Menu::*;
        let mut next = None;
        match menu {
            Budget if index == 7 => {
                self.open_system(inspector::Route::Limits);
                return true;
            }
            Budget if index == 9 => {
                self.running_apps();
                return true;
            }
            Host if menu
                .rows(self)
                .get(index)
                .is_some_and(|s| s == "Network connection") =>
            {
                self.open_system(inspector::Route::connection());
                return true;
            }
            Budget => {
                self.budget_choice(index);
                self.overlay = Some(Overlay::Menu(Budget, index));
                return true;
            }
            Host if menu
                .rows(self)
                .get(index)
                .is_some_and(|s| s == "App limits") =>
            {
                self.open_system(inspector::Route::Limits);
                return true;
            }
            Host if menu
                .rows(self)
                .get(index)
                .is_some_and(|s| s == "Desktop budget") =>
            {
                self.refresh_capacity();
                next = Some(Budget);
            }
            Host if menu
                .rows(self)
                .get(index)
                .is_some_and(|s| s == "Manage applications") =>
            {
                self.open_system(inspector::Route::Installed);
                return true;
            }
            Host if menu
                .rows(self)
                .get(index)
                .is_some_and(|s| s == "System Manager") =>
            {
                self.show_manager();
                return true;
            }
            Host if menu.rows(self).get(index).is_some_and(|s| s == "Inspect") => {
                self.inspect_current();
                return true;
            }
            Host if menu
                .rows(self)
                .get(index)
                .is_some_and(|s| s == "All activity") =>
            {
                self.open_system(inspector::Route::Activity);
                return true;
            }
            Host => match index {
                0 if self.library.work.is_some() => {
                    self.notice = "Choose another persona with --network NAME --different";
                }
                0 => next = Some(Persona),
                1 => {
                    self.preferences();
                    return true;
                }
                2 => {
                    self.permissions();
                    return true;
                }
                3 => self.start_home(self::Home::None),
                4 => {
                    self.homes = self::Home::choices(self.packages.as_deref());
                    next = Some(Home);
                }
                5 => {
                    self.navigating = true;
                    self.collapsed = false;
                }
                6 => self.back(),
                7 if self.library.work.is_some() => {
                    let trace = self
                        .library
                        .action(None, trust_network::activity::Operation::Reconcile);
                    self.notice = match self.library.work.as_mut().and_then(|w| w.notes.as_mut()) {
                        Some(notes) if notes.pending() => match notes.recover(&trace) {
                            Ok(Some(_)) => "Save confirmed. Open Resources",
                            Ok(None) => "Competing revision retained. Review draft",
                            Err(_) => "Outcome unknown. No retry",
                        },
                        _ => {
                            trace.finish(trust_network::activity::Outcome::LocalFailure);
                            "No unresolved save here"
                        }
                    };
                }
                7 => {
                    self.notice = if self.library.reconcile(self.context).is_some() {
                        "Save confirmed. Open Resources"
                    } else {
                        "No unresolved save here"
                    }
                }
                8 if self
                    .library
                    .work
                    .as_ref()
                    .is_some_and(|w| w.notes.is_some()) =>
                {
                    self.review_conflicts();
                    return true;
                }
                _ => return false,
            },
            Persona => self.switch(self.context.place, index),
            Home => {
                let home = self.homes.get(index).cloned().unwrap_or(self::Home::None);
                self.start_home(home.clone());
                if self.home == home && self.profile.set_home(home).is_err() {
                    self.notice = "Cannot save Home";
                }
            }
        }
        self.overlay = next.map(|m| Overlay::Menu(m, 0));
        true
    }

    fn back(&mut self) {
        if self.page.invocation.is_some() {
            return self.resume(Err("Cancelled"));
        }
        if let Some(page) = self.history.pop() {
            self.page = page;
            self.refresh_review();
            self.navigating = self.page.kind == PageKind::Host && !self.collapsed;
        } else {
            self.navigating = !self.collapsed;
        }
        self.notice = "";
    }

    fn handle(&mut self, event: Event) -> bool {
        use Event::*;
        if matches!(event, Quit) {
            return false;
        }
        if self.inspector_dialog_open() && matches!(event, Text(_) | Erase | Clear) {
            self.search_inspector(event);
            return true;
        }
        if self.inspector_dialog_open() && matches!(event, Inspect | System(_) | ApplicationLink(_))
        {
            self.overlay = None;
        }
        if self.can_inspect() {
            match event {
                System(route) => {
                    self.open_system(route);
                    return true;
                }
                ApplicationLink(uri) if self.accepts_link() => {
                    self.open_release_link(&uri);
                    return true;
                }
                Inspect if self.in_system() => {
                    self.compact_inspector();
                    return true;
                }
                Inspect if self.inspector.is_some() => {
                    self.inspect_command(inspector::Command::Close);
                    return true;
                }
                Inspect => {
                    self.inspect_current();
                    return true;
                }
                InspectChoose(command) => {
                    self.inspect_command(command);
                    return true;
                }
                Back if self.inspector.is_some() && !self.navigating => {
                    self.inspect_command(inspector::Command::Back);
                    return true;
                }
                _ => (),
            }
        }
        let switching = matches!(event, Networks) && self.library.work.is_some();
        if matches!(event, Host) || switching {
            if self.inspector_dialog_open() {
                self.overlay = None;
            }
            self.networks.focus = None;
            if matches!(self.overlay, Some(Overlay::Dialog(_))) {
                self.refuse("Cancelled");
            }
            if let Some(Overlay::Overview { instance }) = self.overlay
                && self.nav.as_ref().is_some_and(|n| n.instance == instance)
            {
                self.send(true, Input::Reply(Outcome::Refused("Cancelled".into())));
            }
            if switching {
                self.overlay = None;
                return self.network_event(&event);
            }
            self.overlay = Some(Overlay::Menu(Menu::Host, 0));
            return true;
        }
        if self.in_system() && self.can_inspect() && matches!(event, Navigation) {
            self.background_system();
        }
        if self.overlay.is_none() && (self.network_event(&event) || self.guest_event(&event)) {
            return true;
        }
        match self.overlay.take() {
            Some(Overlay::Dialog(d)) => self.decide_dialog(*d, event),
            Some(Overlay::Menu(menu, mut index)) => match event {
                Enter => return self.choose(menu, index),
                Back => {
                    if menu != Menu::Host && !(menu == Menu::Budget && self.in_system()) {
                        self.overlay = Some(Overlay::Menu(Menu::Host, 0));
                    }
                }
                _ => {
                    if matches!(event, Next | Previous) {
                        index = cycle(index, menu.rows(self).len(), matches!(event, Next));
                    }
                    self.overlay = Some(Overlay::Menu(menu, index));
                }
            },
            Some(Overlay::Overview { instance }) => match event {
                Answer(true)
                    if instance == self.page.instance && self.page.context == self.context =>
                {
                    self.open(PageKind::Viewer, &["Read-only preview"]);
                }
                Answer(true)
                    if self
                        .nav
                        .as_ref()
                        .is_some_and(|n| n.instance == instance && n.context == self.context) =>
                {
                    self.send(true, Input::Reply(Outcome::Completed(None)));
                    self.notice = "Library overview: 3 simulated items";
                }
                Answer(_) | Back => {
                    if self.nav.as_ref().is_some_and(|n| n.instance == instance) {
                        self.send(true, Input::Reply(Outcome::Refused("Denied".into())));
                    }
                    self.notice = "Denied";
                }
                _ => self.overlay = Some(Overlay::Overview { instance }),
            },
            None => match event {
                Organize if self.can_organize() => self.organize(),
                Navigation => {
                    self.navigating = !self.navigating;
                    self.collapsed = !self.navigating;
                }
                Next | Previous => {
                    let forward = matches!(event, Next);
                    if self.navigating {
                        if let Some(nav) = &mut self.nav {
                            nav.move_by(forward);
                        }
                    } else {
                        self.page.move_by(forward);
                    }
                }
                Playback(command) => self.control_playback(command),
                Provider(name) => self.provider_event(&name),
                Redraw => (),
                Enter => self.activate(),
                Back if self.navigating => {
                    self.navigating = false;
                    self.collapsed = true;
                }
                Back => self.back(),
                _ => self.notice = "No matching control",
            },
        }
        if !self.graphical && self.inspector.is_some() && self.can_inspect() {
            self.show_inspector();
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{Event::*, *};

    fn play(d: &mut Desktop, events: impl IntoIterator<Item = Event>) {
        for e in events {
            assert!(d.handle(e));
        }
    }

    #[test]
    fn recovery_does_not_need_a_working_home() {
        for home in [Home::None, Home::Failed] {
            let mut d = Desktop::new(home);
            play(&mut d, [Host, Next, Next, Next, Enter]);
            assert_eq!(d.home, Home::None);
            play(&mut d, [Host, Next, Next, Next, Next, Enter, Next, Enter]);
            assert_eq!(d.home, Home::Demo("Shortcuts".into()));
            play(&mut d, [Previous, Enter, Answer(false)]);
            assert_eq!(d.notice, "Denied");
            play(&mut d, [Next, Enter, Enter]);
            assert_eq!(d.page.release, "Resources");
            play(&mut d, [Enter, Host, Back, Answer(true)]);
            assert_eq!(d.page.release, "Resources");
            play(&mut d, [Host, Previous]);
            assert!(!d.handle(Enter));
        }
    }

    #[test]
    fn history_and_selection_belong_to_one_context() {
        let mut d = Desktop::new(Home::Demo("Sidebar".into()));
        play(
            &mut d,
            [Next, Next, Enter, Enter, Next, Enter, Answer(true), Back],
        );
        assert_eq!(d.page.focus, 1);
        assert_eq!(d.page.release, "Resources");
        let old = d.page.instance;
        play(&mut d, [Host, Enter, Next, Enter, Back, Back]);
        assert_eq!(
            d.context,
            Context {
                place: 2,
                persona: 1
            }
        );
        assert!(d.history.is_empty());
        assert_ne!(d.page.instance, old);
        assert_eq!(d.page.release, "Host");
        d.select(3);
        assert_eq!(d.context.persona, 0);
        d.select(2);
        assert_eq!(d.context.persona, 1);
    }
}
