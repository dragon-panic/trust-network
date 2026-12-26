//! A chooser can inspect packages. Only the selected handler gets a worker.
use super::{
    Context, Desktop, Event, Overlay,
    library::{Operation, Permit, Revision},
    policy::{Action, Candidate, Verb},
    sandbox::{Entry, Input, Intent, Item, Outcome, Sandbox},
};
use crate::desktop::PageKind;

use super::observe::View;
use super::rules::{Answer, Rule};
use crate::media::screening::DeliveryAction;
use app_runtime::admission::Operation as Effect;
use trust_network::Signer;
use trust_network::activity::{Operation as Step, Rule as Basis};

struct DeliveryRequest {
    pub action: DeliveryAction,
    pub target: Item,
}

pub struct Request {
    caller: u64,
    context: Context,
    temporary: bool,
    pub action: Action,
    pub intent: Intent,
    pub input: Option<Revision>,
}

impl Request {
    fn modes(&self) -> &'static [&'static str] {
        if self.temporary {
            &["Just once"]
        } else {
            &["Just once", "Remember", "Always ask"]
        }
    }
}

pub struct Invocation {
    id: u64,
    caller: u64,
    handler: u64,
    context: Context,
    pub(super) action: Action,
    pub original: Option<Revision>,
}

pub struct Dialog {
    pub title: String,
    pub rows: Vec<String>,
    pub focus: usize,
    pub(super) language: &'static str,
    kind: Choice,
}

use super::management::controls::{Action as ManagementAction, Approval as ManagementApproval};

use super::managers::{Command as ManagerCommand, Target as PageTarget};
enum Choice {
    Inspector(Vec<super::inspector::Command>),
    Observations(View, Vec<u64>),
    Pause(Box<super::inspector::Pause>),
    Manager(Vec<ManagerCommand>),
    ClosePage(PageTarget),
    SwitchNetwork(String),
    Management(Box<ManagementApproval>),
    ReleaseMenu(Vec<ManagementAction>),
    Handler(Request, Vec<Candidate>),
    Defaults(Vec<Action>),
    Read(Operation),
    Save(Operation, String),
    List(u64),
    Return(u64, Revision),
    Pick(u64, Vec<Revision>),
    Recordings(u64),
    Session(u64, Option<Item>),
    DeliveryMenu(u64, Item),
    Screening(u64, DeliveryRequest, bool),
    Spend(u64, Item),
    Seek(u64, u32),
    Information,
    Permissions(Vec<super::review::Action>),
    Arrange(Vec<super::sidebar::Edit>),
    Rules(Vec<Rule>),
    RemoveRule(Box<Rule>),
    Items(Vec<trust_network::Address>),
    Publication(Box<super::publications::Prompt>),
    Channel(Box<super::channels::Prompt>),
    Commerce(u64, Box<super::commerce::Review>),
    Image(u64, app_runtime::selections::ImageRequest),
}

impl Dialog {
    pub(super) fn inspector_key(&self) -> Option<String> {
        if let Choice::Inspector(commands) = &self.kind
            && let Some(super::inspector::Command::Row(key, _)) = commands.get(self.focus)
        {
            return Some(key.clone());
        }
        None
    }

    pub(super) fn restore_inspector_focus(&mut self, index: usize, key: Option<String>) {
        if let Choice::Inspector(commands) = &self.kind {
            self.focus = if let Some(key) = key {
                commands
                    .iter()
                    .position(|c| matches!(c, super::inspector::Command::Row(k, _) if *k == key))
                    .unwrap_or(0)
            } else {
                index.min(self.rows.len().saturating_sub(1))
            };
        }
    }

    // Manager menus put actions first and read-only observations after them.
    pub(super) fn manager_actions(&self) -> Option<usize> {
        match &self.kind {
            Choice::Manager(commands) => Some(commands.len()),
            _ => None,
        }
    }

    // Only application permissions. Host choices, purchases, rule changes
    // and destructive actions remain with the participant.
    pub(super) fn playground_permission(&self) -> Option<&'static str> {
        use app_runtime::selections::ImageRequest;
        Some(match &self.kind {
            Choice::Read(_) => "Read text",
            Choice::Save(op, _) if op.resource.id == 0 => "Create text",
            Choice::Save(..) => "Revise text",
            Choice::List(_) => "List notes",
            Choice::Return(..) => "Return reference",
            Choice::Recordings(_) => "List recordings",
            Choice::Session(_, Some(_)) => "Play recording",
            Choice::Image(_, ImageRequest::Select) => "Open sample image",
            Choice::Image(_, ImageRequest::Preview(_)) => "Preview crop",
            Choice::Image(_, ImageRequest::SaveRecipe) => "Save crop recipe",
            Choice::Image(_, ImageRequest::ExportRendition) => "Export sample crop",
            Choice::Management(a) => return a.playground_permission(),
            Choice::Channel(p) => return p.playground_permission(),
            Choice::Publication(p) => return p.playground_permission(),
            _ => return None,
        })
    }

    fn wrap(rows: Vec<String>, graphical: bool) -> Vec<String> {
        if graphical {
            rows
        } else {
            rows.into_iter()
                .flat_map(|s| super::console::guest_rows(&s, 56))
                .collect()
        }
    }

    pub(super) fn reflow(&mut self, language: &str, region: &str, graphical: bool) -> bool {
        if self.approval() {
            self.focus = 0;
        }
        let (rows, actual) = match &self.kind {
            Choice::Publication(prompt) => {
                let Some((rows, actual)) = prompt.localized(language) else {
                    return false;
                };
                (rows.to_vec(), actual)
            }
            Choice::Commerce(_, review) => {
                let es = language == "es";
                (review.rows(es, region), if es { "es" } else { "en" })
            }
            _ => return false,
        };
        self.language = actual;
        self.title = if actual == "es" {
            "Aprobación del host"
        } else {
            "Host approval"
        }
        .into();
        self.rows = Self::wrap(rows, graphical);
        actual == "es"
    }

    pub fn reviewed(&self, height: usize) -> bool {
        self.focus + height.saturating_sub(3) >= self.rows.len()
    }
    pub fn paused(&self) -> bool {
        matches!(self.kind, Choice::Pause(_))
    }

    pub fn approval(&self) -> bool {
        matches!(
            self.kind,
            Choice::SwitchNetwork(_)
                | Choice::Pause(_)
                | Choice::ClosePage(_)
                | Choice::Management(_)
                | Choice::Read(_)
                | Choice::RemoveRule(_)
                | Choice::Save(..)
                | Choice::List(_)
                | Choice::Return(..)
                | Choice::Recordings(..)
                | Choice::Session(..)
                | Choice::Screening(..)
                | Choice::Spend(..)
                | Choice::Seek(..)
                | Choice::Commerce(..)
                | Choice::Image(..)
                | Choice::Channel(_)
                | Choice::Publication(_)
        )
    }
}

impl Desktop {
    pub(super) fn reflow_review(&mut self) {
        if let Some(Overlay::Dialog(d)) = &mut self.overlay
            && d.approval()
        {
            self.scroll = 0;
            d.reflow(
                self.languages.host(),
                self.languages.region(),
                self.graphical,
            );
        }
    }

