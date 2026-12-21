//! A chooser can inspect packages. Only the selected handler gets a worker.
use super::{
    Context, Desktop, Event, Overlay, PERSONAS, PLACES,
    library::{Operation, Revision},
    policy::{Action, Candidate, Verb},
    sandbox::{Entry, Input, Intent, Item, Outcome, Sandbox},
};

const HANDLERS: &[&str] = &["Notes", "Quill"];

pub struct Request {
    caller: u64,
    context: Context,
    pub action: Action,
    pub intent: Intent,
    pub input: Option<Revision>,
}

pub struct Invocation {
    id: u64,
    caller: u64,
    handler: u64,
    context: Context,
    action: Action,
    pub original: Option<Revision>,
}

pub struct Dialog {
    pub title: String,
    pub rows: Vec<String>,
    pub focus: usize,
    kind: Choice,
}

enum Choice {
    Handler(Request, Vec<Candidate>),
    Defaults(Vec<Action>),
    Read(Operation),
    Save(Operation, String),
    List(u64),
    Return(u64, Revision),
    Pick(u64, Vec<Revision>),
    Session(u64, Option<Item>),
    Information,
    Disclose(u64, Revision),
    Publish(Box<Preview>),
}

impl Dialog {
    pub fn reviewed(&self, height: usize) -> bool {
        self.focus + height.saturating_sub(3) >= self.rows.len()
    }
    pub fn approval(&self) -> bool {
        matches!(
            self.kind,
            Choice::Read(_)
                | Choice::Save(..)
                | Choice::List(_)
                | Choice::Return(..)
                | Choice::Disclose(..)
                | Choice::Session(..)
                | Choice::Publish(_)
        )
    }
}

impl Desktop {
    fn dialog(&mut self, title: String, rows: Vec<String>, kind: Choice) {
        let rows = if matches!(
            kind,
            Choice::Handler(..) | Choice::Pick(..) | Choice::Defaults(..) | Choice::Information
        ) {
            rows
        } else {
            rows.into_iter()
                .flat_map(|s| {
                    let mut lines = vec![];
                    let mut rest = s.as_str();
                    while !rest.is_empty() {
                        let n = rest.char_indices().nth(56).map_or(rest.len(), |(i, _)| i);
                        lines.push(rest[..n].to_owned());
                        rest = &rest[n..];
                    }
                    lines
                })
                .collect()
        };
        self.overlay = Some(Overlay::Dialog(Box::new(Dialog {
            title,
            rows,
            focus: 0,
            kind,
        })));
    }

