//! Network-wide comparisons use the same context-filtered events as the
//! selected action. Refreshing these views never opens a service circuit.
mod orders;

use super::{Command, Desktop, Filter, Frame, Measurements, Selection, service};
use crate::desktop::management::infrastructure::{Observed, traffic};
use std::collections::{BTreeMap, BTreeSet};
use trust_network::{
    Id,
    activity::{Claim, Detail, Event, Evidence, Recipient, Scope},
    profiles,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::desktop) enum Panel {
    Connection,
    Identities,
    Providers,
    Profiles,
    Traffic,
    Storage,
    Compute,
    Costs,
}

impl Panel {
    pub(in crate::desktop) const ALL: [Self; 8] = [
        Self::Connection,
        Self::Identities,
        Self::Providers,
        Self::Profiles,
        Self::Traffic,
        Self::Storage,
        Self::Compute,
        Self::Costs,
    ];

    pub(in crate::desktop) fn label(self) -> &'static str {
        match self {
            Self::Connection => "Connection",
            Self::Identities => "Identities",
            Self::Providers => "Providers",
            Self::Profiles => "Profiles",
            Self::Traffic => "Traffic",
            Self::Storage => "Storage",
            Self::Compute => "Compute",
            Self::Costs => "Costs",
        }
    }
}

#[derive(Default)]
struct Provider {
    choices: Vec<String>,
    offers: usize,
    usage: Observed,
}

const COVERAGE: &str = "Partial session, including closed apps. Counts cover recorded attempts, outbound sends, complete replies and verified results. Some adapters omit measurements. A missing reply leaves the outcome unknown.";

impl Frame {
    pub(super) fn service_usage(
        &mut self,
        desk: &Desktop,
        events: &[Event],
        measures: &Measurements,
    ) {
        if desk.library.capture.is_some() {
            self.contacts(events, measures, true);
        } else {
            self.details.push("Session recording is off.".into());
        }
    }

    pub(super) fn network(
        &mut self,
        panel: Panel,
        desk: &Desktop,
        current: &Selection,
        events: &[Event],
        measures: &Measurements,
    ) {
        self.selected = None;
        let recording = desk.library.capture.is_some();
        match panel {
            Panel::Connection => self.details.extend(desk.infrastructure_rows("connection")),
            Panel::Compute => self.details.extend(desk.infrastructure_rows("compute")),
            Panel::Profiles => self.services(Some(desk), current, None, events, measures),
            Panel::Providers => self.providers(desk, events, measures),
            Panel::Identities => self.identities(desk, events, measures),
            Panel::Traffic => {
                if recording {
                    self.contacts(events, measures, false);
                }
            }
            Panel::Storage => {
                self.details.extend(desk.infrastructure_rows("storage"));
                if recording {
                    self.storage_activity(events.iter());
                    let mut collections = BTreeSet::new();
                    let mut items = BTreeSet::new();
                    for event in events {
                        match event.scope {
                            Scope::Collection(id) => {
                                collections.insert(id);
                            }
                            Scope::Item(id) => {
                                items.insert(id);
                            }
                            _ => (),
                        }
                        if let Some(a) = measures.get(&event.sequence).and_then(|m| m.assignment) {
                            collections.insert(a.collection);
                        }
                    }
                    self.columns = vec!["Reference", "Across applications"];
                    for id in collections {
                        self.row(
                            format!("collection-{id}"),
                            vec!["Collection".into(), id.to_string()],
                            Command::Filter(Filter::Collection(id)),
                        );
                    }
                    for id in items {
                        self.row(
                            format!("item-{id}"),
                            vec!["Item".into(), id.to_string()],
                            Command::Filter(Filter::Item(id)),
                        );
                    }
                }
            }
            Panel::Costs => {
                self.details.extend(desk.infrastructure_rows("costs"));
                if recording {
                    self.costs(events, measures);
                }
            }
        }
    }

