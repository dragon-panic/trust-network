//! Untrusted rows carry only an ephemeral selector. The host retains the
//! underlying report, actions, and confirmation text for this page.
use super::*;
use crate::desktop::sandbox::{Entry, Item};
use crate::desktop::{Kind, Pin};
use app_runtime::ApplicationRequest;
use std::collections::VecDeque;
use trust_network::resources::address::ResourceAddress;

// A continuation holds the rest of this approved snapshot in the originating
// page. An untrusted guest gets a fresh opaque item for each visible row.
type Pending = VecDeque<(String, Value)>;

pub(in crate::desktop) enum Selection {
    Release(Value),
    More(Pending),
}

// Keep enough fuel to edit a full link with the list on screen. In addition
// to these labels, the guest carries a schema and token per row.
fn page_rows(mut pending: Pending) -> Vec<(String, Selection)> {
    const MAX_ROWS: usize = 10;
    const MAX_LABEL_BYTES: usize = 1152;
    let mut budget = MAX_LABEL_BYTES;
    let mut rows = Vec::new();
    while rows.len() < MAX_ROWS
        && let Some((label, _)) = pending.front()
    {
        if !rows.is_empty() && label.len() > budget {
            break;
        }
        let (mut label, row) = pending.pop_front().unwrap();
        if label.len() > budget {
            let mut end = budget - '…'.len_utf8();
            while !label.is_char_boundary(end) {
                end -= 1;
            }
            label.truncate(end);
            label.push('…');
        }
        budget -= label.len();
        rows.push((label, Selection::Release(row)));
    }
    if !pending.is_empty() {
        rows.push(("More".into(), Selection::More(pending)));
    }
    rows
}

pub(in crate::desktop) struct Action {
    label: String,
    args: Vec<String>,
    facts: Vec<String>,
    starter: Option<Pin>,
}

impl Action {
    fn new(label: &str, args: &[&str]) -> Self {
        Self {
            label: label.into(),
            args: args.iter().map(|s| s.to_string()).collect(),
            facts: vec![],
            starter: None,
        }
    }

    pub(in crate::desktop) fn label(&self) -> String {
        self.label.clone()
    }
}

pub(in crate::desktop) struct Approval {
    instance: u64,
    principal: Principal,
    action: Action,
}

impl Approval {
    pub(in crate::desktop) fn playground_permission(&self) -> Option<&'static str> {
        match self.action.args.first()?.as_str() {
            "show" => Some("View application inventory"),
            "inspect" | "browse" => Some("Inspect releases"),
            _ => None,
        }
    }
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or("")
}

fn prose(detail: &mut Vec<String>, by: &str, content: &str) {
    for line in content.lines().take(64) {
        for part in crate::desktop::console::guest_rows(line, 72) {
            detail.push(format!("{by} · {part}"));
        }
    }
}

fn ids(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| serde_json::from_value::<Id>(v.clone()).ok())
        .map(|id| id.to_string())
        .collect()
}

fn facts(row: &Value) -> Vec<String> {
    let mut detail = vec![
        format!(
            "{} {} · release {} · {} bytes",
            text(row, "app"),
            text(row, "version"),
            row["sequence"],
            row["bundle_bytes"]
        ),
        format!("Network {}", text(row, "network")),
        format!("Application {}", text(row, "subject")),
        format!(
            "Signer {} · key revision {}",
            text(row, "signer"),
            row["key_revision"]
        ),
        format!("Record publisher {}", text(row, "publisher")),
        format!("SHA-256 {}", text(row, "digest")),
        format!(
            "{} · {} · compatible here {}",
            text(row, "interface"),
            text(row, "state"),
            row["compatible"]
        ),
        format!("Operator reviewed {}", row["operator_reviewed"]),
        format!(
            "Installed {} · offline {} · private bytes {}",
            text(row, "installed"),
            row["offline"],
            row["private_bytes"]
        ),
        format!(
            "Required {} · optional {}",
            row["features"], row["optional"]
        ),
    ];
    for request in row["requests"].as_array().into_iter().flatten() {
        detail.push(format!(
            "Request {} on {} · {}",
            text(request, "operation"),
            text(request, "scope"),
            text(request, "decision")
        ));
    }
    if !row["comparison"].is_null() {
        let comparison = &row["comparison"];
        detail.push(format!(
            "Installed version {} · release {} · signing key changes {}",
            text(row, "installed_version"),
            row["installed_sequence"],
            row["key_changes"]
        ));
        detail.push(format!(
            "Expanded access {} · compatible drafts {}",
            comparison["expanded"], comparison["compatible_drafts"]
        ));
        for kind in ["added", "removed", "changed"] {
            for request in comparison[kind].as_array().into_iter().flatten() {
                detail.push(format!(
                    "{kind} · {} on {} · required {}",
                    text(request, "operation"),
                    text(request, "scope"),
                    request["required"]
                ));
            }
        }
        for rule in row["rules"].as_array().into_iter().flatten() {
            for line in rule
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                prose(&mut detail, "Local rule", line);
            }
        }
        if row["automatic"] == true {
            detail.push(format!(
                "Automatic updates enabled · supplier for this persona {}",
                text(row, "automatic_supplier")
            ));
        }
    }
    if row["sequence_conflict"] == true || row["continuity_conflict"] == true {
        detail.push("Conflicting release or signing history".into());
    }
    // Literal, separately attributed lines. Never dereference author markup.
    prose(&mut detail, "Author", text(row, "description"));
    detail
}

