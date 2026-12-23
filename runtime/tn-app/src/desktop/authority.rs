//! A local explanation, never an input to dispatch. Check the installed release
//! and the current host rule independently of this request's recorded outcome.
use super::{Desktop, Operation, observe, rules, sandbox};
use app_runtime::admission::Operation as Effect;
use trust_network::{
    Id,
    activity::{Category, Detail, Recipient, Rule, Trace},
};

pub(super) struct Request {
    op: Operation,
    action: Option<(Id, u64)>,
}

impl Request {
    pub fn new(op: &Operation, trace: &Trace) -> Self {
        Self {
            op: op.clone(),
            action: trace.action_id(),
        }
    }

    pub fn label(&self) -> String {
        format!("{} / {}", self.op.package.app, self.op.verb)
    }

    pub fn rows(&self, desk: &Desktop) -> Vec<String> {
        let op = &self.op;
        if op.context != desk.context {
            return vec!["Persona changed".into()];
        }
        let effect = match (op.verb, op.resource.id) {
            ("read", _) => Effect::ReadText,
            (_, 0) => Effect::CreateText,
            _ => Effect::ReviseText,
        };
        let scope = if op.resource.id == 0 {
            "new item".into()
        } else {
            format!("item {} revision {}", op.resource.id, op.resource.version)
        };
        let mut rows = vec![
            op.package.label(),
            format!("{} / {effect:?} / {scope}", desk.labels().1),
        ];
        rows.push(format!("Could / {}", self.declaration(desk, effect)));
        let key = desk.library.key(op);
        let mut through = None;
        let local = match &key {
            Err(_) => "selection unavailable or revision changed",
            Ok(k) => match desk.library.rules.evaluate(k.clone()) {
                Err(error) => match rules::refusal(&error) {
                    Rule::BlockProvider => "host blocks this provider",
                    Rule::BlockRelease => "host blocks this release",
                    Rule::BlockOperation => "host blocks this operation",
                    _ => "host policy unavailable, refused",
                },
                Ok(Some(t)) if op.resource.id != 0 => {
                    through = t.through();
                    match t.automatic_basis() {
                        Rule::RememberedAllow => "host remembers approval",
                        _ => "host allows for this session",
                    }
                }
                _ => "host asks again",
            },
        };
        rows.push(format!("May / {local}"));
        let page = std::iter::once(&desk.page)
            .chain(&desk.history)
            .find(|p| p.instance == op.instance && p.context == op.context);
        let active = match page.and_then(|p| p.guest.as_ref()) {
            Some(g) if g.pin == op.package && g.permits(effect) => {
                if op.resource.id != 0 && !g.holds(&op.resource) {
                    "editor open, previous selection released"
                } else if desk.page.instance == op.instance {
                    "editor open on this page"
                } else {
                    "editor open in history"
                }
            }
            _ => "no live editor for this request",
        };
        let mut events = vec![];
        if let (Some((session, action)), Some(capture)) = (self.action, &desk.library.capture) {
            let snapshot = capture.snapshot();
            let digest = op.package.release_digest();
            let mut evidence = "outcome unobserved".to_owned();
            for e in snapshot
                .events
                .iter()
                .filter(|e| e.session == session && e.action == action && e.release == Some(digest))
            {
                match (e.recipient, e.detail) {
                    (
                        Recipient::Guest(_),
                        Detail::Access {
                            category: Category::Text,
                            ..
                        },
                    ) => {
                        evidence = format!("text handed to {}", op.package.app);
                    }
                    (Recipient::Ids(_), Detail::Accepted { revision, .. }) => {
                        evidence = format!("IDS accepted revision {revision}");
                    }
                    (Recipient::Local, Detail::Permission { allowed: false, .. }) => {
                        evidence = "host refused".into();
                    }
                    _ => (),
                }
                events.push(observe::describe(e));
            }
            rows.push(format!("Has / {evidence}"));
            events.insert(
                0,
                format!(
                    "Session gaps {}, dropped {}",
                    snapshot.gaps, snapshot.truncated
                ),
            );
        } else {
            rows.push("Has / no recording of this request".into());
        }
        rows.push(format!("Active / {active}"));
        if let Some(end) = through {
            rows.push(format!(
                "Local approval through Unix second {end}, then ask"
            ));
        }
        rows.push("This request starts no subscription.".into());
        if desk.library.work.is_some() {
            if let Ok(key) = key {
                rows.extend(key.rows());
            }
            rows.push("Owner's notes. Agent checks the persona and task.".into());
            if effect != Effect::ReadText {
                rows.push("Signing a record needs separate confirmation.".into());
            }
            rows.push("IDS checks access on use. Grants and expiry unqueried.".into());
        } else {
            rows.push("Local simulation. No IDS or signing task.".into());
        }
        if !events.is_empty() {
            rows.push("Recorded here for this request only".into());
            rows.extend(events);
        }
        rows
    }

    fn declaration(&self, desk: &Desktop, effect: Effect) -> &'static str {
        let Some(app) = desk
            .packages
            .as_deref()
            .and_then(|dir| sandbox::selected(dir, &self.op.package).ok())
        else {
            return "signed installation unavailable";
        };
        let d = app.declaration;
        let features = desk.features();
        if !d.compatible(&features, &Effect::LIBRARY) || !features.contains(&effect.feature()) {
            return "unsupported in this host context";
        }
        let Some(p) = d.permissions else {
            return "undeclared";
        };
        if p.required.iter().any(|(op, _)| *op == effect) {
            "signed required operation, supported"
        } else if p.optional.iter().any(|(op, _)| *op == effect) {
            "signed optional operation, supported"
        } else {
            "undeclared"
        }
    }
}