    fn providers(&mut self, desk: &Desktop, events: &[Event], measures: &Measurements) {
        let mut providers = BTreeMap::<(Id, String), Provider>::new();
        if let Some(work) = &desk.library.work
            && let Some(settings) = &work.files
        {
            let mut choice = |id, profile: &str, label: &str| {
                providers
                    .entry((id, profile.into()))
                    .or_default()
                    .choices
                    .push(label.into());
            };
            choice(settings.network.issuer.id, profiles::IRS, "Pinned IRS");
            if let Some(pin) = work.notes.as_ref().and_then(|n| n.provider()) {
                choice(pin.id, profiles::IDS, "Last Notes assignment");
            }
            for &id in &settings.options.suppliers {
                choice(id, profiles::ARCHIVE, "Selected Archive");
            }
        } else {
            self.details.push("No network selected.".into());
        }
        match desk.inspector_pins() {
            Err(_) => self.details.push("Saved pins unavailable.".into()),
            Ok((pins, omitted)) => {
                if omitted > 0 {
                    self.status
                        .push_str(&format!(" · {omitted} additional pins omitted"));
                }
                for pin in pins {
                    let default = if pin.default { " · default" } else { "" };
                    let label = format!(
                        "Alias {}{default} · last check {}",
                        pin.alias, pin.last_check
                    );
                    providers
                        .entry((pin.provider, pin.profile))
                        .or_default()
                        .choices
                        .push(label);
                }
            }
        }
        for event in events {
            if let Some((_, id)) = service(event.recipient)
                && let Some(profile) = event.profile()
            {
                providers
                    .entry((id, profile.into()))
                    .or_default()
                    .usage
                    .observe(event, measures);
            }
        }
        // Keep every selected or contacted provider. Bound the additional
        // registrations brought in by unrelated IRS lookups.
        let limit = providers.len() + 64;
        let mut omitted = 0;
        for answer in events
            .iter()
            .filter_map(|e| measures.get(&e.sequence)?.resolution.as_ref())
        {
            for (name, _) in &answer.offerings {
                let key = (answer.subject, name.clone());
                if providers.len() >= limit && !providers.contains_key(&key) {
                    omitted += 1;
                } else {
                    providers.entry(key).or_default().offers += 1;
                }
            }
        }
        if omitted > 0 {
            self.status
                .push_str(&format!(" · {omitted} additional offers omitted"));
        }
        self.columns = vec![
            "Provider",
            "Profile",
            "Saved choice",
            "Offers",
            "Attempts",
            "Sends",
            "Replies",
            "Verified",
        ];
        self.details.push("Saved choices and prior checks can be stale. Offers count verified registrations for this profile. Select a provider to see callers across all profiles and applications.".into());
        let recording = desk.library.capture.is_some();
        if recording {
            self.details.push(COVERAGE.into());
        }
        let count = |n: usize| {
            if recording {
                n.to_string()
            } else {
                "—".into()
            }
        };
        for ((id, profile), provider) in providers {
            let saved = if provider.choices.is_empty() {
                "—".into()
            } else {
                provider.choices.join(", ")
            };
            let usage = provider.usage;
            self.row(
                format!("{id}-{profile}"),
                vec![
                    id.to_string(),
                    profile,
                    saved,
                    count(provider.offers),
                    count(usage.attempts),
                    count(usage.sent),
                    count(usage.replies),
                    count(usage.verified),
                ],
                Command::Filter(Filter::Provider(id)),
            );
        }
    }

    fn contacts(&mut self, events: &[Event], measures: &Measurements, apps_only: bool) {
        self.columns = vec![
            "Caller → service",
            "Provider",
            "Attempts",
            "Sends",
            "Replies",
            "Verified",
            "Block B",
            "Release",
            "Last outcome",
            "UTC seconds",
        ];
        self.details.push(COVERAGE.into());
        self.details
            .push("Verified block bytes may include partial transfers.".into());
        if apps_only {
            self.details.push(
                "Only calls with a known application release. Select a row for that release."
                    .into(),
            );
        } else {
            self.details.push("Host work and calls without an exact application release are counted separately. Select a row for the latest observation.".into());
        }
        let visible = events
            .iter()
            .filter(|e| !apps_only || (e.guest.is_some() && e.release.is_some()));
        self.storage_activity(visible.clone());
        let mut recorded = 0;
        let mut sends = 0;
        for (contact, usage) in traffic(visible, measures) {
            let command = if apps_only {
                let (Some(release), Some(_)) = (contact.release, contact.guest) else {
                    continue;
                };
                Command::Filter(Filter::Release(release))
            } else {
                Command::Select(usage.sequence)
            };
            recorded += usage.attempts;
            sends += usage.sent;
            let release = contact
                .release
                .map_or_else(|| "—".into(), |d| d.to_string());
            self.row(
                format!(
                    "{:?}-{release}-{}-{}",
                    contact.guest, contact.role, contact.provider
                ),
                vec![
                    format!("{} → {}", contact.caller(), contact.role),
                    contact.provider.to_string(),
                    usage.attempts.to_string(),
                    usage.sent.to_string(),
                    usage.replies.to_string(),
                    usage.verified.to_string(),
                    usage.bytes.to_string(),
                    release,
                    usage
                        .last
                        .map_or_else(|| "—".into(), |(outcome, _)| format!("{outcome:?}")),
                    usage
                        .last
                        .map_or_else(|| "—".into(), |(_, time)| time.to_string()),
                ],
                command,
            );
            self.rows.last_mut().unwrap().search = contact.profile.into();
        }
        self.status
            .push_str(&format!(" · {recorded} attempts · {sends} outbound sends"));
        if self.rows.is_empty() {
            self.details
                .push("No matching provider activity observed.".into());
        }
    }