impl Desktop {
    pub(in crate::desktop) fn manage_request(&mut self, request: ApplicationRequest) {
        let rows = std::mem::take(&mut self.page.application_rows);
        match request {
            ApplicationRequest::Show(view) => {
                self.confirm_management(Action::new(
                    &format!("Show this instance the {view:?} list for this profile and persona, including local packages?"),
                    &["show", &format!("{view:?}")],
                ));
            }
            ApplicationRequest::OpenLink(uri) => self.open_release_link(&uri),
            ApplicationRequest::Inspect(item) => {
                let Some((_, row)) = rows.into_iter().find(|(key, _)| *key == item) else {
                    return self.refuse("Conflict");
                };
                match row {
                    Selection::Release(row) => {
                        let instance = self.page.instance;
                        self.send(false, Input::Reply(Outcome::Completed(None)));
                        if self.page.instance == instance && !self.page.lost() {
                            self.release_actions(row);
                        }
                    }
                    Selection::More(pending) => {
                        if self.send_inventory(pending).is_err() {
                            self.refuse("Unavailable");
                        }
                    }
                }
            }
        }
    }

    pub(in crate::desktop) fn open_release_link(&mut self, uri: &str) {
        let Ok(address) = uri.parse::<ResourceAddress>() else {
            return self.refuse("Denied");
        };
        let action = if address.link.schema() == trust_network::publications::SCHEMA {
            Action::new(
                "Read this catalog online? The IRS and assigned IDS see the lookup. Release targets stay closed.",
                &["browse", uri],
            )
        } else {
            Action::new(
                "Inspect this release online? The IRS and assigned IDS will see the lookup.",
                &["inspect", uri],
            )
        };
        self.confirm_management(action);
    }

    pub(in crate::desktop) fn confirm_management(&mut self, action: Action) {
        if let [verb, digest] = action.args.as_slice()
            && verb == "usage"
        {
            if let Ok(release) = digest.parse::<Address>() {
                use crate::desktop::inspector::{Command, Filter};
                self.inspect_command(Command::Object(Filter::Release(release)));
            }
            return;
        }
        if action.args.first().is_some_and(|v| v == "return") {
            return;
        }
        if action.args.first().is_some_and(|v| v == "permissions") {
            self.permissions();
            return;
        }
        if action.args.first().is_some_and(|v| v == "details") {
            let rows = action
                .facts
                .iter()
                .flat_map(|row| crate::desktop::console::guest_rows(row, 56))
                .collect();
            self.information("Reviewed starter package", rows);
            return;
        }
        let mut rows = action.facts.clone();
        let (place, subject) = self.labels();
        rows.insert(0, format!("{place} / {subject}"));
        if let Some(guest) = self.page.guest.as_ref().filter(|g| g.waiting()) {
            rows.push(format!("Requested by {}", guest.pin.label()));
        }
        if let Some(target) = action.args.get(1)
            && target.starts_with("ids:")
        {
            rows.push(target.clone());
        }
        if let Some(settings) = self.library.work.as_ref().and_then(|w| w.files.as_ref()) {
            rows.push(format!("Network {}", settings.network.issuer.id));
            if let Some(id) = settings.options.suppliers.first() {
                rows.push(format!("Archive {id} · zero credits only"));
            }
        }
        rows.push(action.label.clone());
        self.management_dialog(
            Approval {
                instance: self.page.instance,
                principal: self.principal(),
                action,
            },
            rows,
        );
    }