    pub(super) fn review_pause(&mut self, pause: super::inspector::Pause) {
        self.dialog(
            "Before privileged work".into(),
            pause.rows(),
            Choice::Pause(Box::new(pause)),
        );
    }

    pub(super) fn review_commerce(&mut self, request: super::commerce::Review) {
        if let Some(stop) = self.pause_purchase(&request) {
            return self.review_pause(stop.with_purchase(request));
        }
        self.review_terms(request);
    }

    pub(super) fn review_terms(&mut self, request: super::commerce::Review) {
        self.dialog(
            "Host approval".into(),
            Vec::new(),
            Choice::Commerce(self.page.instance, Box::new(request)),
        );
        self.reflow_review();
    }

    pub(super) fn review_image(
        &mut self,
        request: app_runtime::selections::ImageRequest,
        rows: Vec<String>,
    ) {
        self.dialog(
            "Host approval".into(),
            rows,
            Choice::Image(self.page.instance, request),
        );
    }

    pub(super) fn review_channel(&mut self, prompt: super::channels::Prompt, rows: Vec<String>) {
        self.dialog(
            "Host approval".into(),
            rows,
            Choice::Channel(Box::new(prompt)),
        );
    }

    pub(super) fn review_publication(
        &mut self,
        prompt: super::publications::Prompt,
        mut rows: Vec<String>,
    ) {
        if prompt.directory() {
            if self
                .operation_key(Step::Discover)
                .and_then(|key| self.library.rules.ticket(key))
                .is_err()
            {
                return self.decline_publication(prompt);
            }
            rows.push("B blocks Directory reads for this release".into());
        }
        self.dialog(
            "Host approval".into(),
            rows,
            Choice::Publication(Box::new(prompt)),
        );
        self.reflow_review();
    }

    pub(super) fn information(&mut self, title: &str, rows: Vec<String>) {
        self.dialog(title.into(), rows, Choice::Information);
    }

    pub(super) fn inspector_dialog(
        &mut self,
        title: String,
        rows: Vec<String>,
        actions: Vec<super::inspector::Command>,
        focus: usize,
    ) {
        self.dialog(title, rows, Choice::Inspector(actions));
        if let Some(Overlay::Dialog(d)) = &mut self.overlay {
            d.focus = focus;
        }
    }

    pub(super) fn manager_menu(
        &mut self,
        title: &str,
        choices: Vec<(String, ManagerCommand)>,
        info: Vec<String>,
    ) {
        let (mut rows, commands): (Vec<_>, _) = choices.into_iter().unzip();
        rows.extend(Dialog::wrap(info, self.graphical));
        self.dialog(title.into(), rows, Choice::Manager(commands));
    }

    pub(super) fn confirm_network(&mut self, name: String, rows: Vec<String>) {
        self.dialog("Change network".into(), rows, Choice::SwitchNetwork(name));
    }

    pub(super) fn confirm_close(&mut self, target: PageTarget, rows: Vec<String>) {
        self.dialog("Close this page?".into(), rows, Choice::ClosePage(target));
    }

    pub(super) fn management_dialog(&mut self, approval: ManagementApproval, rows: Vec<String>) {
        self.dialog(
            "Host approval".into(),
            rows,
            Choice::Management(Box::new(approval)),
        );
    }

    pub(super) fn management_menu(&mut self, title: &str, actions: Vec<ManagementAction>) {
        let rows = actions.iter().map(ManagementAction::label).collect();
        self.dialog(title.to_owned(), rows, Choice::ReleaseMenu(actions));
    }

    fn dialog(&mut self, title: String, rows: Vec<String>, kind: Choice) {
        let rows = if matches!(
            kind,
            Choice::Manager(_)
                | Choice::Inspector(_)
                | Choice::Observations(..)
                | Choice::ReleaseMenu(_)
                | Choice::Handler(..)
                | Choice::Pick(..)
                | Choice::DeliveryMenu(..)
                | Choice::Defaults(..)
                | Choice::Items(_)
                | Choice::Rules(_)
                | Choice::Arrange(_)
                | Choice::Permissions(_)
                | Choice::Information
        ) {
            rows
        } else {
            Dialog::wrap(rows, self.graphical)
        };
        self.overlay = Some(Overlay::Dialog(Box::new(Dialog {
            title,
            rows,
            focus: 0,
            language: "en",
            kind,
        })));
    }

    pub fn preferences(&mut self) {
        let context = self.principal();
        let mut actions = vec![];
        let mut rows = vec![];
        for (action, pin) in self.profile.defaults_for(&context) {
            rows.push(format!(
                "Always ask: {:?} {} / {}",
                action.verb,
                action.schema,
                pin.label()
            ));
            actions.push(action.clone());
        }
        if rows.is_empty() {
            rows.push("No defaults. Back".into());
        }
        self.dialog(
            "Default applications".into(),
            rows,
            Choice::Defaults(actions),
        );
    }

    pub fn review_conflicts(&mut self) {
        let mut rows = self
            .library
            .work
            .as_ref()
            .and_then(|w| w.notes.as_ref())
            .map(|n| n.conflicts())
            .unwrap_or_default();
        if rows.is_empty() {
            rows.push("No competing saves".into());
        }
        self.dialog(
            "Private copies of submitted text".into(),
            rows,
            Choice::Information,
        );
    }

    pub(super) fn arrange_dialog(&mut self, title: &str, edits: Vec<super::sidebar::Edit>) {
        let rows = edits.iter().map(|edit| edit.label().to_owned()).collect();
        self.dialog(title.into(), rows, Choice::Arrange(edits));
    }

    pub(super) fn inspector_dialog_open(&self) -> bool {
        matches!(&self.overlay, Some(Overlay::Dialog(d)) if matches!(d.kind, Choice::Inspector(_)))
    }

    pub fn permissions(&mut self) {
        use super::review::Action::*;
        let actions = self.settings_actions();
        let mut rows: Vec<String> = actions
            .iter()
            .map(|action| match action {
                Activity(view) => view.title().into(),
                LastRequest => self
                    .last_permission
                    .as_ref()
                    .map(|r| format!("Last text request - {}", r.label()))
                    .unwrap_or_else(|| action.label().into()),
                _ => action.label().into(),
            })
            .collect();
        rows.push("Local rules cannot grant service rights".into());
        rows.push("Withdraw remote grants at the provider".into());
        self.dialog("Permissions".into(), rows, Choice::Permissions(actions));
    }

