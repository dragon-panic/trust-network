use std::sync::atomic::{AtomicU64, Ordering};

use crate::script::{self, Event, FIXTURES, Playback, Reply, Row, View};

// Independent instances, reopened sources and repeated plays never reuse IDs.
fn fresh_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "component", derive(serde::Serialize, serde::Deserialize))]
pub struct Item(u64);

#[derive(Clone, Copy, Debug, PartialEq)]
struct Activation {
    generation: u64,
    control: u8,
    item: Item,
}

#[derive(Clone)]
pub enum List {
    Fixture(usize),
    #[cfg(feature = "media")]
    Media(std::rc::Rc<Vec<crate::media::Entry>>),
}

impl List {
    fn rows(&self) -> (&'static str, Vec<Row>) {
        let row = |index: usize, label, seconds| Row {
            id: u8::try_from(index + 1).unwrap(),
            label,
            seconds,
            item: Item(fresh_id()),
        };
        match self {
            Self::Fixture(index) => {
                let data = &FIXTURES[*index];
                (
                    data.heading,
                    data.items
                        .iter()
                        .enumerate()
                        .map(|(i, &(label, seconds))| row(i, label.into(), seconds))
                        .collect(),
                )
            }
            #[cfg(feature = "media")]
            Self::Media(files) => (
                "Local films",
                files
                    .iter()
                    .enumerate()
                    .map(|(i, file)| row(i, file.label.clone(), file.seconds))
                    .collect(),
            ),
        }
    }
}

pub struct Session {
    #[cfg(feature = "media")]
    player: Option<crate::media::Player>,
    id: u64,
    item: Item,
    pub position: u32,
    pub paused: bool,
}

#[derive(Default)]
pub struct Presenter {
    pub starts: u64,
    pub session: Option<Session>,
}

impl Presenter {
    fn start(&mut self, item: Item) -> u64 {
        let id = fresh_id();
        self.starts += 1;
        self.session = Some(Session {
            #[cfg(feature = "media")]
            player: None,
            id,
            item,
            position: 0,
            paused: false,
        });
        id
    }
}

#[derive(Debug, PartialEq)]
pub enum Action {
    Choose(usize),
    Previous,
    Next,
    Play,
    Decide(bool),
    ToggleAvailability,
    Pause,
    Resume,
    Stop,
    #[cfg(feature = "media")]
    Seek(u32),
    Tick(u32),
    Switch,
    Refresh,
    Redraw,
    Invalid,
    Exit,
}

pub struct Host {
    pub model: script::Model,
    list: List,
    source: Vec<Row>,
    pub view: View,
    generation: u64,
    pending: Option<Activation>,
    pub presenter: Presenter,
    pub available: bool,
    pub notice: &'static str,
}

// A fixture may declare one button alongside the host's ordered rows.
// Source equality checks labels, IDs, item bindings and durations together.
fn validate(
    reply: Option<Reply>,
    source: &[Row],
    selected: u8,
    request: Option<Item>,
) -> Option<View> {
    let Reply { view, present } = reply?;
    // The view is the whole state. The 256 KiB frame cap is tighter than
    // the 1 MiB state budget. Count UTF-8 bytes before terminal escaping.
    let text = view.heading.len()
        + view.button.1.len()
        + view.rows.iter().map(|r| r.label.len()).sum::<usize>();
    let mut ids = [false; 256];
    ids[view.button.0 as usize] = true;
    (text <= 64 * 1024
        && view.rows.len() < 128
        && view.rows == source
        && view.selected == selected
        && source.iter().any(|r| r.id == selected)
        && source
            .iter()
            .all(|r| r.seconds > 0 && !std::mem::replace(&mut ids[r.id as usize], true))
        && present == request)
        .then_some(view)
}