    pub(in crate::desktop) fn finish_management(&mut self, approval: Approval, yes: bool) {
        if approval.instance != self.page.instance || approval.principal != self.principal() {
            return;
        }
        if !yes {
            return self.refuse("Denied");
        }
        if self.page.guest.as_ref().is_some_and(|g| !g.live()) {
            return self.refuse("Cancelled");
        }
        if self.execute_management(approval.action).is_err() {
            self.refuse("Unavailable");
            self.notice =
                "Release unavailable or selection changed. Check the network, review and storage.";
        }
    }

    fn execute_management(&mut self, action: Action) -> Result<()> {
        if let Some(pin) = action.starter {
            let app = self.starter(&pin).context("starter changed")?;
            ensure!(
                app.kind != Kind::Home
                    && app
                        .declaration
                        .compatible(&self.features(), &Operation::DESKTOP),
                "unsupported requirements"
            );
            self.inspector = None;
            self.open_app(crate::desktop::App::Installed(pin));
            return Ok(());
        }
        let args = action.args.iter().map(String::as_str).collect::<Vec<_>>();
        if let ["show", view] = args.as_slice() {
            if *view == "Updates" && !self.has_update_sources() {
                self.refuse("Unavailable");
                self.notice = "Choose a network and persona to review saved updates";
                return Ok(());
            }
            let rows = self.inventory_rows(view)?;
            return self.send_inventory(rows.into());
        }
        // Confirmed removal can target the foreground release. Release only this
        // session's lease. Other running instances still prevent the change.
        if let ["offload" | "delete" | "rollback", digest, ..] = args.as_slice()
            && self
                .page
                .guest
                .as_ref()
                .is_some_and(|g| g.pin.release_digest().to_string() == *digest)
        {
            self.page = self.build(PageKind::Host, vec![]);
        }
        let result = self.application_command(&args)?;
        if matches!(args[0], "launch" | "run-once") {
            self.inspector = None;
        } else if self.in_system()
            && matches!(
                args[0],
                "offload" | "delete" | "rollback" | "install" | "restore" | "automatic"
            )
        {
            self.open_system(crate::desktop::inspector::Route::Installed);
        }
        if self.page.guest.as_ref().is_some_and(|g| g.waiting()) {
            self.send(false, Input::Reply(Outcome::Completed(None)));
        }
        if let Some(row) = result {
            match args[0] {
                "inspect" => self.release_actions(row),
                "browse" => self.catalog_actions(row),
                "feed" => self.open_release_link(text(&row, "feed")),
                "check" | "subscribe" | "unsubscribe" | "startup" => self.source_actions(row),
                _ => {
                    self.shortcuts = self.load_sidebar();
                    self.notice = "Application selection saved";
                }
            }
        }
        Ok(())
    }

    fn send_inventory(&mut self, pending: Pending) -> Result<()> {
        let mut entries = Vec::new();
        let mut selections = Vec::new();
        for (label, selection) in page_rows(pending) {
            let target = Item {
                token: u64::from_le_bytes(crypto::random()?),
                schema: SCHEMA.into(),
            };
            selections.push((target.clone(), selection));
            entries.push(Entry { label, target });
        }
        self.page.application_rows = selections;
        self.send(false, Input::Reply(Outcome::Entries(entries)));
        Ok(())
    }

    pub(in crate::desktop) fn inventory_rows(
        &mut self,
        view: &str,
    ) -> Result<Vec<(String, Value)>> {
        if view == "Updates" {
            let report = self
                .application_command(&["updates"])?
                .context("updates unavailable")?;
            let mut rows = vec![(
                "Sources and check timing".into(),
                json!({"sources_menu":true}),
            )];
            for a in report["announcements"].as_array().into_iter().flatten() {
                rows.push((
                    format!(
                        "{} {} · {} sources",
                        text(a, "title"),
                        text(a, "release"),
                        a["recommendations"].as_array().map_or(0, Vec::len)
                    ),
                    a.clone(),
                ));
            }
            return Ok(rows);
        }
        let mut rows = vec![];
        for row in self.profile_reports()? {
            let label = format!(
                "{} {} · {}",
                text(&row, "app"),
                text(&row, "version"),
                &text(&row, "digest")[..12]
            );
            let suffix = match view {
                "Storage" => format!("{} private bytes", row["private_bytes"]),
                "Permissions" => format!("{} rules", row["rules"].as_array().map_or(0, Vec::len)),
                _ if row["offline"] == true => "offline".into(),
                _ => "not available offline".into(),
            };
            rows.push((format!("{label} · {suffix}"), row));
        }
        self.append_starters(&mut rows, view);
        Ok(rows)
    }