    pub(super) fn permission_selection(&mut self, action: super::review::Action) {
        use super::review::Action::*;
        let view = match action {
            Browse(section) => return self.open_permissions(section),
            Inspect => return self.open_system(super::inspector::Route::Permissions),
            LastRequest => {
                if let Some(request) = &self.last_permission {
                    self.dialog(
                        "Last text request".into(),
                        request.rows(self),
                        Choice::Information,
                    );
                }
                return;
            }
            Trust => return self.open_system(super::inspector::Route::Trust),
            Rules => {
                let Ok(rules) = self.library.rules.list(&self.principal()) else {
                    self.notice = "Rules unavailable";
                    return;
                };
                let mut rows: Vec<_> = rules.iter().map(Rule::label).collect();
                if rows.is_empty() {
                    rows.push("No active rules".into());
                }
                return self.dialog(
                    "Local rules - select to review".into(),
                    rows,
                    Choice::Rules(rules),
                );
            }
            Activity(view) => view,
        };
        let title = view.title();
        let rows = match view {
            View::Items => {
                let items = self.library.items();
                if !items.is_empty() {
                    let rows = items.iter().map(ToString::to_string).collect();
                    return self.dialog(title.into(), rows, Choice::Items(items));
                }
                vec!["No item observations available".into()]
            }
            View::Sessions => self.activity.current(self.context),
            _ => return self.activity_summary(view),
        };
        self.dialog(format!("Activity - {title}"), rows, Choice::Information);
    }

    fn activity_summary(&mut self, view: View) {
        let mut ids = Vec::new();
        let rows = self.library.review_entries(view, &mut ids);
        self.dialog(
            format!("Activity - {}", view.title()),
            rows,
            Choice::Observations(view, ids),
        );
    }

    // A collection choice is available only to a live editor that requested
    // all four operations. A picker or an editor with one item stays narrow.
    fn notes_key(&self, kind: &Choice) -> Option<super::rules::Key> {
        let guest = self.page.guest.as_ref()?;
        if !matches!(kind, Choice::Read(_) | Choice::List(_) | Choice::Save(..)) {
            return None;
        }
        if ![
            Effect::ListItems,
            Effect::ReadText,
            Effect::CreateText,
            Effect::ReviseText,
        ]
        .into_iter()
        .all(|op| self.permits(op))
        {
            return None;
        }
        let key = match kind {
            Choice::List(id) if *id == self.page.instance => {
                self.library.list_key(&guest.pin, self.context)
            }
            Choice::Read(op) | Choice::Save(op, _)
                if op.instance == self.page.instance
                    && op.context == self.context
                    && op.package == guest.pin =>
            {
                self.library.key(op).ok()?
            }
            _ => return None,
        };
        key.notes_scope().then_some(key)
    }

    fn notes_actions(key: &super::rules::Key) -> [(&'static str, &'static str); 3] {
        [
            if matches!(key.operation, Step::List | Step::Read) {
                ("notes-read", "A  Always list and read all notes")
            } else {
                ("notes-write", "W  Always create and revise notes")
            },
            (
                "notes-both",
                "C  Always list, read, create and revise notes",
            ),
            ("notes-block", "D  Block all notes access at every provider"),
        ]
    }

    pub(super) fn notes_choices(&self) -> Vec<(&'static str, &'static str)> {
        if let Some(Overlay::Dialog(dialog)) = &self.overlay
            && let Some(key) = self.notes_key(&dialog.kind)
        {
            return Self::notes_actions(&key).to_vec();
        }
        Vec::new()
    }

    fn text_dialog(&mut self, mut rows: Vec<String>, kind: Choice) {
        if let Some(key) = self.notes_key(&kind) {
            rows.push("Remember access to all notes for this app and persona".into());
            rows.push(match key.provider {
                Some(p) => format!("For this IDS only    {}", p.id),
                None => "Use the IDS verified by this request.".into(),
            });
            if !self.graphical {
                rows.extend(Self::notes_actions(&key).map(|(_, caption)| caption.into()));
            }
        }
        self.dialog("Host approval".into(), rows, kind);
    }