    pub fn preferences(&mut self) {
        let context = self.principal();
        let mut actions = vec![];
        let mut rows = vec![];
        for verb in [Verb::Edit, Verb::Create, Verb::View, Verb::Pick] {
            let action = Action {
                verb,
                schema: "text/plain".into(),
            };
            if let Some(pin) = self.profile.default_for(&context, &action) {
                rows.push(format!("Always ask: {verb:?} text / {}", pin.label()));
                actions.push(action);
            }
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

    pub fn permissions(&mut self) {
        let mut rows = vec!["One use only. No active grants".into()];
        if let Some(last) = &self.last_permission
            && last.context == self.context
        {
            rows.push(format!("Last request: {}", last.package.label()));
            rows.push(format!(
                "{} / {} item {} revision {}",
                PERSONAS[last.context.persona], last.verb, last.resource.id, last.resource.version
            ));
        }
        rows.push("The host consumes local grants at dispatch".into());
        rows.push("Withdraw remote grants at the provider".into());
        self.dialog("Permissions".into(), rows, Choice::Information);
    }

    pub fn decide_dialog(&mut self, mut d: Dialog, event: Event) {
        if d.approval() {
            let yes = match event {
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
                Choice::Read(op) => self.read(op, yes),
                Choice::Disclose(id, r) if self.page.instance == id && yes => self.deliver(r),
                Choice::Session(id, item) if yes && self.page.instance == id => {
                    self.start_session(item)
                }
                Choice::Publish(preview) if yes => self.submit(*preview),
                Choice::List(instance) if instance == self.page.instance => self.list(yes),
                Choice::Save(op, text) => self.save(op, text, yes),
                Choice::Return(id, r)
                    if self.page.invocation.as_ref().is_some_and(|v| v.id == id) =>
                {
                    if yes {
                        self.resume(Ok(r));
                    } else {
                        self.resume(Err("Denied"));
                    }
                }
                _ => self.refuse("Denied"),
            }
            return;
        }
        match event {
            Event::Enter => match d.kind {
                Choice::Handler(req, candidates) => {
                    if let Some(c) = candidates.get(d.focus / 3) {
                        self.dispatch(req, c, d.focus % 3);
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
                Choice::Information => (),
                Choice::Pick(instance, items) if self.page.instance == instance => {
                    if let Some(r) = items.get(d.focus) {
                        if r.owner != self.context {
                            self.dialog(
                                "Host approval".into(),
                                vec![
                                    "Disclose Dragon's private photo reference?".into(),
                                    "Nightingale and Dragon may become linked.".into(),
                                    "No access to the picture is granted.".into(),
                                ],
                                Choice::Disclose(instance, r.clone()),
                            );
                        } else {
                            self.deliver(r.clone());
                        }
                    } else {
                        self.refuse("Cancelled");
                    }
                }
                _ => self.refuse("Denied"),
            },
            Event::Back => {
                if matches!(d.kind, Choice::Handler(..) | Choice::Pick(..)) {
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
        if action.verb == Verb::Pick {
            return self.pick(&action.schema);
        }
        let candidates: Vec<_> = HANDLERS
            .iter()
            .filter_map(|name| Candidate::matches(dir, name, &action, self.features()))
            .collect();
        let request = Request {
            action,
            intent,
            input,
            context: self.context,
            caller: self.page.instance,
        };
        let remembered = self.profile.default_for(&self.principal(), &request.action);
        if !override_default
            && let Some(pin) = remembered
            && let Some(c) = candidates.iter().find(|c| &c.pin == pin)
        {
            return self.dispatch(request, c, 0);
        }
        let mut title = format!(
            "Open with / {:?} {} / {} / test publisher d75a9801",
            request.action.verb, request.action.schema, request.intent.scope
        );
        if remembered.is_some() && !override_default {
            title = "Handler changed or missing. Choose again".into();
        }
        let mut rows = vec![];
        for c in &candidates {
            for mode in ["Just once", "Remember", "Always ask"] {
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
        if self.context != req.context || self.page.instance != req.caller {
            return;
        }
        let Some(dir) = &self.packages else {
            return self.refuse("Unavailable");
        };
        if !Candidate::matches(dir, c.name, &req.action, self.features())
            .is_some_and(|new| new.pin == c.pin)
        {
            return self.refuse("Unavailable");
        }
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
        let mut intent = req.intent;
        let token = self.next_token;
        self.next_token += 1;
        if let Some(r) = &req.input {
            intent.input = Some(Item {
                token,
                schema: r.schema.clone(),
            });
        }
        let state = self
            .drafts
            .get(&(self.context, c.name, req.input.clone()))
            .cloned()
            .unwrap_or_default();
        let Ok(guest) = Sandbox::open(dir, c.name, state, vec![], Some(intent), self.features())
        else {
            return self.refuse("Failed");
        };
        if guest.pin != c.pin {
            return self.refuse("Failed");
        }
        self.open(c.name, &[]);
        self.page.invocation = Some(Invocation {
            id: token,
            caller: req.caller,
            handler: self.page.instance,
            context: req.context,
            action: req.action,
            original: req.input.clone(),
        });
        if let Some(revision) = req.input {
            self.page.handles.insert(token, revision);
        }
        self.page.guest = Some(guest);
        self.page.refresh();
    }

    pub fn ask_read(&mut self, item: Item) {
        let Some(resource) = self.page.handles.get(&item.token) else {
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
        let rows = vec![
            op.package.label(),
            format!(
                "{} / {}",
                PLACES[self.context.place], PERSONAS[self.context.persona]
            ),
            format!(
                "Read text item {} revision {} once?",
                resource.id, resource.version
            ),
        ];
        self.last_permission = Some(op.clone());
        self.dialog("Host approval".into(), rows, Choice::Read(op));
    }

    fn read(&mut self, op: Operation, yes: bool) {
        let Some(g) = &self.page.guest else { return };
        if self.page.instance != op.instance
            || self.context != op.context
            || g.pin != op.package
            || !g.waiting()
            || !self.page.handles.values().any(|r| r == &op.resource)
        {
            return self.refuse("Denied");
        }
        let Some(permit) = op.clone().decide(yes) else {
            return self.refuse("Denied");
        };
        match self.library.read(permit, &op) {
            Some(text) => {
                self.send(false, Input::Reply(Outcome::Content(text)));
            }
            None => self.refuse("Failed"),
        }
    }
}

impl Desktop {
    fn reference(&mut self, revision: Revision) -> Item {
        let token = self.next_token;
        self.next_token += 1;
        let schema = revision.schema.clone();
        self.page.handles.insert(token, revision);
        Item { token, schema }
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
            .and_then(|i| self.page.handles.get(&i.token))
            .cloned();
        self.resolve(intent, input, manual);
    }

    fn pick(&mut self, schema: &str) {
        let owner = self.context;
        let items = match schema {
            "video/webm" if self.library.service.is_none() => vec![Revision {
                owner,
                id: 201,
                version: 1,
                schema: schema.into(),
            }],
            "audio/ogg" if self.library.service.is_some() => {
                vec![self.library.service.as_ref().unwrap().media(0)]
            }
            "image/jpeg" if self.library.service.is_some() => {
                let s = self.library.service.as_ref().unwrap();
                vec![s.media(2), s.media(1)]
            }
            "text/plain" => self.library.notes(owner),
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
                "image/jpeg" if r.owner != self.context => {
                    format!("Dragon private photo r{}", r.version)
                }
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

    pub fn ask_list(&mut self) {
        self.dialog(
            "Host approval".into(),
            vec![
                self.page.guest.as_ref().unwrap().pin.label(),
                format!(
                    "{} / {}",
                    PLACES[self.context.place], PERSONAS[self.context.persona]
                ),
                "List personal text references once?".into(),
            ],
            Choice::List(self.page.instance),
        );
    }

    fn list(&mut self, yes: bool) {
        if !yes {
            return self.refuse("Denied");
        }
        self.page.handles.clear();
        let items = self.library.notes(self.context);
        let entries = items
            .into_iter()
            .take(32)
            .map(|r| Entry {
                label: format!("text {} r{}", r.id, r.version),
                target: self.reference(r),
            })
            .collect();
        self.send(false, Input::Reply(Outcome::Entries(entries)));
    }

    pub fn ask_save(&mut self, previous: Option<Item>, value: String) {
        let target = match previous {
            None => None,
            Some(item) if item.schema == "text/plain" => {
                let Some(r) = self.page.handles.get(&item.token) else {
                    return self.refuse("Denied");
                };
                Some(r.clone())
            }
            _ => return self.refuse("Denied"),
        };
        let expected = self.page.accepted.as_ref().or_else(|| {
            self.page
                .invocation
                .as_ref()
                .and_then(|v| v.original.as_ref())
        });
        if target.as_ref() != expected || value.len() > 4000 {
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
            format!(
                "{} / {}",
                PLACES[self.context.place], PERSONAS[self.context.persona]
            ),
            description,
        ];
        if let Some(s) = &self.library.service {
            rows.extend(s.describe());
            rows.push("notes collection / exact item key".into());
            rows.push(s.key());
        }
        let escaped = format!("\"{}\"", value.escape_default());
        rows.extend(
            escaped
                .as_bytes()
                .chunks(54)
                .map(|part| String::from_utf8(part.to_vec()).unwrap()),
        );
        self.last_permission = Some(op.clone());
        self.dialog("Host approval".into(), rows, Choice::Save(op, value));
    }

    fn save(&mut self, op: Operation, text: String, yes: bool) {
        if self.context != op.context
            || self.page.instance != op.instance
            || !self
                .page
                .guest
                .as_ref()
                .is_some_and(|g| g.pin == op.package && g.waiting())
        {
            return self.refuse("Denied");
        }
        let Some(permit) = op.clone().decide(yes) else {
            return self.refuse("Denied");
        };
        match self.library.save(permit, &op, text) {
            Ok(r) => {
                self.notice = "Service accepted";
                self.page.accepted = Some(r.clone());
                self.deliver(r);
            }
            Err(reason) => self.refuse(reason),
        }
    }

    pub fn ask_return(&mut self, item: Option<Item>) {
        let Some(v) = &self.page.invocation else {
            return self.back();
        };
        let Some(r) = item.and_then(|i| {
            self.page
                .handles
                .get(&i.token)
                .filter(|r| r.schema == i.schema)
        }) else {
            return self.resume(Err("Failed"));
        };
        if Some(r) != self.page.accepted.as_ref() || !self.library.contains(r) {
            return self.resume(Err("Denied"));
        }
        let Some(caller) = self.history.last() else {
            return self.resume(Err("Failed"));
        };
        self.dialog(
            "Host approval".into(),
            vec![
                format!(
                    "{} / {}",
                    PLACES[self.context.place], PERSONAS[self.context.persona]
                ),
                caller.guest.as_ref().unwrap().pin.label(),
                format!("Return text {} revision {} as reference?", r.id, r.version),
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
        let accepted = self.page.accepted.take();
        self.page = caller;
        self.navigating = false;
        if !bound {
            return;
        }
        match result {
            Ok(r)
                if r.owner == v.context
                    && Some(&r) == accepted.as_ref()
                    && r.schema == v.action.schema
                    && self.library.contains(&r)
                    && match v.action.verb {
                        Verb::Create => v.original.is_none(),
                        Verb::Edit => v
                            .original
                            .is_some_and(|old| old.id == r.id && old.version < r.version),
                        _ => false,
                    } =>
            {
                self.notice = "Reference returned";
                self.deliver(r);
            }
            Ok(_) => self.refuse("Denied"),
            Err(reason) => self.refuse(reason),
        }
    }
}

struct Preview {
    instance: u64,
    edition: super::sandbox::Edition,
    record: trust_network::resources::Record,
}

impl Desktop {
    fn principal(&self) -> super::policy::Principal {
        if let Some(s) = &self.library.service
            && self.context == super::service::SIGNING
        {
            return s.principal();
        }
        self.context.principal()
    }

    fn resolve_edition(
        &self,
        edition: &super::sandbox::Edition,
    ) -> Option<(trust_network::resources::Record, Vec<String>)> {
        if self.context != super::service::SIGNING || !self.page.guest.as_ref()?.waiting() {
            return None;
        }
        let fetch = |item: &Item, schema: &str| {
            self.page
                .handles
                .get(&item.token)
                .filter(|r| r.schema == schema && item.schema == schema)
                .cloned()
        };
        let items = [
            fetch(&edition.invitation, "text/plain")?,
            fetch(&edition.recording, "audio/ogg")?,
            fetch(&edition.photograph, "image/jpeg")?,
        ];
        self.library
            .service
            .as_ref()?
            .preview(&edition.title, &items)
            .ok()
    }

    pub fn publication(&mut self, edition: super::sandbox::Edition) {
        let Some((record, mut rows)) = self.resolve_edition(&edition) else {
            return self.refuse("Denied");
        };
        rows.insert(0, self.page.guest.as_ref().unwrap().pin.label());
        let preview = Preview {
            instance: self.page.instance,
            edition,
            record,
        };
        self.dialog(
            "Host approval - sign one edition".into(),
            rows,
            Choice::Publish(Box::new(preview)),
        );
    }

    fn submit(&mut self, preview: Preview) {
        if self.page.instance != preview.instance
            || !self
                .resolve_edition(&preview.edition)
                .is_some_and(|(record, _)| record == preview.record)
        {
            return self.refuse("Denied");
        }
        let service = self.library.service.as_mut().unwrap();
        match service.publish(preview.record) {
            Ok(reconciled) => {
                self.notice = if reconciled {
                    "Signed edition reconciled"
                } else {
                    "Signed edition accepted"
                };
                self.send(false, Input::Reply(Outcome::Completed(None)));
            }
            Err(_) if service.pending() => self.refuse("Indeterminate"),
            Err(_) => self.refuse("Failed"),
        }
    }
}

impl Desktop {
    pub fn request_session(&mut self, item: Option<Item>) {
        let description = if item.is_some() {
            "Play the operator-selected local film once?"
        } else {
            "Start one test provider job for 60s, no fee?"
        };
        self.dialog(
            "Host approval".into(),
            vec![
                self.page.guest.as_ref().unwrap().pin.label(),
                format!(
                    "{} / {}",
                    PLACES[self.context.place], PERSONAS[self.context.persona]
                ),
                description.into(),
            ],
            Choice::Session(self.page.instance, item),
        );
    }

    fn start_session(&mut self, item: Option<Item>) {
        let accepted = if let Some(item) = item {
            self.page.handles.get(&item.token).is_some_and(|r| {
                r.owner == self.context
                    && r.schema == item.schema
                    && item.schema == "video/webm"
                    && r.id == 201
            }) && self.activity.play(&self.page)
        } else {
            self.activity
                .provider
                .as_mut()
                .is_some_and(|p| p.start(self.context))
        };
        if accepted {
            self.send(false, Input::Reply(Outcome::Completed(None)));
        } else {
            self.refuse("Failed");
        }
    }
}