    fn profile_reports(&self) -> Result<Vec<Value>> {
        if self.library.work.is_none() {
            return Ok(vec![]);
        }
        self.installed_reports()
    }

    pub(in crate::desktop) fn has_update_sources(&self) -> bool {
        self.library
            .work
            .as_ref()
            .and_then(|w| w.files.as_ref())
            .is_some_and(|settings| settings.signer.is_some())
    }

    fn catalog_actions(&mut self, report: Value) {
        let mut actions = vec![];
        for (i, entry) in report["entries"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            let target = text(entry, "target");
            let mut action = Action::new(
                &format!("Inspect target {} online", i + 1),
                &["inspect", target],
            );
            action
                .facts
                .push(format!("Catalog by {}", text(entry, "curator")));
            action.facts.push(text(entry, "catalog").into());
            prose(&mut action.facts, "Listing", text(entry, "summary"));
            let review = &entry["review"];
            let exact = text(review, "exact");
            if !exact.is_empty() {
                prose(
                    &mut action.facts,
                    &format!("Review by {}", text(review, "reviewer")),
                    text(review, "text"),
                );
                action.facts.push(format!("Reviewed edition {exact}"));
                if exact != target {
                    let mut reviewed = Action::new(
                        &format!("Inspect reviewed edition {} online", i + 1),
                        &["inspect", exact],
                    );
                    reviewed.facts = action.facts.clone();
                    actions.push(reviewed);
                }
            }
            actions.push(action);
        }
        let uri = text(&report, "source");
        if let Ok(source) = uri.parse::<ResourceAddress>()
            && matches!(source.link, Link::Address { .. })
        {
            actions.push(Action::new(
                "Follow this publication locally?",
                &["subscribe", uri],
            ));
        }
        if actions.is_empty() {
            self.notice = "No application releases in this edition";
        } else {
            self.management_menu("Catalog · review before opening", actions);
        }
    }

    fn source_actions(&mut self, report: Value) {
        let mut actions = vec![Action::new("Check now", &["check"])];
        let enabled = report["startup"] == true;
        actions.push(Action::new(
            if enabled {
                "Stop startup checks"
            } else {
                "Check at startup"
            },
            &["startup", if enabled { "off" } else { "on" }],
        ));
        for source in report["sources"].as_array().into_iter().flatten() {
            let uri = text(source, "uri");
            let allowed = ids(&source["publishers"]);
            actions[0].facts.push(format!(
                "Source {uri} · approved publishers {}",
                allowed.join(", ")
            ));
            actions[0].facts.push(format!(
                "IRS and last known providers {} · assignments can change",
                ids(&source["contacts"]).join(", ")
            ));
            for publisher in ids(&source["pending"]) {
                let mut action = Action::new(
                    &format!("Allow lookup of {publisher} for {uri}"),
                    &["subscribe", uri],
                );
                action.args.extend(allowed.clone());
                action.args.push(publisher);
                actions.push(action);
            }
            actions.push(Action::new(
                &format!("Unsubscribe {uri}"),
                &["unsubscribe", uri],
            ));
        }
        actions[1].facts = actions[0].facts.clone();
        self.management_menu("Application updates", actions);
    }

