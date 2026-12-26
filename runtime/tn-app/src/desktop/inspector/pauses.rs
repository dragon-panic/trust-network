//! Session controls hold a proposal before dispatch. A pause owns neither
//! a permission ticket nor an answer to the independent approval that follows.
use super::{Address, Command, Desktop, Filter, Frame};
use crate::desktop::{Context, Effect, commerce::Review, publications::Gesture};
use std::collections::BTreeSet;
use trust_network::activity::{Detail, Operation, Outcome, Recipient, Rule, Scope};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::desktop) enum Trigger {
    Contact,
    Identity,
    Signature,
    Schema(&'static str),
    Handoff,
    Spend,
}

use Trigger::*;
const NOTE: &str = "personal/note/1";
const TEXT: &str = "text/plain";
const CHOICES: [Trigger; 7] = [
    Contact,
    Identity,
    Signature,
    Schema(NOTE),
    Schema(TEXT),
    Handoff,
    Spend,
];

impl Trigger {
    fn name(self) -> &'static str {
        match self {
            Contact => "new service contact",
            Identity => "identity disclosure",
            Signature => "signature request",
            Schema(schema) => schema,
            Handoff => "app handoff",
            Spend => "spending commitment",
        }
    }
}

pub(in crate::desktop) type Breakpoints = BTreeSet<(Address, Trigger)>;

impl Frame {
    pub(super) fn pause_tools(&mut self, desk: &Desktop, filter: Filter) {
        let (Filter::Release(release) | Filter::Page(release, _)) = filter else {
            return;
        };
        let count = desk
            .breakpoints
            .iter()
            .filter(|(digest, _)| *digest == release)
            .count();
        self.details.push(format!(
            "Session breakpoints · {count} enabled for this release"
        ));
        self.details.push(
            "  Inspect a proposal before dispatch. Continue once still runs the normal checks."
                .into(),
        );
        for trigger in CHOICES {
            let name = trigger.name();
            let label = if desk.breakpoints.contains(&(release, trigger)) {
                format!("Stop pausing before {name}")
            } else {
                format!("Pause before {name}")
            };
            self.tool(&label, Command::Toggle(release, trigger));
        }
    }
}

pub(in crate::desktop) struct Stop {
    page: u64,
    generation: u64,
    context: Context,
    release: Address,
    operation: Operation,
    rows: Vec<String>,
}

enum Pending {
    Proposal(Effect, bool, Option<Gesture>),
    Purchase(Box<Review>),
}

pub(in crate::desktop) struct Pause(Stop, Pending);

impl Stop {
    pub(in crate::desktop) fn with_effect(
        self,
        effect: Effect,
        manual: bool,
        gesture: Option<Gesture>,
    ) -> Pause {
        Pause(self, Pending::Proposal(effect, manual, gesture))
    }

    pub(in crate::desktop) fn with_purchase(self, request: Review) -> Pause {
        Pause(self, Pending::Purchase(Box::new(request)))
    }
}

impl Pause {
    pub(in crate::desktop) fn rows(&self) -> Vec<String> {
        self.0.rows.clone()
    }
}

impl Desktop {
    pub(super) fn toggle_pause(&mut self, release: Address, trigger: Trigger) {
        if !self.breakpoints.remove(&(release, trigger)) {
            self.breakpoints.insert((release, trigger));
        }
    }

    fn hold(&self, operation: Operation, matches: impl Fn(Trigger) -> bool) -> Option<Stop> {
        let guest = self.page.guest.as_ref()?;
        let release = guest.pin.release_digest();
        let triggers: Vec<_> = CHOICES
            .into_iter()
            .filter(|&t| self.breakpoints.contains(&(release, t)) && matches(t))
            .map(Trigger::name)
            .collect();
        if triggers.is_empty() {
            return None;
        }
        let mut rows = vec![
            format!("Paused before {}", triggers.join(", ")),
            format!(
                "Inspect · {:?} · {} · page {}",
                operation,
                guest.pin.label(),
                self.page.instance
            ),
            format!("Release {release}"),
        ];
        if let (Some(network), Some(persona)) = self.library.activity_context() {
            rows.push(format!("Selected persona {persona} · network {network}"));
        }
        rows.push(
            "Refuse to stop this proposal. Continue once keeps all ordinary checks and approvals."
                .into(),
        );
        Some(Stop {
            page: self.page.instance,
            generation: guest.generation(),
            context: self.context,
            release,
            operation,
            rows,
        })
    }