    pub fn decide_dialog(&mut self, mut d: Dialog, event: Event) {
        if d.approval() {
            let basis = match event {
                Event::Rule(answer) => answer.basis(),
                _ => Basis::Once,
            };
            let mut first_use = None;
            let yes = match event {
                Event::Rule(answer) if answer.notes() => {
                    let Some(key) = self.notes_key(&d.kind) else {
                        return self.refuse("Rule unavailable");
                    };
                    let allow = answer != Answer::NotesBlock;
                    if allow && key.provider.is_none() {
                        // A failed or denied first request grants no authority.
                        first_use = Some((key, answer));
                    } else if self.library.rules.choose(key, answer).is_err() {
                        return self.refuse("Rule unavailable");
                    }
                    allow
                }
                Event::Rule(answer) => {
                    if answer == Answer::Block {
                        let step = match &d.kind {
                            Choice::Commerce(id, r)
                                if self.page.instance == *id && r.purchase() =>
                            {
                                Some(Step::Purchase)
                            }
                            Choice::Publication(p) if p.directory() => Some(Step::Discover),
                            _ => None,
                        };
                        if let Some(step) = step {
                            if self
                                .operation_key(step)
                                .and_then(|key| self.library.rules.choose(key, answer))
                                .is_err()
                            {
                                return self.refuse("Rule unavailable");
                            }
                            return self.decide_dialog(d, Event::Answer(false));
                        }
                    }
                    let op = match &d.kind {
                        Choice::Read(op) | Choice::Save(op, _) if op.resource.id != 0 => op,
                        _ => {
                            self.overlay = Some(Overlay::Dialog(Box::new(d)));
                            return;
                        }
                    };
                    let allowed = matches!(answer, Answer::Session | Answer::Remember);
                    if self.page.instance != op.instance
                        || self.context != op.context
                        || !self
                            .page
                            .guest
                            .as_ref()
                            .is_some_and(|g| g.pin == op.package)
                        || self
                            .library
                            .key(op)
                            .and_then(|key| self.library.rules.choose(key, answer))
                            .is_err()
                    {
                        return self.refuse("Rule unavailable");
                    }
                    allowed
                }
                Event::Next | Event::Previous => {
                    d.focus = if matches!(event, Event::Next) {
                        (d.focus + 1).min(d.rows.len().saturating_sub(1))
                    } else {
                        d.focus.saturating_sub(1)
                    };
                    self.overlay = Some(Overlay::Dialog(Box::new(d)));
                    return;
                }
                Event::Answer(yes) => yes,
                Event::Back => false,
                _ => {
                    self.overlay = Some(Overlay::Dialog(Box::new(d)));
                    return;
                }
            };
            match d.kind {
                Choice::Pause(pause) => self.resume_pause(*pause, yes),
                Choice::SwitchNetwork(name) => {
                    if yes {
                        self.switch_network(&name);
                    } else {
                        self.notice = "Kept the current network";
                    }
                }
                Choice::ClosePage(target) => {
                    if yes {
                        self.manager_command(ManagerCommand::Close(target));
                    } else {
                        self.notice = "Page kept open";
                    }
                }
                Choice::Management(request) => self.finish_management(*request, yes),
                Choice::Channel(prompt) => self.decide_channel(*prompt, yes),
                Choice::RemoveRule(rule) => {
                    if yes {
                        self.notice = if self.library.rules.remove(*rule).is_ok() {
                            "Local rule removed"
                        } else {
                            "Rule unavailable"
                        };
                    }
                }
                Choice::Read(op) => self.read(op.clone(), op.decide(yes), basis),
                Choice::Recordings(id) if yes && self.page.instance == id => self.recordings(),
                Choice::Session(id, item) if yes && self.page.instance == id => {
                    self.start_session(item)
                }
                Choice::Screening(id, request, paid) if yes && self.page.instance == id => {
                    self.screening(request, paid)
                }
                Choice::Spend(id, item) if yes && self.page.instance == id => {
                    self.begin_session(Some(item))
                }
                Choice::Seek(instance, target) if yes => self.approved_seek(instance, target),
                Choice::Commerce(id, request) if id == self.page.instance => {
                    self.decide_commerce(*request, yes)
                }
                Choice::Image(id, request) if id == self.page.instance && yes => {
                    self.accept_image(request)
                }
                Choice::Publication(prompt) if yes => self.accept_publication(*prompt),
                Choice::Publication(prompt) => self.decline_publication(*prompt),
                Choice::List(instance) if instance == self.page.instance => {
                    self.list(yes, basis, None)
                }
                Choice::Save(op, text) => self.save(op.clone(), text, op.decide(yes), basis),
                Choice::Return(id, r)
                    if self.page.invocation.as_ref().is_some_and(|v| v.id == id) =>
                {
                    if yes && (r.schema != "text/plain" || self.permits(Effect::ReturnReference)) {
                        self.resume(Ok(r));
                    } else {
                        self.resume(Err("Denied"));
                    }
                }
                _ => self.refuse("Denied"),
            }
            if let Some((mut key, answer)) = first_use
                && let Some(provider) = self
                    .library
                    .work
                    .as_ref()
                    .and_then(|w| w.notes.as_ref())
                    .and_then(|n| n.provider())
            {
                key.provider = Some(provider);
                if self.library.rules.choose(key, answer).is_err() {
                    self.notice = "Could not remember notes access";
                }
            }
            return;
        }
        match event {
            Event::Enter => match d.kind {
                Choice::Inspector(ref commands) => {
                    if let Some(command) = commands.get(d.focus) {
                        self.inspect_command(command.clone());
                    } else {
                        self.overlay = Some(Overlay::Dialog(Box::new(d)));
                    }
                }
                Choice::Manager(ref commands) => {
                    if let Some(command) = commands.get(d.focus) {
                        self.manager_command(*command);
                    } else {
                        self.overlay = Some(Overlay::Dialog(Box::new(d)));
                    }
                }
                Choice::ReleaseMenu(actions) => {
                    if let Some(action) = actions.into_iter().nth(d.focus) {
                        self.confirm_management(action);
                    }
                }
                Choice::Handler(req, candidates) => {
                    let modes = req.modes().len();
                    if let Some(c) = candidates.get(d.focus / modes) {
                        self.dispatch(req, c, d.focus % modes);
                    } else {
                        self.refuse("Cancelled");
                    }
                }
                Choice::Defaults(actions) => {
                    if let Some(action) = actions.get(d.focus) {
                        self.notice = if self
                            .profile
                            .remember(self.principal(), action.clone(), None)
                            .is_ok()
                        {
                            "Always ask"
                        } else {
                            "Cannot save preference"
                        };
                    }
                }
                Choice::DeliveryMenu(id, target) if self.page.instance == id => {
                    let action = match d.focus {
                        0 => return self.approve_session(Some(target)),
                        1 => DeliveryAction::Quote,
                        2 => DeliveryAction::Admit,
                        3 => DeliveryAction::Status,
                        4 => DeliveryAction::Reconcile,
                        _ => return self.refuse("Cancelled"),
                    };
                    self.ask_screening(DeliveryRequest { action, target });
                }
                Choice::Rules(rules) => {
                    if let Some(rule) = rules.into_iter().nth(d.focus) {
                        self.dialog(
                            "Remove this local rule?".into(),
                            rule.details(),
                            Choice::RemoveRule(Box::new(rule)),
                        );
                    }
                }
                Choice::Permissions(actions) => {
                    if let Some(action) = actions.get(d.focus) {
                        self.permission_selection(*action);
                    }
                }
                Choice::Arrange(edits) => {
                    if let Some(edit) = edits.get(d.focus) {
                        self.edit_sidebar(*edit);
                    }
                }
                Choice::Items(items) => {
                    if let Some(id) = items.get(d.focus) {
                        self.activity_summary(View::Item(*id));
                    }
                }
                Choice::Observations(view, ids) => {
                    use super::inspector::{Command, Filter};
                    let filter = match view {
                        View::Item(id) => Filter::Item(id),
                        View::All => Filter::All,
                        _ => Filter::Review(view),
                    };
                    self.open_activity(filter);
                    if let Some(i) = d.focus.checked_sub(d.rows.len() - ids.len())
                        && let Some(&sequence) = ids.get(i)
                    {
                        self.overlay = None;
                        self.inspect_command(Command::Select(sequence));
                    }
                }
                Choice::Information => (),
                Choice::Pick(instance, items) if self.page.instance == instance => {
                    if let Some(r) = items.get(d.focus) {
                        self.deliver(r.clone());
                    } else {
                        self.refuse("Cancelled");
                    }
                }
                _ => self.refuse("Denied"),
            },
            Event::Back if matches!(d.kind, Choice::Inspector(_)) => {
                self.inspect_command(super::inspector::Command::Back);
            }
            Event::Back => {
                if matches!(
                    d.kind,
                    Choice::Handler(..) | Choice::Pick(..) | Choice::DeliveryMenu(..)
                ) {
                    self.refuse("Cancelled");
                }
            }
            _ => {
                if matches!(event, Event::Next | Event::Previous) {
                    d.focus = super::cycle(d.focus, d.rows.len(), matches!(event, Event::Next));
                }
                self.overlay = Some(Overlay::Dialog(Box::new(d)));
            }
        }
    }

    pub fn refuse(&mut self, reason: &'static str) {
        self.notice = reason;
        if self.page.guest.as_ref().is_some_and(Sandbox::waiting) {
            self.send(false, Input::Reply(Outcome::Refused(reason.into())));
        }
    }

    pub fn resolve(&mut self, intent: Intent, input: Option<Revision>, override_default: bool) {
        let Some(action) = Action::parse(&intent) else {
            return self.refuse("Denied");
        };
        if input.is_some() != intent.input.is_some()
            || input
                .as_ref()
                .is_some_and(|r| r.schema != action.schema || r.owner != self.context)
        {
            return self.refuse("Denied");
        }
        let Some(dir) = &self.packages else {
            return self.refuse("Unavailable");
        };
        let candidates: Vec<_> = self
            .discover(dir)
            .into_iter()
            .filter_map(|app| Candidate::matches(app, &action, &self.features()))
            .collect();
        let temporary = self
            .page
            .guest
            .as_ref()
            .is_some_and(|g| g.pin.is_run_once());
        let remembered = if temporary {
            None
        } else {
            self.profile.default_for(&self.principal(), &action)
        };
        if action.verb == Verb::Pick && candidates.is_empty() && remembered.is_none() {
            return self.pick(&action.schema);
        }
        let request = Request {
            temporary,
            action,
            intent,
            input,
            context: self.context,
            caller: self.page.instance,
        };
        if !override_default
            && let Some(pin) = remembered
            && let Some(c) = candidates.iter().find(|c| &c.pin == pin)
        {
            return self.dispatch(request, c, 0);
        }
        let mut title = format!(
            "Open with / {:?} {} / {}",
            request.action.verb, request.action.schema, request.intent.scope
        );
        if remembered.is_some() && !override_default {
            title = "Handler changed or missing. Choose again".into();
        }
        let mut rows = vec![];
        for c in &candidates {
            for mode in request.modes() {
                let mut label = format!("{mode}  {}", c.pin.label());
                if !c.missing.is_empty() {
                    label.push_str(&format!("  unavailable: {}", c.missing.join(", ")));
                }
                rows.push(label);
            }
        }
        if rows.is_empty() {
            return self.refuse("Unavailable");
        }
        rows.push("Cancel".into());
        self.dialog(title, rows, Choice::Handler(request, candidates));
    }