    fn release_actions(&mut self, row: Value) {
        if let Some(starter) = row.get("starter") {
            let Some(app) = serde_json::from_value::<Pin>(starter.clone())
                .ok()
                .and_then(|pin| self.starter(&pin))
            else {
                return self.refuse("Conflict");
            };
            let compatible = app
                .declaration
                .compatible(&self.features(), &Operation::DESKTOP);
            let mut facts = reviewed::facts(&app, compatible);
            prose(&mut facts, "Author", &app.declaration.description);
            let mut actions = vec![];
            if app.kind != Kind::Home && compatible {
                let mut launch = Action::new("Launch reviewed package", &[]);
                launch.starter = Some(app.pin.clone());
                launch.facts = facts.clone();
                actions.push(launch);
            }
            let mut details = Action::new("Review package details", &["details"]);
            details.facts = facts;
            actions.push(details);
            actions.push(Action::new("Open permission controls", &["permissions"]));
            if self.in_system() {
                actions.push(Action::new(
                    "Inspect usage and storage",
                    &["usage", text(&row, "digest")],
                ));
            }
            self.management_menu(&format!("{} · starter", app.pin.label()), actions);
            return;
        }
        if row["sources_menu"] == true {
            if let Ok(Some(report)) = self.application_command(&["updates"]) {
                self.source_actions(report);
            }
            return;
        }
        if row["recommendations"].is_array() {
            let mut action = Action::new(
                "Check this exact release online?",
                &["inspect", text(&row, "exact")],
            );
            action.facts.push(format!(
                "Stale {} · suspended {} · conflict {} · older {}",
                row["stale"], row["suspended"], row["conflict"], row["older"]
            ));
            for item in row["recommendations"].as_array().into_iter().flatten() {
                action.facts.push(format!(
                    "Catalog {} · reviewed this edition {}",
                    text(item, "source"),
                    item["reviewed"]
                ));
                prose(&mut action.facts, "Listing", text(item, "summary"));
                if let Ok(reviewer) =
                    serde_json::from_value::<Id>(item["review"]["reviewer"].clone())
                {
                    prose(
                        &mut action.facts,
                        &format!("Review by {reviewer}"),
                        text(&item["review"], "text"),
                    );
                }
            }
            return self.confirm_management(action);
        }
        let digest = text(&row, "digest");
        let mut actions = vec![];
        if let Some(token) = row["token"].as_str() {
            actions.push(Action::new(
                "Run once with temporary drafts",
                &["run-once", token],
            ));
            actions.push(Action::new("Install this release", &["install", token]));
            if row["comparison"]["compatible_drafts"] == true {
                actions.push(Action::new(
                    "Install and copy private drafts across personas",
                    &["install", token, "--copy-drafts"],
                ));
            }
        } else {
            if row["offline"] == true {
                actions.push(Action::new("Launch", &["launch", digest]));
            }
            if row["retained"] == true {
                actions.push(Action::new("Offload and stop automatic updates. Keep drafts. Restore depends on availability.", &["offload",digest]));
                if row["previous_retained"] == true {
                    actions.push(Action::new(
                        "Roll back to the previous release and drafts",
                        &["rollback", digest],
                    ));
                }
                let automatic = row["automatic"] == true;
                actions.push(Action::new(
                    if automatic {
                        "Stop automatic updates"
                    } else {
                        "Allow compatible automatic updates and copy drafts"
                    },
                    &["automatic", digest, if automatic { "off" } else { "on" }],
                ));
            } else {
                actions.push(Action::new(
                    "Restore this exact release online",
                    &["restore", digest],
                ));
            }
            actions.push(Action::new("Open permission controls", &["permissions"]));
            actions.push(Action::new("Delete drafts, defaults and local permissions for all personas. Keep service documents and subscriptions.", &["delete",digest,"--all-personas"]));
        }
        actions.push(Action::new(
            "Find this application's feed online",
            &["feed", text(&row, "subject")],
        ));
        if self.in_system() && row["token"].is_null() {
            actions.push(Action::new("Inspect usage and storage", &["usage", digest]));
        }
        for action in &mut actions {
            action.facts = facts(&row);
        }
        self.management_menu(
            &format!(
                "{} {} · review before action",
                text(&row, "app"),
                text(&row, "version")
            ),
            actions,
        );
    }

    pub(in crate::desktop) fn select_application(&mut self, row: Value) {
        self.release_actions(row)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuations_preserve_the_approved_order_and_progress_on_large_labels() {
        for count in [0, 1, 10, 11, 21, 129] {
            let mut pending = (0..count)
                .map(|i| {
                    let label = if i == 25 {
                        "ä".repeat(4096)
                    } else {
                        format!("App {i}")
                    };
                    (label, json!(i))
                })
                .collect::<Pending>();
            let mut next = 0;
            loop {
                let page = page_rows(pending);
                assert!(page.len() <= 11);
                assert!(page.iter().map(|(s, _)| s.len()).sum::<usize>() <= 1156);
                let mut more = None;
                for (label, selection) in page {
                    assert!(more.is_none());
                    match selection {
                        Selection::Release(row) => {
                            assert_eq!(row, json!(next));
                            if next == 25 {
                                assert!(label.ends_with('…'));
                            }
                            next += 1;
                        }
                        Selection::More(rest) => {
                            assert_eq!(label, "More");
                            assert!(!rest.is_empty());
                            more = Some(rest);
                        }
                    }
                }
                let Some(rest) = more else { break };
                pending = rest;
            }
            assert_eq!(next, count);
        }
    }
}
