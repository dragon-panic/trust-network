//! A local explanation, never an input to dispatch. Check the installed release
//! and the current host rule independently of this request's recorded outcome.
use super::{Desktop, Operation, observe, rules};
use app_runtime::admission::Operation as Effect;
use std::{
    cell::RefCell,
    time::{SystemTime, UNIX_EPOCH},
};
use trust_network::{
    Id,
    activity::{Category, Detail, Event, Recipient, Rule, Snapshot, Source, Trace},
};

pub(super) struct Request {
    op: Operation,
    action: Option<(Id, u64)>,
    policy: RefCell<Option<PolicyReading>>,
}

// A display hint only. No approval, ticket, text or signed record is retained.
struct PolicyReading {
    key: rules::Key,
    generation: u64,
    second: u64,
    result: (&'static str, Option<u64>),
}

impl Desktop {
    // Both text adapters have checked this exact release and instance before
    // reaching the participant decision. Retain the selected revision only.
    pub(super) fn remember_permission(&mut self, op: &Operation, trace: &Trace) {
        let previous = self.last_permission.replace(Request::new(op, trace));
        let Some(capture) = self.library.capture.as_ref() else {
            self.earlier_permissions.clear();
            return;
        };
        if let Some(previous) = previous.filter(|r| r.action.is_some()) {
            self.earlier_permissions.push_back(previous);
        }
        // Session events have ascending sequence numbers and expire oldest
        // first. Only a new request can grow the queue.
        if !self.earlier_permissions.is_empty() {
            let snapshot = capture.snapshot();
            self.earlier_permissions.retain(|r| {
                r.op.context == self.context
                    && r.action.zip(snapshot.events.first()).is_some_and(
                        |((session, seq), first)| session == first.session && seq >= first.sequence,
                    )
            });
        }
    }

    pub(super) fn permission_request(
        &self,
        event: &Event,
        snapshot: &Snapshot,
    ) -> Option<&Request> {
        if event.source != Source::Desktop
            || (event.network, event.subject) != self.library.activity_context()
            || !snapshot.events.iter().any(|e| {
                e.session == event.session
                    && e.sequence == event.action
                    && e.release == event.release
                    && e.detail == Detail::Action
            })
        {
            return None;
        }
        self.last_permission
            .iter()
            .chain(self.earlier_permissions.iter().rev())
            .find(|r| r.op.context == self.context && r.matches(event))
    }
}

impl Request {
    pub fn new(op: &Operation, trace: &Trace) -> Self {
        Self {
            op: op.clone(),
            action: trace.action_id(),
            policy: RefCell::default(),
        }
    }

    fn matches(&self, event: &Event) -> bool {
        self.action == Some((event.session, event.action))
            && event.release == Some(self.op.package.release_digest())
    }

    pub fn label(&self) -> String {
        format!("{} / {}", self.op.package.app, self.op.verb)
    }

    // A redraw can happen on each keystroke. Recheck external changes at
    // most once per clock second, immediately on a local change or expiry.
    fn policy(
        &self,
        desk: &Desktop,
        key: &rules::Key,
        inspecting: bool,
    ) -> (&'static str, Option<u64>) {
        let generation = desk.library.rules.generation();
        let second = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|t| t.as_secs());
        if inspecting
            && let Some(reading) = self.policy.borrow().as_ref()
            && reading.generation == generation
            && Some(reading.second) == second
            && reading.key == *key
        {
            return reading.result;
        }
        let mut through = None;
        let local = match desk.library.rules.evaluate(key.clone()) {
            Err(error) => match rules::refusal(&error) {
                Rule::BlockProvider => "host blocks this provider",
                Rule::BlockRelease => "host blocks this release",
                Rule::BlockOperation => "host blocks this operation",
                _ => "host policy unavailable, refused",
            },
            Ok(Some(t)) => {
                through = t.through();
                match t.automatic_basis() {
                    Rule::RememberedAllow => "host remembers approval",
                    _ => "host allows for this session",
                }
            }
            _ => "host asks again",
        };
        let result = (local, through);
        if inspecting && let Some(second) = second {
            self.policy.replace(Some(PolicyReading {
                key: key.clone(),
                generation,
                second,
                result,
            }));
        }
        result
    }