    fn dispatch(&mut self, req: Request, c: &Candidate, mode: usize) {
        if self.context != req.context
            || self.page.instance != req.caller
            || mode >= req.modes().len()
        {
            return;
        }
        let Some(dir) = &self.packages else {
            return self.refuse("Unavailable");
        };
        let Ok(app) = self.selected(dir, &c.pin) else {
            return self.refuse("Unavailable");
        };
        if mode != 0
            && self
                .profile
                .remember(
                    self.principal(),
                    req.action.clone(),
                    (mode == 1).then(|| c.pin.clone()),
                )
                .is_err()
        {
            return self.refuse("Failed");
        }
        let intent = req.intent;
        let id = self.next_invocation;
        self.next_invocation += 1;
        let Ok(guest) = self.start_guest(app, vec![], Some((intent, req.input.clone()))) else {
            self.refuse("Failed");
            if let Some(reason) = self.capacity.last_refusal {
                self.notice = reason;
            }
            return;
        };
        if guest.pin != c.pin {
            return self.refuse("Failed");
        }
        let trace = self
            .library
            .action(self.page.guest.as_ref().map(|g| &g.pin), Step::Invoke)
            .with_page(req.caller);
        self.open(PageKind::Installed, &[]);
        trace.delivered_task(
            super::observe::guest(&c.pin),
            c.pin.release_digest(),
            self.page.instance,
            req.input.is_some(),
        );
        trace.finish(trust_network::activity::Outcome::Acknowledged);
        self.library.admission(&guest, self.page.instance);
        self.page.release = c.pin.app.clone();
        self.page.invocation = Some(Invocation {
            id,
            caller: req.caller,
            handler: self.page.instance,
            context: req.context,
            action: req.action,
            original: req.input.clone(),
        });
        self.page.guest = Some(guest);
        self.page.refresh();
    }

    fn permits(&self, effect: Effect) -> bool {
        self.page
            .guest
            .as_ref()
            .is_some_and(|guest| guest.waiting() && guest.permits(effect))
    }

    pub fn ask_read(&mut self, item: Item) {
        if !self.permits(Effect::ReadText) {
            return self.refuse("Denied");
        }
        let Some(resource) = self.page.resolve(&item) else {
            return self.refuse("Denied");
        };
        if item.schema != "text/plain"
            || resource.schema != item.schema
            || resource.owner != self.context
        {
            return self.refuse("Denied");
        }
        let op = Operation {
            instance: self.page.instance,
            context: self.context,
            package: self.page.guest.as_ref().unwrap().pin.clone(),
            resource: resource.clone(),
            verb: "read",
        };
        let mut rows = vec![
            op.package.label(),
            format!("{} / {}", self.labels().0, self.labels().1),
            format!(
                "Read text item {} revision {} once?",
                resource.id, resource.version
            ),
        ];
        match self.routine(&op, &mut rows) {
            Ok(None) => self.text_dialog(rows, Choice::Read(op)),
            Ok(Some((permit, basis))) => self.read(op, Some(permit), basis),
            Err(e) => self.read(op, None, super::rules::refusal(&e)),
        }
    }

    fn routine(
        &self,
        op: &Operation,
        rows: &mut Vec<String>,
    ) -> anyhow::Result<Option<(Permit, Basis)>> {
        let key = self.library.key(op)?;
        let ticket = self.library.rules.evaluate(key.clone())?;
        let automatic = ticket.map(|t| {
            let basis = t.automatic_basis();
            (op.clone().automatic(t), basis)
        });
        if op.resource.id == 0 {
            return Ok(automatic);
        }
        rows.extend(key.rows());
        if op.package.is_run_once() {
            rows.push("Y once / N deny".into());
            return Ok(None);
        }
        rows.push("Y once / N deny / S session / B block this operation".into());
        if self.library.work.is_some() {
            rows.push("R remember this operation / P block this IDS".into());
        }
        rows.push(if op.package.lineage.is_some() {
            "X block all text operations for this app and verified updates".into()
        } else {
            "X block this release for all text operations".into()
        });
        Ok(automatic)
    }
    fn read(&mut self, op: Operation, permit: Option<Permit>, basis: Basis) {
        let Some(g) = &self.page.guest else { return };
        if self.page.instance != op.instance
            || self.context != op.context
            || g.pin != op.package
            || !self.permits(Effect::ReadText)
            || !g.holds(&op.resource)
        {
            return self.refuse("Denied");
        }
        let trace = self.library.decision(
            self.page.instance,
            &op.package,
            Step::Read,
            Effect::ReadText,
            basis,
            permit.is_some(),
        );
        self.remember_permission(&op, &trace);
        let Some(permit) = permit else {
            return self.refuse("Denied");
        };
        let result = self.watch_activity("Reading text", |desk| {
            desk.library.read(permit, &op, &trace)
        });
        match result {
            Some(text) if self.permits(Effect::ReadText) => {
                let recipient = super::observe::guest(&op.package);
                let mut delivered = false;
                let byte_count = text.len();
                let notebook = self.permits(Effect::ListItems);
                let title = notebook.then(|| super::work::title(&text));
                self.send_checked(false, Input::Reply(Outcome::Content(text)), || {
                    delivered = true;
                    trace.delivered_text(recipient, byte_count);
                });
                if delivered
                    && self.page.instance == op.instance
                    && let Some(title) = title
                {
                    if self.page.invocation.is_none() {
                        self.page.text_revision = Some(op.resource.clone());
                    }
                    if let Some(w) = &self.library.work {
                        w.remember_title(&op.package, &op.resource, title);
                    }
                }
                self.library
                    .result(&trace, Some(Effect::ReadText), delivered);
            }
            _ => {
                self.library.result(&trace, Some(Effect::ReadText), false);
                self.refuse("Failed");
            }
        }
    }
}

impl Desktop {
    fn reference(&mut self, revision: Revision) -> Item {
        self.page
            .guest
            .as_mut()
            .unwrap()
            .bind(revision.schema.clone(), revision)
    }

    fn deliver(&mut self, r: Revision) {
        let item = self.reference(r);
        self.send(false, Input::Reply(Outcome::Completed(Some(item))));
    }

    pub fn invoke(&mut self, intent: Intent, manual: bool) {
        if self.page.invocation.is_some() {
            return self.refuse("Unavailable");
        }
        let input = intent
            .input
            .as_ref()
            .and_then(|i| self.page.resolve(i))
            .cloned();
        self.resolve(intent, input, manual);
    }