    pub(in crate::desktop) fn pause_before(&self, effect: &Effect) -> Option<Stop> {
        if self.breakpoints.is_empty() {
            return None;
        }
        let notes = self.library.work.as_ref().and_then(|w| w.notes.as_ref());
        let mut schemas = Vec::<&str>::new();
        let mut signs = false;
        let mut hands_off = false;
        let mut network = false;
        let mut is_note = false;
        let operation = match effect {
            Effect::ListItems | Effect::ReadText(_) | Effect::SaveText { .. } => {
                let channel = matches!(effect,Effect::SaveText{previous:Some(item),..} if item.schema == "tn/channel-draft/1");
                is_note = !channel;
                network = notes.is_some() || channel;
                if channel {
                    schemas.push("tn/channel-draft/1")
                } else {
                    if !matches!(effect, Effect::ListItems) {
                        schemas.push(TEXT)
                    }
                    if network {
                        schemas.push(NOTE)
                    }
                }
                match effect {
                    Effect::SaveText { .. } => {
                        signs = network;
                        if channel {
                            Operation::PostChannel
                        } else {
                            Operation::Save
                        }
                    }
                    Effect::ReadText(_) => {
                        hands_off = true;
                        Operation::Read
                    }
                    _ => Operation::List,
                }
            }
            Effect::Invoke(intent) if !intent.schema.starts_with("tn/desktop/") => {
                schemas.push(&intent.schema);
                if intent.schema.starts_with("tn/channel") {
                    network = true;
                    Operation::OpenChannel
                } else {
                    hands_off = true;
                    Operation::Invoke
                }
            }
            Effect::Finish(Some(item)) => {
                schemas.push(&item.schema);
                hands_off = true;
                Operation::Return
            }
            Effect::Reading(app_runtime::publications::ReadingRequest::Refresh(_)) => {
                network = true;
                Operation::Refresh
            }
            Effect::Editions(app_runtime::publications::EditionRequest::Submit(_)) => {
                network = true;
                signs = true;
                Operation::PublishEdition
            }
            Effect::Files(request)
                if matches!(
                    request.action,
                    app_runtime::files::FileAction::Download
                        | app_runtime::files::FileAction::Refresh
                ) =>
            {
                network = true;
                Operation::FileRequest
            }
            _ => return None,
        };
        let provider = notes.and_then(|n| n.provider()).filter(|_| is_note);
        // An unresolved route or dropped observations cannot establish a prior contact.
        let unseen = || {
            provider.is_none_or(|p| {
                let context = self.library.activity_context();
                !self.library.capture.as_ref().is_some_and(|c| {
                    c.snapshot().events.iter().any(|e| {
                        (e.network, e.subject) == context
                            && e.recipient == Recipient::Ids(p.id)
                            && matches!(e.detail, Detail::Sent { .. })
                    })
                })
            })
        };
        let mut stop = self.hold(operation, |trigger| match trigger {
            Contact => network && unseen(),
            Identity => network,
            Signature => signs,
            Schema(name) => schemas.contains(&name),
            Handoff => hands_off,
            Spend => false,
        })?;
        stop.rows.push(
            "The host received the proposal. No provider or recipient has received it.".into(),
        );
        if network {
            stop.rows.push(provider.map_or_else(
                || "Destination unresolved. A service may see the acting identity.".into(),
                |p| format!("Known IDS {} · assignment checked again on use", p.id),
            ));
        }
        if hands_off {
            stop.rows
                .push("App handoff · no value or reference delivered yet.".into());
        }
        if signs {
            stop.rows
                .push("No signature requested for this proposal.".into());
        }
        if !schemas.is_empty() {
            stop.rows.push(format!("Schemas · {}", schemas.join(" → ")));
        }
        if let Effect::SaveText { value, .. } = effect {
            stop.rows.push(format!(
                "Proposed text · {} UTF-8 bytes · contents private",
                value.len()
            ));
        }
        Some(stop)
    }

    pub(in crate::desktop) fn pause_purchase(&self, review: &Review) -> Option<Stop> {
        let (operation, paid) = review.instruction()?;
        let mut stop = self.hold(operation, |t| {
            (paid && t == Spend) || matches!(t, Signature | Identity)
        })?;
        stop.rows.push(
            "The host has prepared these terms. This instruction has not been signed or sent."
                .into(),
        );
        stop.rows
            .extend(review.rows(false, self.languages.region()));
        Some(stop)
    }

    pub(in crate::desktop) fn resume_pause(&mut self, Pause(stop, pending): Pause, proceed: bool) {
        if self.context != stop.context
            || self.page.instance != stop.page
            || !self.page.guest.as_ref().is_some_and(|g| {
                g.live()
                    && g.waiting()
                    && g.generation() == stop.generation
                    && g.pin.release_digest() == stop.release
            })
        {
            self.notice = "Paused request expired";
            return;
        }
        match pending {
            Pending::Purchase(request) if proceed => self.resume_order(*request),
            Pending::Purchase(request) => self.decide_commerce(*request, false),
            Pending::Proposal(effect, manual, gesture) if proceed => {
                self.dispatch_effect(stop.page, false, Some(effect), manual, gesture)
            }
            Pending::Proposal(..) => {
                let pin = &self.page.guest.as_ref().unwrap().pin;
                let trace = self
                    .library
                    .action(Some(pin), stop.operation)
                    .with_page(stop.page);
                trace.permission(stop.operation, Scope::Session, Rule::Once, false);
                trace.finish(Outcome::Refused);
                self.refuse("Denied");
            }
        }
    }
}