impl Host {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::load(List::Fixture(0), script::Model::Native).expect("invalid built-in fixture")
    }

    pub fn live(&self) -> bool {
        !matches!(self.list, List::Fixture(_))
    }

    pub fn starting(&self) -> bool {
        #[cfg(feature = "media")]
        if let Some(player) = self
            .presenter
            .session
            .as_ref()
            .and_then(|s| s.player.as_ref())
        {
            return !player.started;
        }
        false
    }

    pub fn load(list: List, mut model: script::Model) -> Option<Self> {
        let (heading, source) = list.rows();
        let reply = model.step(None, Event::Open(&source, heading));
        let view = validate(reply, &source, source.first()?.id, None)?;
        Some(Self {
            model,
            list,
            source,
            view,
            generation: 0,
            pending: None,
            presenter: Presenter::default(),
            available: true,
            notice: "",
        })
    }

    fn open(&mut self, list: List) {
        self.close();
        let Some(mut next) = self
            .model
            .restart()
            .and_then(|model| Self::load(list, model))
        else {
            self.fail();
            return;
        };
        next.presenter.starts = self.presenter.starts;
        next.available = self.available;
        next.notice = self.notice;
        *self = next;
    }

    pub fn failed(&self) -> bool {
        self.source.is_empty()
    }

    fn fail(&mut self) {
        self.close();
        self.notice = "Application stopped";
    }

    // Detect death or unsolicited output even while waiting for consent.
    pub fn check_worker(&mut self) -> bool {
        #[cfg(feature = "component")]
        if !self.failed()
            && let script::Model::Component(worker) = &self.model
            && !worker.idle()
        {
            self.fail();
            return true;
        }
        false
    }

    pub fn close(&mut self) {
        #[cfg(feature = "component")]
        if let script::Model::Component(worker) = &mut self.model {
            worker.stop();
        }
        self.pending = None;
        self.presenter.session = None;
        self.source.clear();
        self.generation += 1;
    }

    pub fn confirming(&self) -> bool {
        self.pending.is_some()
    }

    fn activation(&self) -> Activation {
        Activation {
            generation: self.generation,
            control: self.view.button.0,
            item: self.view.current().item,
        }
    }

    // Consume this generation even on failure. Approval belongs only to
    // the validated proposal and is taken once, including on denial.
    fn commit(&mut self, reply: Option<Reply>, selected: u8, activation: Option<Activation>) {
        if activation.is_some_and(|a| a != self.activation()) {
            return;
        }
        self.generation += 1;
        self.pending = None;
        let view = validate(reply, &self.source, selected, activation.map(|a| a.item));
        let Some(view) = view.filter(|v| v.button == self.view.button) else {
            self.fail();
            return;
        };
        self.view = view;
        if activation.is_some() {
            if self.available {
                self.pending = Some(self.activation());
            } else {
                self.notice = "Presenter unavailable";
            }
        }
    }

    fn activate(&mut self, action: Activation) {
        if self.presenter.session.is_some() || self.confirming() || action != self.activation() {
            return;
        }
        let reply = self
            .model
            .step(Some(&self.view), Event::Activate(action.control));
        self.commit(reply, self.view.selected, Some(action));
    }

    fn decide(&mut self, approved: bool) {
        let Some(action) = self.pending.take() else {
            self.notice = "Choose Play first";
            return;
        };
        if !approved {
            self.notice = "Denied";
        } else if !self.available
            || action != self.activation()
            || !self.source.iter().any(|row| row.item == action.item)
        {
            self.notice = "Request expired";
        } else {
            #[cfg(feature = "media")]
            if self.live() {
                self.start_media(None);
                return;
            }
            let id = self.presenter.start(action.item);
            self.feedback(Event::Playback(id, Playback::Playing));
        }
    }

    #[cfg(feature = "media")]
    fn start_media(&mut self, target: Option<u32>) {
        let List::Media(files) = &self.list else {
            return;
        };
        match crate::media::Player::launch(&files[self.view.index()], target) {
            Ok(player) => {
                self.presenter.session = Some(Session {
                    id: fresh_id(),
                    item: self.view.current().item,
                    position: target.unwrap_or(0),
                    paused: false,
                    player: Some(player),
                });
            }
            Err(_) => self.notice = "Presenter unavailable",
        }
    }

    #[cfg(any(feature = "media", feature = "tui"))]
    pub fn poll(&mut self) -> bool {
        if self.check_worker() {
            return true;
        }
        #[cfg(feature = "media")]
        if self.live()
            && let Some(session) = &mut self.presenter.session
        {
            use crate::media::Update;
            let id = session.id;
            let player = session.player.as_mut().unwrap();
            match player.poll(self.view.current().seconds) {
                Ok(None) => return false,
                Ok(Some(Update::Playing(pos))) => {
                    session.position = pos;
                    if !player.started || session.paused {
                        if !player.started && !player.seeking {
                            self.presenter.starts += 1;
                        }
                        player.started = true;
                        self.feedback(Event::Playback(id, Playback::Playing));
                    }
                }
                Ok(Some(Update::Paused(pos))) => {
                    session.position = pos;
                    self.feedback(Event::Playback(id, Playback::Paused));
                }
                Ok(Some(Update::Ended)) => self.feedback(Event::Playback(id, Playback::Ended)),
                Ok(Some(Update::Closed)) => self.feedback(Event::Playback(id, Playback::Stopped)),
                Err(_) => {
                    self.feedback(Event::Playback(id, Playback::Stopped));
                    if !self.failed() {
                        self.notice = "Playback unavailable";
                    }
                }
            }
            return true;
        }
        false
    }

    fn feedback(&mut self, event: Event<'_>) {
        let Event::Playback(id, state) = event else {
            return;
        };
        let Some(session) = self.presenter.session.as_mut() else {
            return;
        };
        if session.id != id || session.item != self.view.current().item {
            return;
        }
        match state {
            Playback::Playing => session.paused = false,
            Playback::Paused => session.paused = true,
            Playback::Stopped | Playback::Ended => {
                self.presenter.session = None;
                self.notice = if state == Playback::Ended {
                    "Ended"
                } else {
                    "Stopped"
                };
            }
        }
        let reply = self.model.step(Some(&self.view), event);
        self.commit(reply, self.view.selected, None);
    }

    fn select(&mut self, index: usize) {
        let Some(row) = self.view.rows.get(index) else {
            self.notice = "Unknown row";
            return;
        };
        let reply = self.model.step(Some(&self.view), Event::Select(row.id));
        self.commit(reply, row.id, None);
    }

    pub fn handle(&mut self, action: Action) {
        use Action::*;
        self.check_worker();
        if self.failed() && !matches!(action, Refresh | Exit) {
            return;
        }
        if action == Redraw {
            return;
        }
        self.notice = "";
        match action {
            Exit => self.close(),
            Switch | ToggleAvailability if self.live() => {
                self.notice = "Unavailable during local playback"
            }
            Switch => match self.list {
                List::Fixture(i) => self.open(List::Fixture((i + 1) % FIXTURES.len())),
                #[cfg(feature = "media")]
                List::Media(_) => unreachable!(),
            },
            Refresh => {
                self.notice = if self.live() {
                    "Reopened local list"
                } else {
                    "New source revision"
                };
                self.open(self.list.clone());
            }
            ToggleAvailability => {
                self.generation += 1;
                self.pending = None;
                self.presenter.session = None;
                self.available = !self.available;
                self.notice = if self.available {
                    "Presenter ready"
                } else {
                    "Presenter unavailable"
                };
            }
            Decide(approved) => self.decide(approved),
            Stop if self.confirming() => self.decide(false),
            _ if self.confirming() => self.notice = "Answer yes or no",
            _ if self.presenter.session.is_some() => {
                let session = self.presenter.session.as_mut().unwrap();
                let id = session.id;
                #[cfg(feature = "media")]
                if let Some(player) = &mut session.player
                    && action != Stop
                {
                    let command = match action {
                        Seek(seconds)
                            if player.started && seconds < self.view.current().seconds =>
                        {
                            // Drop and reap the old playback pair before the
                            // replacement gets permission to read the same item.
                            self.feedback(Event::Playback(id, Playback::Stopped));
                            if !self.failed() {
                                self.notice = "";
                                self.start_media(Some(seconds));
                            }
                            return;
                        }
                        Pause if player.started && !session.paused => b'p',
                        Resume if session.paused => b'r',
                        _ => {
                            self.notice = "Invalid during playback";
                            return;
                        }
                    };
                    if player.command(command).is_err() {
                        self.feedback(Event::Playback(id, Playback::Stopped));
                    }
                    return;
                }
                let state = match action {
                    Pause if !session.paused => Playback::Paused,
                    Resume if session.paused => Playback::Playing,
                    Stop => Playback::Stopped,
                    Tick(seconds) if !session.paused => {
                        session.position = session.position.saturating_add(seconds);
                        if session.position < self.view.current().seconds {
                            return;
                        }
                        Playback::Ended
                    }
                    Tick(_) => return,
                    _ => {
                        self.notice = "Invalid during playback";
                        return;
                    }
                };
                self.feedback(Event::Playback(id, state));
            }
            Choose(i) => self.select(i),
            Previous => self.select(self.view.index().saturating_sub(1)),
            Next => self.select((self.view.index() + 1).min(self.view.rows.len() - 1)),
            Play => self.activate(self.activation()),
            _ => self.notice = "Unknown command",
        }
    }
}

#[cfg(test)]
mod tests;