    fn pick(&mut self, schema: &str) {
        if self.library.work.is_some() && schema != "text/plain" {
            return self.refuse("Unavailable");
        }
        let owner = self.context;
        let items = match schema {
            "video/webm" => vec![Revision {
                owner,
                id: 1,
                version: self.activity.catalog_generation,
                schema: schema.into(),
            }],
            "text/plain" => {
                // The host sees these rows. The caller gets one chosen
                // reference without exercising ListItems itself.
                let trace = self.library.action(None, Step::List);
                let ticket = self
                    .page
                    .guest
                    .as_ref()
                    .map(|g| self.library.list_ticket(&g.pin, owner))
                    .transpose();
                let items = ticket
                    .ok()
                    .and_then(|t| self.library.list_for(owner, &trace, t.as_ref()));
                self.library.result(&trace, None, items.is_some());
                let Some(items) = items else {
                    return self.refuse("Unavailable");
                };
                items
            }
            "audio/ogg" => vec![Revision {
                owner,
                id: 101,
                version: 1,
                schema: schema.into(),
            }],
            "image/jpeg" => vec![Revision {
                owner,
                id: 102,
                version: 1,
                schema: schema.into(),
            }],
            _ => return self.refuse("Unavailable"),
        };
        let mut rows: Vec<_> = items
            .iter()
            .map(|r| match r.schema.as_str() {
                "video/webm" => "Local film fixture".into(),
                "audio/ogg" => format!("Trio recording r{}", r.version),
                "image/jpeg" => format!("Hall photograph r{}", r.version),
                _ => format!("Text {} r{}", r.id, r.version),
            })
            .collect();
        rows.push("Cancel".into());
        self.dialog(
            format!("Choose one reference for {}", self.page.release),
            rows,
            Choice::Pick(self.page.instance, items),
        );
    }

    // Only an explicit direct launch may use this signed hint. Do not route a
    // synthetic click through the general dispatcher or start an approval.
    pub(super) fn list_on_open(&mut self, button: u32) {
        let Some(guest) = self.page.guest.as_ref() else {
            return;
        };
        if !self.text
            || self.page.invocation.is_some()
            || guest.pin.is_run_once()
            || !guest.permits(Effect::ListItems)
            || !guest
                .controls()
                .iter()
                .any(|c| matches!(c, super::Control::Button((id, _)) if *id == button))
            || guest
                .controls()
                .iter()
                .filter_map(super::Control::editable)
                .any(|f| !f.value.is_empty())
        {
            return;
        }
        let key = self.library.list_key(&guest.pin, self.context);
        let Ok(Some(ticket)) = self.library.rules.evaluate(key) else {
            return;
        };
        match self.send(false, Input::Activate(button)) {
            Some(app_runtime::Effect::ListItems) => {
                self.list(true, ticket.automatic_basis(), Some(ticket))
            }
            Some(_) => self.refuse("Denied"),
            None => (),
        }
    }

    pub fn ask_list(&mut self) {
        if !self.permits(Effect::ListItems) || self.page.invocation.is_some() {
            return self.refuse("Denied");
        }
        let pin = &self.page.guest.as_ref().unwrap().pin;
        let key = self.library.list_key(pin, self.context);
        match self.library.rules.evaluate(key) {
            Ok(Some(ticket)) => return self.list(true, ticket.automatic_basis(), Some(ticket)),
            Err(e) => return self.list(false, super::rules::refusal(&e), None),
            Ok(None) => (),
        }
        self.text_dialog(
            vec![
                pin.label(),
                format!("{} / {}", self.labels().0, self.labels().1),
                "List personal text references once?".into(),
            ],
            Choice::List(self.page.instance),
        );
    }

    fn list(&mut self, yes: bool, basis: Basis, ticket: Option<super::rules::Ticket>) {
        if !self.permits(Effect::ListItems) {
            return self.refuse("Denied");
        }
        let pin = self.page.guest.as_ref().unwrap().pin.clone();
        let trace = self.library.decision(
            self.page.instance,
            &pin,
            Step::List,
            Effect::ListItems,
            basis,
            yes,
        );
        if !yes {
            return self.refuse("Denied");
        }
        let items = ticket
            .or_else(|| self.library.list_ticket(&pin, self.context).ok())
            .and_then(|t| {
                self.watch_activity("Listing notes", |desk| {
                    desk.library.list_for(desk.context, &trace, Some(&t))
                })
            });
        self.library
            .result(&trace, Some(Effect::ListItems), items.is_some());
        let Some(items) = items else {
            return self.refuse("Unavailable");
        };
        if !self.permits(Effect::ListItems) {
            return self.refuse("Denied");
        }
        let titles = self
            .library
            .work
            .as_ref()
            .and_then(|w| w.note_titles(&pin).ok())
            .unwrap_or_default();
        self.page.guest.as_mut().unwrap().revoke_all();
        self.page.text_revision = None;
        // Title hints are already newest first and scoped to this release.
        // Unfamiliar revisions keep provider order without reading their text.
        let mut ranked = Vec::new();
        for r in items.into_iter().take(32) {
            let mut label = format!("text {} r{}", r.id, r.version);
            let mut rank = titles.len();
            if let Some(digest) = self.library.work.as_ref().and_then(|w| w.note_digest(&r))
                && let Some(index) = titles.iter().position(|(key, _)| *key == digest)
            {
                label = format!("{}\n{label}", titles[index].1);
                rank = index;
            }
            ranked.push((
                rank,
                Entry {
                    label,
                    target: self.reference(r),
                },
            ));
        }
        ranked.sort_by_key(|(rank, _)| *rank);
        let entries = ranked.into_iter().map(|(_, entry)| entry).collect();
        self.send(false, Input::Reply(Outcome::Entries(entries)));
    }

    pub fn ask_save(&mut self, previous: Option<Item>, value: String) {
        if !self.permits(if previous.is_some() {
            Effect::ReviseText
        } else {
            Effect::CreateText
        }) {
            return self.refuse("Denied");
        }
        let target = match previous {
            None => None,
            Some(item) if item.schema == "text/plain" => {
                let Some(r) = self.page.resolve(&item) else {
                    return self.refuse("Denied");
                };
                Some(r.clone())
            }
            _ => return self.refuse("Denied"),
        };
        let expected = self.page.text_revision.as_ref().or_else(|| {
            self.page
                .invocation
                .as_ref()
                .and_then(|v| v.original.as_ref())
        });
        let fresh =
            target.is_none() && self.page.invocation.is_none() && self.permits(Effect::ListItems);
        if (!fresh && target.as_ref() != expected) || value.len() > 4000 {
            return self.refuse("Denied");
        }
        let resource = target.unwrap_or(Revision {
            owner: self.context,
            id: 0,
            version: 0,
            schema: "text/plain".into(),
        });
        let op = Operation {
            context: self.context,
            instance: self.page.instance,
            resource,
            package: self.page.guest.as_ref().unwrap().pin.clone(),
            verb: "write",
        };
        let description = if op.resource.id == 0 {
            "Create text once?".into()
        } else {
            format!(
                "Replace text {} r{} once?",
                op.resource.id, op.resource.version
            )
        };
        let mut rows = vec![
            op.package.label(),
            format!("{} / {}", self.labels().0, self.labels().1),
            description,
        ];
        if let Some(w) = &self.library.work {
            rows.push(format!("{} / notes / personal/note/1", w.place));
            rows.push("Inline text is readable by the IDS operator".into());
        }
        let escaped = format!("\"{}\"", value.escape_default());
        rows.extend(
            escaped
                .as_bytes()
                .chunks(54)
                .map(|part| String::from_utf8(part.to_vec()).unwrap()),
        );
        match self.routine(&op, &mut rows) {
            Ok(None) => self.text_dialog(rows, Choice::Save(op, value)),
            Ok(Some((permit, basis))) => self.save(op, value, Some(permit), basis),
            Err(e) => self.save(op, value, None, super::rules::refusal(&e)),
        }
    }