    fn identities(&mut self, desk: &Desktop, events: &[Event], measures: &Measurements) {
        let mut roles = BTreeMap::<Id, BTreeSet<&str>>::new();
        if let Some(id) = desk.library.activity_context().1 {
            roles.entry(id).or_default().insert("Persona");
        }
        for e in events {
            for (role, id) in identities(e, measures) {
                if let Some(id) = id {
                    roles.entry(id).or_default().insert(role);
                }
            }
        }
        self.columns = vec!["Identity", "Roles"];
        self.details.push("Select an identity to see all of its recorded roles in this network and persona. A receipt can have been issued by an earlier provider.".into());
        for (id, roles) in roles {
            self.row(
                id.to_string(),
                vec![
                    id.to_string(),
                    roles.into_iter().collect::<Vec<_>>().join(", "),
                ],
                Command::Filter(Filter::Identity(id)),
            );
        }
    }

    pub(super) fn links(&mut self, e: &Event, events: &[Event], measures: &Measurements) {
        if let Some(d) = e.release {
            self.tool("Same release", Command::Filter(Filter::Release(d)));
        }
        if let Some((_, id)) = service(e.recipient) {
            self.tool("Same provider", Command::Filter(Filter::Provider(id)));
        }
        match e.scope {
            Scope::Item(id) => self.tool("Same item", Command::Filter(Filter::Item(id))),
            Scope::Collection(id) => {
                self.tool("Same collection", Command::Filter(Filter::Collection(id)))
            }
            Scope::Order(id) => {
                if let Recipient::SimulatedDesk(desk) = e.recipient {
                    self.tool("Same order", Command::Filter(Filter::Order(desk, id)));
                    self.order_evidence(e, events, measures);
                }
            }
            _ => (),
        }
        if let Some(meta) = measures.get(&e.attempt.unwrap_or(e.action)) {
            if let Some((recipient, _)) = meta.recipient_page {
                self.tool(
                    "Receiving release",
                    Command::Filter(Filter::Release(recipient)),
                );
            }
            if let Some(a) = meta.assignment
                && !matches!(e.scope, Scope::Collection(_))
            {
                self.tool(
                    "Same collection",
                    Command::Filter(Filter::Collection(a.collection)),
                );
            }
            let mut seen = BTreeSet::new();
            for (scope, ..) in &meta.recent_notices {
                if let Scope::Item(id) = scope
                    && seen.insert(*id)
                {
                    self.tool(
                        &format!("Notice item {id}"),
                        Command::Filter(Filter::Item(*id)),
                    );
                }
            }
        }
        for (role, id) in identities(e, measures) {
            if let Some(id) = id {
                let label = if role == "Persona" {
                    "Same identity"
                } else {
                    role
                };
                self.tool(label, Command::Filter(Filter::Identity(id)));
            }
        }
        if let Some(profile) = e.profile() {
            self.tool("Open profile", Command::Profile(profile.into()));
        }
    }
}

fn identities(e: &Event, measures: &Measurements) -> [(&'static str, Option<Id>); 4] {
    let meta = measures.get(&e.attempt.unwrap_or(e.action));
    [
        ("Persona", e.subject),
        ("Circuit identity", meta.and_then(|m| m.actor)),
        ("Record signer", meta.and_then(|m| m.signer)),
        ("Receipt issuer", receipt_issuer(e, measures)),
    ]
}

pub(super) fn receipt_issuer(e: &Event, measures: &Measurements) -> Option<Id> {
    let info = e.attempt.and_then(|id| measures.get(&id));
    if let Recipient::SimulatedDesk(id) = e.recipient
        && (info.is_some_and(|m| m.desk_receipt.is_some())
            || matches!(
                e.detail,
                Detail::Trust {
                    claim: Claim::Receipt,
                    evidence: Evidence::SupplierSignature
                } | Detail::Charge { .. }
            ))
    {
        return Some(id);
    }
    info.and_then(|m| m.acceptor)
}

#[cfg(test)]
mod tests;
