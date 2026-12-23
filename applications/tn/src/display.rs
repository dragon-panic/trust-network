//! Keep the script format complete. Text previews summarize large binary fields.
use super::{Output, Response, preferences::ServicePin};
use serde_json::Value;
use std::fmt::{Display, Write};
use trust_network::{Address, Authority, Credential};

/// Build text from typed fields. A byte array in user data could have the
/// same length as a credential, so never infer its meaning from its size.
#[derive(Default)]
pub(super) struct Summary(String);

impl Summary {
    pub fn field(&mut self, label: &str, value: impl Display) {
        self.0.push_str(&format!("{label:<16}{value}\n"));
    }

    pub fn credential(&mut self, role: &str, credential: Credential) {
        self.field(&format!("{role} ID"), credential.id);
        self.field("  Key SHA-256", Address::of(&credential.key));
    }

    pub fn service(&mut self, name: &str, pin: &ServicePin) {
        self.field("Service", name);
        self.field("Profile", &pin.profile);
        self.credential("Service", pin.credential);
        if let Some(pin) = pin.descriptor {
            self.field("Descriptor", pin);
        }
    }

    pub fn finish(self, json: Value) -> Response {
        Response::Summary(json, self.0)
    }
}

pub(super) fn application(app: &trust_network::agent::Application) -> Response {
    use trust_network::agent::review::Reason;
    let mut summary = Summary::default();
    summary.field("Application", &app.name);
    summary.field("Program", format!("{:?}", app.program));
    summary.field("Manager", app.manager);
    summary.field("Interactive", app.interactive);
    summary.field("Confirm connect", app.confirm_connect);
    summary.field("Bound personas", format!("{:?}", app.personas));
    summary.field("Default", app.active.as_deref().unwrap_or("none"));
    for (i, rule) in app.allow.as_array().into_iter().flatten().enumerate() {
        summary.field(&format!("Rule {}", i + 1), rule);
    }
    summary.field("Effective", &app.effective);
    if let Some(review) = &app.review {
        summary.field("Agent checks", "before target checks and approval");
        for (index, control) in review.controls.iter().enumerate() {
            summary.field(&format!("Control {}", index + 1), control);
        }
        if app.manager {
            summary.field("Uses", "named keys while unlocked");
        } else {
            summary.field("Active handles", review.activated);
            summary.field(
                "Lifetime",
                "until the connection closes, selection changes or agent locks",
            );
        }
        for status in &review.requests {
            let reason = match status.reason {
                Reason::RuleMatches => "rule matches",
                Reason::ManagerOnly => "manager only",
                Reason::NoRule => "no matching rule",
                Reason::NoSession => "no active persona connection",
                Reason::NoMatchingKey => "no eligible key",
                Reason::ExternalSigner => "external signer unchecked",
                Reason::TargetControls => "depends on target controls",
            };
            let confirm = if status.supported && status.confirmation {
                ", requires approval"
            } else {
                ""
            };
            summary.field(
                &format!("{:?} ", status.request),
                format!(
                    "{:?} ({reason}{confirm}), rules {:?}",
                    status.availability, status.rules
                ),
            );
        }
    } else {
        summary.field("Agent checks", "unavailable");
    }
    summary.finish(serde_json::json!(app))
}

pub(super) fn key(identity: &str, name: &str, credential: Credential) -> Response {
    let mut summary = Summary::default();
    summary.field("Persona", identity);
    summary.field("Key name", name);
    summary.credential("Persona", credential);
    summary.finish(serde_json::json!(credential))
}

pub(super) fn node(value: Value) -> anyhow::Result<Response> {
    #[derive(serde::Deserialize)]
    struct Pins {
        alias: String,
        network: Authority,
        ids: Credential,
        status: Option<String>,
    }
    let pins: Pins = serde_json::from_value(value.clone())?;
    let mut summary = Summary::default();
    summary.field("Network", pins.alias);
    if let Some(status) = pins.status {
        summary.field("Status", status);
    }
    summary.credential("Network", pins.network.issuer);
    summary.credential("IDS", pins.ids);
    summary.field("Endpoint", pins.network.endpoint.locator()?);
    Ok(summary.finish(value))
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("-")
}

fn records(rows: &[Value]) {
    for row in rows {
        println!(
            "{}  rev {:<5}  {}",
            text(&row["key"]),
            row["revision"],
            text(&row["schema"])
        );
    }
}