    fn save(&mut self, op: Operation, text: String, permit: Option<Permit>, basis: Basis) {
        let effect = if op.resource.id == 0 {
            Effect::CreateText
        } else {
            Effect::ReviseText
        };
        if self.context != op.context
            || self.page.instance != op.instance
            || !self.permits(effect)
            || !self
                .page
                .guest
                .as_ref()
                .is_some_and(|g| g.pin == op.package)
        {
            return self.refuse("Denied");
        }
        let trace = self.library.decision(
            self.page.instance,
            &op.package,
            Step::Save,
            effect,
            basis,
            permit.is_some(),
        );
        self.remember_permission(&op, &trace);
        let Some(permit) = permit else {
            return self.refuse("Denied");
        };
        let title = self
            .permits(Effect::ListItems)
            .then(|| super::work::title(&text));
        let result = self.watch_activity("Saving in Notes", |desk| {
            desk.library.save(permit, &op, text, &trace)
        });
        self.library.result(&trace, Some(effect), result.is_ok());
        match result {
            Ok(r) => {
                self.notice = "Service accepted";
                if let (Some(w), Some(title)) = (&self.library.work, title) {
                    w.remember_title(&op.package, &r, title);
                }
                self.page.text_revision = Some(r.clone());
                self.deliver(r);
            }
            Err(reason) => self.refuse(reason),
        }
    }

    pub fn ask_return(&mut self, item: Option<Item>) {
        let Some(v) = &self.page.invocation else {
            return self.back();
        };
        let Some(r) = item.and_then(|i| self.page.resolve(&i).filter(|r| r.schema == i.schema))
        else {
            return self.resume(Err("Failed"));
        };
        if r.owner != self.context
            || (r.schema == "text/plain" && !self.permits(Effect::ReturnReference))
            || r.schema != v.action.schema
            || !self.library.contains(r)
            || (v.action.verb != Verb::Pick && Some(r) != self.page.text_revision.as_ref())
        {
            return self.resume(Err("Denied"));
        }
        let Some(caller) = self.history.last() else {
            return self.resume(Err("Failed"));
        };
        self.dialog(
            "Host approval".into(),
            vec![
                format!("{} / {}", self.labels().0, self.labels().1),
                caller.guest.as_ref().unwrap().pin.label(),
                format!(
                    "Return {} {} revision {} as reference?",
                    if r.schema == super::files::SCHEMA {
                        "file"
                    } else {
                        "text"
                    },
                    r.id,
                    r.version
                ),
            ],
            Choice::Return(v.id, r.clone()),
        );
    }

    pub fn resume(&mut self, result: Result<Revision, &'static str>) {
        let Some(v) = self.page.invocation.take() else {
            return;
        };
        let Some(caller) = self.history.pop() else {
            return;
        };
        let bound = self.page.instance == v.handler
            && caller.instance == v.caller
            && v.context == self.context
            && caller.context == self.context
            && caller
                .guest
                .as_ref()
                .is_some_and(|g| g.waiting() && g.live());
        let sender = self.page.guest.as_ref().map(|guest| guest.pin.clone());
        let accepted = self.page.text_revision.take();
        let picked = v.action.verb == Verb::Pick
            && result
                .as_ref()
                .is_ok_and(|r| self.page.guest.as_ref().is_some_and(|g| g.holds(r)));
        self.page = caller;
        self.navigating = false;
        if !bound {
            return;
        }
        match result {
            Ok(r)
                if r.owner == v.context
                    && (picked || Some(&r) == accepted.as_ref())
                    && r.schema == v.action.schema
                    && self.library.contains(&r)
                    && match v.action.verb {
                        Verb::Pick => picked,
                        Verb::Create => v.original.is_none(),
                        Verb::Edit => v.original.is_some_and(|old| self.library.revises(&old, &r)),
                        _ => false,
                    } =>
            {
                let trace = self
                    .library
                    .action(sender.as_ref(), Step::Return)
                    .with_page(v.handler);
                let recipient = &self.page.guest.as_ref().unwrap().pin;
                let guest = super::observe::guest(recipient);
                let release = recipient.release_digest();
                let item = self.reference(r);
                let mut delivered = false;
                self.notice = "Reference returned";
                self.send_checked(false, Input::Reply(Outcome::Completed(Some(item))), || {
                    trace.delivered_task(guest, release, v.caller, true);
                    delivered = true;
                });
                self.library.result(&trace, None, delivered);
            }
            Ok(_) => self.refuse("Denied"),
            Err(reason) => self.refuse(reason),
        }
    }
}

impl Desktop {
    pub(super) fn principal(&self) -> super::policy::Principal {
        if let Some(work) = &self.library.work {
            return work
                .notes
                .as_ref()
                .map(|notes| notes.principal())
                .or_else(|| {
                    let files = work.files.as_ref()?;
                    let signer = files.signer.as_ref()?;
                    Some(super::policy::Principal::new(
                        files.network.issuer,
                        signer.id(),
                    ))
                })
                .unwrap_or(super::policy::Principal {
                    network: [0; 32],
                    subject: [0; 16],
                });
        }
        self.context.principal()
    }

    fn service_rows(&self, film: Option<&crate::media::Entry>) -> Vec<String> {
        let mut rows = vec![self.page.guest.as_ref().unwrap().pin.label()];
        if let Some(movie) = film {
            rows.extend([movie.label.clone(), format!("Edition {}", movie.edition())]);
        }
        rows.extend(self.activity.screening.as_ref().unwrap().review.clone());
        rows
    }

    fn ask_screening(&mut self, request: DeliveryRequest) {
        let Some(slot) = self
            .recording_slot(&request.target)
            .filter(|_| self.activity.screening.is_some())
        else {
            return self.refuse("Unavailable");
        };
        let mut rows = self.service_rows(Some(&self.activity.films[slot]));
        use DeliveryAction::*;
        rows.push(
            match request.action {
                Quote => "Show the delivery terms to this application?",
                Admit => "Request membership for this viewer and edition?",
                Status => "Check delivery balances and show totals to this application?",
                Reconcile => "Send saved receipts to clearing and show totals?",
            }
            .into(),
        );
        self.dialog(
            "Host approval".into(),
            rows,
            Choice::Screening(self.page.instance, request, false),
        );
    }

