//! Group related observations without counting them as extra requests.
use super::{Command, Filter, Frame, Selection, Tab, network::receipt_issuer, service};
use crate::desktop::management::infrastructure::traffic;
use std::{collections::BTreeMap, time::Duration};
use trust_network::activity::{AttemptInfo, Detail, Event, Outcome};

type Measurements = BTreeMap<u64, AttemptInfo>;

pub(super) fn elapsed(time: Duration) -> String {
    format!("{:.2} ms", time.as_secs_f64() * 1000.)
}

pub(super) fn bytes(size: Option<usize>) -> String {
    size.map_or_else(|| "—".into(), |n| format!("{n} B"))
}

fn summary(detail: Detail) -> String {
    match detail {
        Detail::Action => "Started".into(),
        Detail::Attempted => "Attempt".into(),
        Detail::Outcome(outcome) => format!("{outcome:?}"),
        Detail::Sent {
            direction,
            category,
        }
        | Detail::Access {
            direction,
            category,
        } => format!("{direction:?} · {category:?}"),
        Detail::Authority(authority) => format!("{authority:?}"),
        Detail::Permission { rule, allowed } => {
            format!("{} · {rule:?}", if allowed { "Allowed" } else { "Denied" })
        }
        Detail::Accepted { revision, .. } => format!("Accepted revision {revision}"),
        Detail::Proposed { revision, .. } => format!("Proposed revision {revision}"),
        Detail::Inspected { revision, .. } => format!("Inspected revision {revision}"),
        Detail::Exported { revision, .. } => format!("Exported revision {revision}"),
        Detail::Trust { claim, .. } => format!("{claim:?} checked"),
        Detail::Charge { credits } => format!("Charge · {credits} credits"),
        Detail::Blocks { bytes } => format!("{bytes} B verified"),
        Detail::CacheHits { blocks } => format!("{blocks} cached blocks"),
        Detail::Subscription { running } => if running { "Subscribed" } else { "Stopped" }.into(),
        Detail::OrderTerms {
            credits, ceiling, ..
        } => format!("Quoted {credits} · ceiling {ceiling} credits"),
        Detail::PublicStatus { sequence, .. } => format!("Public status {sequence}"),
        Detail::ItemReadGrant { .. } => "Read grant".into(),
        Detail::GrantWithdrawn { .. } => "Grant withdrawn".into(),
    }
}