fn fields(document: &Value) -> String {
    let mut out = String::new();
    let shape = &document["body"]["encoding"]["Json"];
    if let Some(properties) = shape["properties"].as_object() {
        for (name, field) in properties {
            let required = shape["required"]
                .as_array()
                .is_some_and(|names| names.iter().any(|n| n == name));
            writeln!(
                out,
                "  {:24} {:10} {:9} {}",
                format!("{name:?}"),
                text(&field["type"]),
                if required { "required" } else { "optional" },
                field["description"]
                    .as_str()
                    .map(|d| format!("{d:?}"))
                    .unwrap_or_default()
            )
            .unwrap();
        }
    } else {
        writeln!(out, "{}", document["body"]["encoding"]).unwrap();
    }
    out
}

fn links(v: &Value) -> String {
    let mut out = String::new();
    if let Some(links) = v.as_object() {
        for (rel, address) in links {
            writeln!(out, "  {rel}  {}", text(address)).unwrap();
        }
    }
    out
}

fn item_header(value: &Value) -> String {
    format!(
        "{}  rev {}  {}\n{}/{}/{}\n",
        text(&value["schema"]),
        value["revision"],
        text(&value["digest"]),
        text(&value["owner"]),
        text(&value["collection"]),
        text(&value["key"])
    )
}

fn item_preview(value: &Value) -> String {
    if let Some(hash) = value["value_digest"].as_str() {
        format!("value digest {hash}\n")
    } else if value["size"].as_u64().is_some_and(|n| n > 1024) {
        format!(
            "{} bytes  (use -o json or --export FILE for the full value)\n",
            value["size"]
        )
    } else {
        format!("{}\n", value["value"])
    }
}

pub(super) fn inline(output: Output, value: &Value) -> String {
    match output {
        Output::Text => {
            let mut result = item_header(value);
            if value["schema_document"].is_object() {
                result.push_str(&fields(&value["schema_document"]));
            }
            result.push_str(&item_preview(value));
            result.push_str(&links(&value["links"]));
            result
        }
        Output::Json => format!("{value}\n"),
    }
}

pub fn print_result(output: Output, value: &Value) {
    if matches!(output, Output::Json) {
        println!("{value}");
        return;
    }
    if let Some(qr) = value["qr"].as_str() {
        println!("{qr}");
        println!("Invitation fingerprint {}", text(&value["fingerprint"]));
        return;
    }
    if let Some(rows) = value["collections"].as_array() {
        println!(
            "{:<18} {:36} {:12} {:36} SCHEMAS",
            "NAME", "ID", "STATUS", "PROVIDER"
        );
        for row in rows {
            println!(
                "{:<18} {:36} {:12} {:36} {}",
                text(&row["name"]),
                text(&row["id"]),
                text(&row["status"]),
                text(&row["provider"]),
                row["schemas"]
            );
        }
    } else if let Some(rows) = value["sources"].as_array().or_else(|| value.as_array()) {
        for source in rows {
            print_result(output, source);
        }
    } else if let Some(cursor) = value["cursor"].as_str() {
        if let Some(rows) = value["records"].as_array() {
            records(rows)
        }
        if value["notice_only"] == true {
            println!("Notifications only");
        }
        if let Some(rows) = value["notices"].as_array() {
            for row in rows {
                println!(
                    "{}  rev {}  {}",
                    text(&row["key"]),
                    row["revision"],
                    text(&row["change"])
                );
            }
        }
        println!("cursor {cursor}");
    } else if let Some(rows) = value["records"].as_array() {
        println!("{}/{}", text(&value["owner"]), text(&value["collection"]));
        records(rows);
        if let Some(key) = value["next"].as_str() {
            println!("next --after {key}");
        }
    } else if value["document"]["entries"].is_array() {
        println!(
            "{}",
            serde_json::to_string_pretty(value).expect("publication preview")
        );
    } else if value["document"].is_object() {
        println!(
            "{}  {}",
            text(&value["document"]["body"]["name"]),
            text(&value["digest"])
        );
        print!("{}", fields(&value["document"]));
        println!("relations {}", value["document"]["body"]["relations"]);
    } else if value["operation"].is_object() {
        let op = &value["operation"];
        println!(
            "{}  {}  →  {}",
            text(&value["profile"]),
            op["permission"],
            op["produces"]
        );
        println!("  inputs {}  optional {}", op["requires"], op["optional"]);
        println!("  {}", text(&value["needed"]));
        if let Some(cmd) = value["adapter"].as_str() {
            println!("  tn {cmd} --help");
        } else {
            println!("  external client required");
        }
    } else if value["revision"].is_number()
        && value["accepted_by"].is_string()
        && value["evidence"].is_null()
    {
        print!("{}", inline(output, value));
    } else if let Some(s) = value.as_str() {
        println!("{s}");
    } else if value.as_object().is_some_and(|map| {
        !map.is_empty()
            && map
                .values()
                .all(|v| v.as_str().is_some_and(|s| s.starts_with("ids:")))
    }) {
        print!("{}", links(value));
    } else {
        println!("{value}");
    }
}
