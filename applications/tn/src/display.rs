//! Keep the script format complete. Text previews summarize large binary fields.
use super::Output;
use serde_json::Value;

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

fn fields(document: &Value) {
    let shape = &document["body"]["encoding"]["Json"];
    if let Some(properties) = shape["properties"].as_object() {
        for (name, field) in properties {
            let required = shape["required"]
                .as_array()
                .is_some_and(|names| names.iter().any(|n| n == name));
            println!(
                "  {:24} {:10} {:9} {}",
                format!("{name:?}"),
                text(&field["type"]),
                if required { "required" } else { "optional" },
                field["description"]
                    .as_str()
                    .map(|d| format!("{d:?}"))
                    .unwrap_or_default()
            );
        }
    } else {
        println!("{}", document["body"]["encoding"]);
    }
}

fn links(v: &Value) {
    if let Some(links) = v.as_object() {
        for (rel, address) in links {
            println!("  {rel}  {}", text(address));
        }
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
    } else if value["document"].is_object() {
        println!(
            "{}  {}",
            text(&value["document"]["body"]["name"]),
            text(&value["digest"])
        );
        fields(&value["document"]);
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
        println!(
            "{}  rev {}  {}",
            text(&value["schema"]),
            value["revision"],
            text(&value["digest"])
        );
        println!(
            "{}/{}/{}",
            text(&value["owner"]),
            text(&value["collection"]),
            text(&value["key"])
        );
        if value["schema_document"].is_object() {
            fields(&value["schema_document"]);
        }
        if let Some(hash) = value["value_digest"].as_str() {
            println!("value digest {hash}");
        } else if value["size"].as_u64().is_some_and(|n| n > 1024) {
            println!(
                "{} bytes  (use -o json or --export FILE for the full value)",
                value["size"]
            );
        } else {
            println!("{}", value["value"]);
        }
        links(&value["links"]);
    } else if let Some(s) = value.as_str() {
        println!("{s}");
    } else if value.as_object().is_some_and(|map| {
        !map.is_empty()
            && map
                .values()
                .all(|v| v.as_str().is_some_and(|s| s.starts_with("ids:")))
    }) {
        links(value);
    } else {
        println!("{value}");
    }
}