impl Frame {
    pub(super) fn timeline(
        &mut self,
        current: &Selection,
        events: &[Event],
        measures: &Measurements,
    ) {
        self.tool(
            if self.follow {
                "Pause scrolling"
            } else {
                "Follow"
            },
            Command::Follow,
        );
        self.tool(
            if current.expanded {
                "Group actions"
            } else {
                "Expand actions"
            },
            Command::Expand,
        );
        self.tool(
            if current.reverse {
                "Newest first"
            } else {
                "Oldest first"
            },
            Command::Reverse,
        );
        self.tool("Clear view", Command::Clear);
        self.columns = vec![
            "Action",
            "Caller",
            "Operation",
            "Recipient",
            "Sent",
            "Received",
            "Elapsed",
            "Direction",
            "Result",
        ];
        if current.tab == Tab::Network
            && matches!(
                current.filter,
                Filter::Provider(_) | Filter::Release(_) | Filter::Page(..)
            )
        {
            let contacts = traffic(
                events
                    .iter()
                    .filter(|e| current.filter.matches(e, measures)),
                measures,
            );
            if !contacts.is_empty() {
                self.details.push("Provider counts include only matching observations. Related steps are shown for context.".into());
                if contacts.len() > 12 {
                    self.details.push(format!(
                        "First 12 of {} caller and provider pairs",
                        contacts.len()
                    ));
                }
                for (contact, usage) in contacts.into_iter().take(12) {
                    let release = contact
                        .release
                        .map_or_else(String::new, |d| format!(" · release {d}"));
                    self.details.push(format!(
                        "{} → {} {}{release}",
                        contact.caller(),
                        contact.role,
                        contact.provider
                    ));
                    self.details.push(format!("  {} attempts · {} outbound sends · {} measured replies · {} verified · {} verified block bytes",usage.attempts, usage.sent, usage.replies, usage.verified, usage.bytes));
                }
            }
        }
        let mut groups = BTreeMap::<u64, Vec<&Event>>::new();
        for event in events {
            groups.entry(event.action).or_default().push(event);
        }
        let mut groups = groups.into_values().collect::<Vec<_>>();
        if !current.reverse {
            groups.reverse();
        }
        for group in groups {
            let matches = |e: &Event| {
                current.filter.matches(e, measures)
                    && match current.tab {
                        Tab::Console => matches!(
                            e.detail,
                            Detail::Outcome(
                                Outcome::LocalFailure
                                    | Outcome::Conflict
                                    | Outcome::Refused
                                    | Outcome::Unknown
                            ) | Detail::Permission { allowed: false, .. }
                        ),
                        Tab::Permissions => matches!(
                            e.detail,
                            Detail::Permission { .. }
                                | Detail::Authority(_)
                                | Detail::Access { .. }
                                | Detail::Trust { .. }
                                | Detail::Sent { .. }
                                | Detail::Charge { .. }
                                | Detail::Subscription { .. }
                        ),
                        _ => true,
                    }
            };
            if !group.iter().any(|e| matches(e)) {
                continue;
            }
            let selected = group.iter().any(|e| Some(e.sequence) == current.sequence);
            let mut attempts = BTreeMap::new();
            for e in &group {
                if let Some(id) = e.attempt
                    && matches!(e.detail, Detail::Accepted { .. } | Detail::Outcome(_))
                {
                    attempts.insert(id, e.detail);
                }
            }
            let start = self.rows.len();
            for (i, e) in group.iter().enumerate() {
                if self.rows.len() > start && !current.expanded && !selected {
                    break;
                }
                if current.tab == Tab::Console && !matches(e) {
                    continue;
                }
                if current.tab == Tab::Permissions && !matches(e) && !selected && i > 0 {
                    continue;
                }
                let header = matches!(e.detail, Detail::Action | Detail::Attempted);
                let measurement = measures.get(&e.sequence).filter(|_| header);
                let caller = e.guest.map_or_else(|| "Host".into(), |g| format!("{g:?}"));
                let recipient = service(e.recipient).map_or_else(
                    || format!("{:?}", e.recipient),
                    |(name, id)| format!("{name} {}", &id.to_string()[..8]),
                );
                let direction = match e.detail {
                    Detail::Access { direction, .. } | Detail::Sent { direction, .. } => {
                        format!("{direction:?}")
                    }
                    _ if measurement.is_some_and(|m| m.received_bytes.is_some()) => {
                        "Out / In".into()
                    }
                    _ if measurement.is_some_and(|m| m.sent_bytes.is_some()) => "Out".into(),
                    _ if e.recipient == trust_network::activity::Recipient::Local => "Local".into(),
                    _ => "—".into(),
                };
                let mut result = summary(*attempts.get(&e.sequence).unwrap_or(&e.detail));
                if matches!(e.detail, Detail::Action)
                    && let Some(end) = group.iter().rev().find(|end| {
                        end.attempt.is_none() && matches!(end.detail, Detail::Outcome(_))
                    })
                {
                    result = summary(end.detail);
                }
                if measurement.is_some_and(|m| m.pending) {
                    result.push_str(" · in progress");
                }
                if let Some(receipt) = measurement.and_then(|m| m.desk_receipt) {
                    result = format!(
                        "{:?} · verified charge {} credits",
                        receipt.result, receipt.charged
                    );
                }
                self.row(
                    e.sequence.to_string(),
                    vec![
                        if i == 0 {
                            if e.sequence == e.action {
                                format!("#{}", e.action)
                            } else {
                                format!("#{} · start missing", e.action)
                            }
                        } else {
                            match e.attempt {
                                Some(id) if id != e.sequence => {
                                    format!("    ↳ {} · #{id}", e.sequence)
                                }
                                _ => format!("  ↳ {}", e.sequence),
                            }
                        },
                        caller,
                        format!("{:?}", e.operation),
                        recipient,
                        bytes(measurement.and_then(|m| m.sent_bytes)),
                        bytes(measurement.and_then(|m| m.received_bytes)),
                        measurement.map_or_else(|| "—".into(), |m| elapsed(m.elapsed)),
                        direction,
                        result,
                    ],
                    Command::Select(e.sequence),
                );
                let meta = measures.get(&e.attempt.unwrap_or(e.action));
                let mut search = match e.scope {
                    trust_network::activity::Scope::Item(id)
                    | trust_network::activity::Scope::Order(id) => id.to_string(),
                    trust_network::activity::Scope::Collection(id) => id.to_string(),
                    other => format!("{other:?}"),
                };
                if let Some((_, id)) = service(e.recipient) {
                    search.push_str(&format!(" {id}"));
                }
                if let Some((_, bytes)) =
                    meta.and_then(|m| m.delivered_text.iter().find(|(id, _)| *id == e.sequence))
                {
                    self.rows.last_mut().unwrap().cells[8] = format!("Delivered · {bytes} B text");
                }
                for field in [
                    e.release.map(|v| v.to_string()),
                    e.subject.map(|v| v.to_string()),
                    e.profile().map(str::to_owned),
                    e.public_event_schema().map(str::to_owned),
                    meta.and_then(|m| m.actor).map(|v| v.to_string()),
                    meta.and_then(|m| m.signer).map(|v| v.to_string()),
                    receipt_issuer(e, measures).map(|id| id.to_string()),
                    meta.and_then(|m| m.assignment)
                        .map(|a| a.collection.to_string()),
                    meta.and_then(|m| m.schema.clone()),
                    meta.and_then(|m| m.page).map(|v| format!("page {v}")),
                    meta.and_then(|m| m.recipient_page)
                        .map(|(d, v)| format!("page {v} {d}")),
                ]
                .into_iter()
                .flatten()
                {
                    search.push(' ');
                    search.push_str(&field);
                }
                self.rows.last_mut().unwrap().search = search;
            }
        }
        if self.rows.is_empty() {
            self.details
                .push("No matching observations in this view.".into());
        }
    }