    pub fn rows(&self, desk: &Desktop) -> Vec<String> {
        self.explain(
            desk,
            desk.library.capture.as_ref().map(|c| c.snapshot()).as_ref(),
            false,
        )
    }

    pub(super) fn inspector_rows(&self, desk: &Desktop, snapshot: &Snapshot) -> Vec<String> {
        self.explain(desk, Some(snapshot), true)
    }

    fn explain(
        &self,
        desk: &Desktop,
        snapshot: Option<&Snapshot>,
        inspecting: bool,
    ) -> Vec<String> {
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
        if inspecting {
            rows.push("Could / admitted for this editor at request time".into());
        } else {
            rows.push(format!("Could / {}", self.declaration(desk, effect)));
        }
        let key = desk.library.key(op);
        let (local, through) = match &key {
            Err(_) => ("selection unavailable or revision changed", None),
            Ok(k) => self.policy(desk, k, inspecting),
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
        if let (Some(_), Some(snapshot)) = (self.action, snapshot) {
            let mut evidence = "outcome unobserved".to_owned();
            for e in snapshot.events.iter().filter(|e| self.matches(e)) {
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
            .and_then(|dir| desk.selected(dir, &self.op.package).ok())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::{Home, Pin, Revision, sandbox};
    use trust_network::activity::{Capture, Guest, Operation as Step};

    #[test]
    fn review_an_earlier_read_under_todays_rule_until_its_action_expires() -> anyhow::Result<()> {
        let mut desk = Desktop::new(Home::None);
        let capture = Capture::new(Source::Desktop, 6);
        desk.library.capture = Some(capture.clone());
        let bundle = include_bytes!("../../../../applications/fixtures/notes.tnapp");
        let read = Operation {
            instance: 2,
            package: Pin::new(&sandbox::verify(bundle)?, [9; 32]),
            context: desk.context,
            resource: Revision {
                owner: desk.context,
                id: 3,
                version: 1,
                schema: "text/plain".into(),
            },
            verb: "read",
        };
        let trace = desk.library.decision(
            2,
            &read.package,
            Step::Read,
            Effect::ReadText,
            Rule::Once,
            true,
        );
        desk.remember_permission(&read, &trace);
        trace.handoff(Guest::Notes, Category::Text);

        let write = Operation {
            verb: "write",
            ..read.clone()
        };
        let save = desk.library.decision(
            2,
            &write.package,
            Step::Save,
            Effect::ReviseText,
            Rule::Once,
            false,
        );
        desk.remember_permission(&write, &save);
        let snapshot = capture.snapshot();
        let handoff = &snapshot.events[2];
        let review = |desk: &Desktop| {
            desk.permission_request(handoff, &snapshot)
                .unwrap()
                .inspector_rows(desk, &snapshot)
                .join("\n")
        };
        let before = review(&desk);
        assert!(before.contains("May / host asks again"));
        assert!(before.contains("Has / text handed to Notes"));
        assert!(!before.contains("ReviseText"));
        assert!(
            desk.last_permission
                .as_ref()
                .unwrap()
                .rows(&desk)
                .join("\n")
                .contains("Has / host refused")
        );
        let key = desk.library.key(&read)?;
        desk.library.rules.choose(key, rules::Answer::Block)?;
        let after = review(&desk);
        assert!(after.contains("May / host blocks this operation"));
        assert!(after.contains("Has / text handed to Notes"));

        // The handoff can still be visible after the action header expires.
        capture.action(None, Step::Cache, None, None);
        assert!(
            desk.permission_request(handoff, &capture.snapshot())
                .is_none()
        );
        let next = desk.library.decision(
            2,
            &read.package,
            Step::Read,
            Effect::ReadText,
            Rule::BlockOperation,
            false,
        );
        desk.remember_permission(&read, &next);
        assert!(desk.earlier_permissions.is_empty());
        desk.switch(0, 1);
        assert!(desk.earlier_permissions.is_empty());
        assert!(desk.last_permission.is_none());
        assert!(desk.permission_request(handoff, &snapshot).is_none());
        Ok(())
    }
}
