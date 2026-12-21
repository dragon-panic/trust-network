//! The host owns the stack, keyboard focus and the exclusive settings/approval surface.
mod activity;
mod console;
mod dispatch;
mod library;
mod policy;
mod sandbox;
mod service;
pub use console::{USAGE, run};
use library::{Library, Operation, Revision};
use policy::Profile;
use sandbox::{Control, Effect, Input, Outcome, Sandbox, Shortcut};

use std::{collections::HashMap, path::PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
enum Home {
    Sidebar,
    Shortcuts,
    Failed,
    None,
}

const PLACES: [&str; 4] = ["Personal", "Networks", "Jazz Club", "Workshop"];
const SECTIONS: [&str; 7] = [
    "Resources",
    "Applications",
    "Services",
    "People",
    "Publications",
    "Access",
    "Activity",
];
const PERSONAS: [&str; 2] = ["Dragon", "Nightingale"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
struct Context {
    place: usize,
    persona: usize,
}

impl Context {
    fn section(self, index: usize) -> &'static str {
        if index == 5 && self.place >= 2 {
            "Membership"
        } else {
            SECTIONS[index]
        }
    }
}

enum Event {
    Host,
    Navigation,
    Next,
    Previous,
    Enter,
    Back,
    Answer(bool),
    Quit,
    Text(String),
    Erase,
    Change(u32, String),
    Activate(u32),
    FrameButton(u64, u64, u32),
    OpenWith,
    StopPlayback,
    Provider(String),
    Redraw,
    Invalid,
}

struct Page {
    release: &'static str,
    instance: u64,
    context: Context,
    rows: Vec<String>,
    focus: usize,
    guest: Option<Sandbox>,
    handles: HashMap<u64, Revision>,
    invocation: Option<dispatch::Invocation>,
    accepted: Option<Revision>,
}

impl Page {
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
        self.rows = g.controls().iter().map(Control::display).collect();
        if g.controls().get(self.focus).and_then(Control::id).is_none() {
            self.focus = g
                .controls()
                .iter()
                .position(|c| c.id().is_some())
                .unwrap_or(0);
        }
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
    Persona,
    Home,
}

impl Menu {
    fn entries(self) -> &'static [&'static str] {
        match self {
            Self::Host => &[
                "Persona",
                "Default applications",
                "Permissions",
                "Stop Home",
                "Switch Home",
                "Navigation",
                "Stop page",
                "Reconcile save",
                "Exit",
            ],
            Self::Persona => &PERSONAS,
            Self::Home => &["Sidebar", "Shortcuts", "No Home"],
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Host => "Host settings",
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
    context: Context,
    personas: [usize; 4],
    next_id: u64,
    next_token: u64,
    profile: Profile,
    library: Library,
    activity: activity::Activity,
    text: bool,
    last_permission: Option<Operation>,
    packages: Option<PathBuf>,
    drafts: HashMap<(Context, &'static str, Option<Revision>), Vec<u8>>,
    home: Home,
    nav: Option<Page>,
    navigating: bool,
    collapsed: bool,
    page: Page,
    history: Vec<Page>,
    overlay: Option<Overlay>,
    notice: &'static str,
}

impl Desktop {
    #[cfg(test)]
    fn new(home: Home) -> Self {
        Self::installed(home, None)
    }

    fn installed(home: Home, packages: Option<PathBuf>) -> Self {
        let mut desk = Self {
            context: Context::default(),
            personas: [0; 4],
            next_id: 1,
            next_token: 1 << 32,
            profile: Profile::default(),
            library: Library::default(),
            activity: activity::Activity::default(),
            text: false,
            last_permission: None,
            packages,
            drafts: HashMap::new(),
            home,
            nav: None,
            navigating: false,
            collapsed: false,
            page: Page {
                release: "Host",
                instance: 0,
                context: Context::default(),
                rows: vec![],
                focus: 0,
                guest: None,
                handles: HashMap::new(),
                invocation: None,
                accepted: None,
            },
            history: vec![],
            overlay: None,
            notice: "",
        };
        desk.start_home(home);
        desk
    }

    fn build(&mut self, release: &'static str, rows: Vec<String>) -> Page {
        let instance = self.next_id;
        self.next_id += 1;
        Page {
            release,
            instance,
            context: self.context,
            rows,
            focus: 0,
            guest: None,
            handles: HashMap::new(),
            invocation: None,
            accepted: None,
        }
    }

    fn features(&self) -> &'static [&'static str] {
        if self.library.service.is_some() && self.context == service::SIGNING {
            &["navigation", "text", "library", "intents", "publication"]
        } else if self.text && self.library.service.is_none() {
            match (
                self.activity.film.is_some(),
                self.activity.provider.is_some(),
            ) {
                (true, true) => &[
                    "navigation",
                    "text",
                    "library",
                    "intents",
                    "presentation",
                    "jobs",
                ],
                (true, false) => &["navigation", "text", "library", "intents", "presentation"],
                (false, true) => &["navigation", "text", "library", "intents", "jobs"],
                _ => &["navigation", "text", "library", "intents"],
            }
        } else {
            &["navigation"]
        }
    }

    fn start_home(&mut self, home: Home) {
        self.home = home;
        self.notice = match home {
            Home::Failed => "Home failed. F10 for settings",
            Home::None => "No Home. F10 for settings",
            _ => "",
        };
        let name = match home {
            Home::Sidebar => "Sidebar",
            Home::Shortcuts => "Shortcuts",
            _ => "Host navigation",
        };
        let mut rows: Vec<_> = PLACES.iter().map(|x| x.to_string()).collect();
        rows.extend((0..SECTIONS.len()).map(|i| self.context.section(i).to_owned()));
        if let Some(dir) = &self.packages
            && matches!(home, Home::Sidebar | Home::Shortcuts)
        {
            let shortcuts = rows
                .iter()
                .enumerate()
                .map(|(i, label)| Shortcut {
                    id: i as u32 + 1,
                    label: label.clone(),
                })
                .collect();
            match Sandbox::open(dir, name, vec![], shortcuts, None, self.features()) {
                Ok(guest) => {
                    let mut nav = self.build(name, vec![]);
                    nav.guest = Some(guest);
                    nav.refresh();
                    self.nav = Some(nav);
                    self.navigating = true;
                    self.collapsed = false;
                }
                Err(_) => self.start_home(Home::Failed),
            }
            return;
        }
        if matches!(home, Home::Sidebar | Home::Shortcuts) {
            rows.push("Library overview".into());
        }
        self.nav = Some(self.build(name, rows));
        self.navigating = matches!(home, Home::Sidebar | Home::Shortcuts);
        self.collapsed = !self.navigating;
    }

    fn switch(&mut self, place: usize, persona: usize) {
        self.personas[place] = persona;
        self.context = Context { place, persona };
        self.history.clear();
        self.page = self.build("Host", vec![]);
        self.start_home(self.home);
        if let Some(nav) = &mut self.nav {
            nav.focus = if let Some(g) = &nav.guest {
                g.controls()
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.id().is_some())
                    .nth(PLACES.len())
                    .map(|(i, _)| i)
                    .unwrap_or(0)
            } else {
                PLACES.len()
            };
            self.collapsed = false;
            self.navigating = true;
        }
    }

    fn open(&mut self, release: &'static str, rows: &[&str]) {
        let page = self.build(release, rows.iter().map(|s| s.to_string()).collect());
        if self.history.len() == 16 {
            self.history.remove(0);
        }
        self.history.push(std::mem::replace(&mut self.page, page));
        self.navigating = false;
        self.notice = "";
    }

    fn select(&mut self, index: usize) {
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
        let section = self.context.section(index - PLACES.len());
        let rows: &[&str] = match section {
            "Activity" if self.activity.provider.is_some() => {
                return self.activity_page(false, false);
            }
            "Resources" if self.text => return self.launch("Resources"),
            "Publications" if self.text => return self.launch("Publisher"),
            "Applications" if self.packages.is_some() => {
                &["Notes", "Publisher", "Quill", "Caller", "Sessions"]
            }
            "Resources" => &["Friday note", "Trio recording", "Hall photograph"],
            "Applications" => &["Notes", "Publisher"],
            "Services" => &["Identity Data Service", "Archive"],
            "People" => &["Jo", "Mira"],
            "Publications" => &["Friday invitation"],
            "Membership" => &["Member list", "Projectionist"],
            "Access" => &["Private library"],
            _ => &["No running jobs"],
        };
        self.open(section, rows);
    }

    fn activate(&mut self) {
        if self.navigating {
            if let Some(nav) = &self.nav {
                self.select(nav.focus);
            }
        } else if self.page.release == "Host" {
            self.overlay = Some(Overlay::Menu(Menu::Host, 0));
        } else if self.page.release == "Applications" && self.packages.is_some() {
            let name = ["Notes", "Publisher", "Quill", "Caller", "Sessions"][self.page.focus];
            self.launch(name);
        } else if self.page.release == "Activity" && self.activity.provider.is_some() {
            self.activity_page(true, self.page.focus == 1);
        } else if self.page.release == "Resources" {
            self.overlay = Some(Overlay::Overview {
                instance: self.page.instance,
            });
        } else {
            self.notice = "Read only";
        }
    }

    fn launch(&mut self, name: &'static str) {
        let Some(dir) = &self.packages else { return };
        let state = self
            .drafts
            .get(&(self.context, name, None))
            .cloned()
            .unwrap_or_default();
        match Sandbox::open(dir, name, state, vec![], None, self.features()) {
            Ok(guest) => {
                self.open(name, &[]);
                self.page.guest = Some(guest);
                self.page.refresh();
            }
            Err(e) if e.kind() == std::io::ErrorKind::Unsupported => {
                self.notice = "Required feature unavailable"
            }
            Err(_) => self.notice = "Package or restricted worker unavailable",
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
        if self.page.invocation.is_some() && self.history.last().is_some_and(Page::lost) {
            self.overlay = None;
            self.resume(Err("Failed"));
            self.back();
            self.notice = "Caller lost. Invocation closed";
            return true;
        }
        let page = self.page.lost();
        if nav {
            self.lost(true);
        }
        if page {
            self.lost(false);
        }
        nav || page
    }

    fn send(&mut self, nav: bool, input: Input) -> Option<Effect> {
        let page = if nav {
            self.nav.as_mut()?
        } else {
            &mut self.page
        };
        let guest = page.guest.as_mut()?;
        match guest.send(guest.generation(), input) {
            Ok(effect) => {
                self.drafts.insert(
                    (
                        page.context,
                        page.release,
                        page.invocation.as_ref().and_then(|v| v.original.clone()),
                    ),
                    guest.state().to_vec(),
                );
                let unsupported = effect.as_ref().is_some_and(|e| !guest.supports(e));
                page.refresh();
                if unsupported {
                    return self.send(nav, Input::Reply(Outcome::Refused("Unavailable".into())));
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
            (Event::Change(id, text), _) => Input::Change((*id, text.clone())),
            (Event::Text(_) | Event::Erase, Some(Control::TextField(f))) => {
                let mut value = f.value.clone();
                if let Event::Text(text) = event {
                    value.push_str(text);
                } else {
                    value.pop();
                }
                Input::Change((f.id, value))
            }
            (Event::Enter, _) => return true,
            _ => return false,
        };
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
        match self.send(nav, input) {
            Some(Effect::Navigate(id))
                if nav && (1..=(PLACES.len() + SECTIONS.len()) as u32).contains(&id) =>
            {
                self.send(nav, Input::Reply(Outcome::Completed(None)));
                if self.nav.as_ref().is_some_and(|p| p.instance == instance) {
                    self.select(id as usize - 1);
                }
            }
            Some(Effect::Present(item)) if !nav => self.request_session(Some(item)),
            Some(Effect::StartJob) if !nav => self.request_session(None),
            Some(Effect::ListItems) if !nav && self.text => self.ask_list(),
            Some(Effect::Invoke(intent)) if !nav && self.text => {
                self.invoke(intent, matches!(event, Event::OpenWith))
            }
            Some(Effect::SaveText { previous, value }) if !nav && self.text => {
                self.ask_save(previous, value)
            }
            Some(Effect::Finish(item)) if !nav && self.text => self.ask_return(item),
            Some(Effect::Publish(edition)) if !nav => self.publication(edition),
            Some(Effect::ReadText(item)) if !nav && self.text => self.ask_read(item),
            Some(Effect::Overview) if nav => self.overlay = Some(Overlay::Overview { instance }),
            Some(_) => {
                self.send(nav, Input::Reply(Outcome::Refused("Unavailable".into())));
            }
            None => {}
        }
        true
    }

    fn choose(&mut self, menu: Menu, index: usize) -> bool {
        use Menu::*;
        let mut next = None;
        match menu {
            Host => match index {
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
                4 => next = Some(Home),
                5 => {
                    self.navigating = true;
                    self.collapsed = false;
                }
                6 => self.back(),
                7 if self.library.service.is_some() && self.context == service::SIGNING => {
                    self.notice = if self.library.service.as_mut().unwrap().recover().is_ok() {
                        "Signed revision confirmed"
                    } else {
                        "No confirmed pending write"
                    };
                }
                7 => {
                    self.notice = if self.library.reconcile(self.context).is_some() {
                        "Save confirmed. Open Resources"
                    } else {
                        "No unresolved save here"
                    }
                }
                _ => return false,
            },
            Persona => self.switch(self.context.place, index),
            Home => {
                let home = [self::Home::Sidebar, self::Home::Shortcuts, self::Home::None][index];
                self.start_home(home);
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
            self.navigating = self.page.release == "Host" && !self.collapsed;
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
        if matches!(event, Host) {
            if matches!(self.overlay, Some(Overlay::Dialog(_))) {
                self.refuse("Cancelled");
            }
            if let Some(Overlay::Overview { instance }) = self.overlay
                && self.nav.as_ref().is_some_and(|n| n.instance == instance)
            {
                self.send(true, Input::Reply(Outcome::Refused("Cancelled".into())));
            }
            self.overlay = Some(Overlay::Menu(Menu::Host, 0));
            return true;
        }
        if self.overlay.is_none() && self.guest_event(&event) {
            return true;
        }
        match self.overlay.take() {
            Some(Overlay::Dialog(d)) => self.decide_dialog(*d, event),
            Some(Overlay::Menu(menu, mut index)) => match event {
                Enter => return self.choose(menu, index),
                Back => {
                    if menu != Menu::Host {
                        self.overlay = Some(Overlay::Menu(Menu::Host, 0));
                    }
                }
                _ => {
                    if matches!(event, Next | Previous) {
                        index = cycle(index, menu.entries().len(), matches!(event, Next));
                    }
                    self.overlay = Some(Overlay::Menu(menu, index));
                }
            },
            Some(Overlay::Overview { instance }) => match event {
                Answer(true)
                    if instance == self.page.instance && self.page.context == self.context =>
                {
                    self.open("Viewer", &["Read-only preview"]);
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
                StopPlayback => {
                    self.activity.playback = None;
                    self.notice = "Playback stopped";
                }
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
            assert_eq!(d.home, Home::Shortcuts);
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
        let mut d = Desktop::new(Home::Sidebar);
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