    fn screening(&mut self, request: DeliveryRequest, paid: bool) {
        let Some(slot) = self.recording_slot(&request.target) else {
            return self.refuse("Unavailable");
        };
        let film = &self.activity.films[slot];
        let Some(service) = &self.activity.screening else {
            return self.refuse("Unavailable");
        };
        if service.paid_membership && matches!(request.action, DeliveryAction::Admit) && !paid {
            self.dialog(
                "Buy this membership once?".into(),
                self.service_rows(Some(film)),
                Choice::Screening(self.page.instance, request, true),
            );
            return;
        }
        match service.perform(request.action, film) {
            Ok(message) => {
                self.send(false, Input::Reply(Outcome::Content(message)));
            }
            Err(_) => self.refuse("Unavailable"),
        }
    }

    pub fn ask_recordings(&mut self) {
        let rows = if let Some(service) = &self.activity.screening {
            let mut rows = self.service_rows(None);
            rows.push(
                if service.paid_membership {
                    "List the signed household offer?"
                } else {
                    "Identify the viewer to this catalog and list screenings?"
                }
                .into(),
            );
            rows
        } else {
            vec![
                self.page.guest.as_ref().unwrap().pin.label(),
                format!(
                    "List names and durations for {} selected recordings?",
                    self.activity.films.len()
                ),
            ]
        };
        self.dialog(
            "Host approval".into(),
            rows,
            Choice::Recordings(self.page.instance),
        );
    }

    fn recordings(&mut self) {
        if let Some(service) = &self.activity.screening {
            let Ok(films) = service.list() else {
                return self.refuse("Unavailable");
            };
            self.activity.films = films;
            self.activity.catalog_generation += 1;
        }
        let Some(guest) = self.page.guest.as_mut().filter(|g| g.live() && g.waiting()) else {
            return self.refuse("Failed");
        };
        guest.revoke_all();
        let rows = self
            .activity
            .films
            .iter()
            .enumerate()
            .map(|(i, film)| {
                let schema = "video/webm".to_owned();
                let target = guest.bind(
                    schema.clone(),
                    Revision {
                        owner: self.context,
                        id: 1 + i as u64,
                        version: self.activity.catalog_generation,
                        schema,
                    },
                );
                Entry {
                    target,
                    label: format!("{}  {}s", film.label, film.seconds),
                }
            })
            .collect();
        self.send(false, Input::Reply(Outcome::Entries(rows)));
    }

    // A catalog refresh must never retarget a handle held by a previous page.
    fn recording_slot(&self, item: &Item) -> Option<usize> {
        let r = self.page.resolve(item)?;
        let index = usize::try_from(r.id.checked_sub(1)?).ok()?;
        (r.owner == self.context
            && item.schema == "video/webm"
            && r.schema == item.schema
            && r.version == self.activity.catalog_generation
            && index < self.activity.films.len())
        .then_some(index)
    }

    pub fn request_session(&mut self, item: Option<Item>) {
        if let Some(target) = &item
            && self.activity.screening.is_some()
        {
            let Some(slot) = self.recording_slot(target) else {
                return self.refuse("Unavailable");
            };
            self.dialog(
                format!("Delivery / {}", self.activity.films[slot].label),
                [
                    "Play",
                    "Quote",
                    "Request admission",
                    "Delivery status",
                    "Reconcile receipts",
                ]
                .map(String::from)
                .into(),
                Choice::DeliveryMenu(self.page.instance, target.clone()),
            );
            return;
        }
        self.approve_session(item);
    }

    fn approve_session(&mut self, item: Option<Item>) {
        let description = if let Some(item) = &item {
            let Some(slot) = self.recording_slot(item) else {
                return self.refuse("Unavailable");
            };
            let film = &self.activity.films[slot];
            if film.metered() {
                let mut rows = self.service_rows(Some(film));
                rows.push(
                    "Disclose viewer and block requests to these suppliers for one play?".into(),
                );
                self.dialog(
                    "Host approval".into(),
                    rows,
                    Choice::Session(self.page.instance, Some(item.clone())),
                );
                return;
            }
            format!("Play {} for {} seconds once?", film.label, film.seconds)
        } else {
            "Start one test provider job for 60s, no fee?".to_owned()
        };
        self.dialog(
            "Host approval".into(),
            vec![
                self.page.guest.as_ref().unwrap().pin.label(),
                format!("{} / {}", self.labels().0, self.labels().1),
                description,
            ],
            Choice::Session(self.page.instance, item),
        );
    }

    fn start_session(&mut self, item: Option<Item>) {
        if let Some(item) = item.as_ref()
            && self.activity.screening.is_some()
        {
            let Some(slot) = self.recording_slot(item) else {
                return self.refuse("Unavailable");
            };
            let mut rows = self.service_rows(Some(&self.activity.films[slot]));
            rows.push("A fresh order can cost more after an interrupted delivery.".into());
            self.dialog(
                "Authorize delivery charges for one play?".into(),
                rows,
                Choice::Spend(self.page.instance, item.clone()),
            );
        } else {
            self.begin_session(item);
        }
    }

    pub(super) fn ask_seek(&mut self, instance: u64, target: u32, film: &crate::media::Entry) {
        let mut rows = vec![film.label.clone(), format!("Edition {}", film.edition())];
        rows.extend(self.activity.screening.as_ref().unwrap().review.clone());
        rows.push(format!(
            "Seek to {target}s with the same suppliers? A fresh delivery can incur another charge."
        ));
        self.dialog(
            "Authorize delivery charges for this seek?".into(),
            rows,
            Choice::Seek(instance, target),
        );
    }

    fn begin_session(&mut self, item: Option<Item>) {
        let accepted = if let Some(item) = item {
            self.recording_slot(&item).is_some_and(|slot| {
                self.activity
                    .present(&self.page, super::activity::Selection::Catalog(slot))
            })
        } else {
            let accepted = self
                .activity
                .provider
                .as_mut()
                .is_some_and(|p| p.start(self.context));
            self.activity.remember_job(
                self.context,
                if accepted {
                    "Provider accepted job"
                } else {
                    "Job start unconfirmed"
                },
            );
            let trace = self
                .library
                .action(self.page.guest.as_ref().map(|g| &g.pin), Step::StartJob)
                .with_page(self.page.instance);
            trace.finish(trust_network::activity::Outcome::Simulated);
            accepted
        };
        if accepted {
            self.send(false, Input::Reply(Outcome::Completed(None)));
        } else {
            self.refuse("Failed");
        }
    }
}

#[test]
fn playground_answers_depend_on_the_typed_action_only() {
    let classify = |kind| {
        Dialog {
            title: "Host approval".into(),
            rows: vec!["Private details".into()],
            focus: 0,
            language: "en",
            kind,
        }
        .playground_permission()
    };
    assert_eq!(classify(Choice::List(1)), Some("List notes"));
    assert_eq!(classify(Choice::Recordings(1)), Some("List recordings"));
    for choice in [
        Choice::Session(1, None),
        Choice::SwitchNetwork(String::new()),
        Choice::Pick(1, vec![]),
        Choice::Permissions(vec![]),
        Choice::Manager(vec![]),
        Choice::Information,
    ] {
        assert_eq!(classify(choice), None);
    }
}