    pub(super) fn measurement(&mut self, e: &Event, measures: &Measurements) {
        let Some(info) = measures.get(&e.attempt.unwrap_or(e.action)) else {
            return;
        };
        if let Some(r) = info.desk_receipt {
            self.details.push(format!(
                "Simulated desk · verified {:?} · quoted {} · ceiling {} · charged {} credits · terms through {} UTC seconds",
                r.result, r.price, r.ceiling, r.charged, r.through
            ));
        }
        if info.delivered_notices > 0 {
            self.details.push(format!(
                "{} notices delivered · last {}",
                info.delivered_notices,
                info.recent_notices.len()
            ));
            for (scope, revision, time) in &info.recent_notices {
                let item = match scope {
                    trust_network::activity::Scope::Item(reference) => reference.to_string(),
                    _ => "unavailable".into(),
                };
                self.details.push(format!(
                    "  {} · item {item} · revision {revision}",
                    elapsed(*time)
                ));
            }
        }
        for (sequence, bytes) in &info.delivered_text {
            if *sequence == e.sequence || e.action == e.sequence {
                self.details.push(format!(
                    "Local text delivery #{sequence} · {bytes} UTF-8 bytes"
                ));
            }
        }
        if let Some((recipient, page)) = info.recipient_page {
            self.details
                .push(format!("Receiving page {page} · release {recipient}"));
        }
        if let Some(page) = info.page {
            self.details.push(format!("Initiating page {page}"));
        }
        if let Some(schema) = &info.schema {
            self.details.push(format!("Resource schema · {schema}"));
        }
        if let Some(actor) = info.actor {
            self.details.push(format!("Circuit identity · {actor}"));
        }
        if let Some(signer) = info.signer {
            self.details.push(format!("Record signer · {signer}"));
        }
        if let Some(issuer) = info.acceptor {
            self.details
                .push(format!("Verified ids/accepted/1 receipt issuer · {issuer}"));
        }
        if e.attempt.is_some() {
            self.details.push(format!(
                "Encoded frames · sent {} · received {}",
                bytes(info.sent_bytes),
                bytes(info.received_bytes)
            ));
        }
        self.details.push(format!(
            "{} elapsed · {}",
            if e.attempt.is_some() {
                "Attempt"
            } else {
                "Action"
            },
            elapsed(info.elapsed)
        ));
        for (label, time) in [
            ("Frame flushed", info.sent_after),
            ("Frame received", info.received_after),
            ("Verified", info.verified_after),
        ] {
            if let Some(t) = time {
                let width = t.as_micros().saturating_mul(16) / info.elapsed.as_micros().max(1);
                self.details.push(format!(
                    "  {label} · {} {}",
                    elapsed(t),
                    "▰".repeat(width.min(16) as usize)
                ));
            }
        }
    }
}
