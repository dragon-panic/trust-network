//! Describe the host interface. Neither guest labels nor local decisions
//! determine which fields this interface lets the host check.
use app_runtime::admission::Operation;
use serde::Serialize;

#[derive(Serialize)]
pub(in crate::desktop) struct Control {
    level: &'static str,
    address: &'static str,
    operation: &'static str,
    fields: &'static str,
    encryption_recipients: &'static str,
    host_checks: &'static str,
    unknown: &'static str,
}

impl Control {
    pub(super) fn rows(&self, rows: &mut Vec<String>) {
        for (label, value) in [
            ("Address", self.address),
            ("Operation", self.operation),
            ("Fields", self.fields),
            ("Encryption", self.encryption_recipients),
            ("Host checks", self.host_checks),
            ("Unknown", self.unknown),
        ] {
            rows.push(format!("  {label}  {value}"));
        }
    }
}

pub(in crate::desktop) fn control(effect: Operation) -> Control {
    const CHECKED: &str = "Checked operation and fields";
    match effect {
        Operation::ListApplications | Operation::ReviewApplication => Control {
            level: CHECKED,
            address: "Current profile and selected persona",
            operation: if effect == Operation::ListApplications {
                "Request an inventory view"
            } else {
                "Request trusted review of one release"
            },
            fields: "View, local selection or release address",
            encryption_recipients: "Host asks before resolving an address",
            host_checks: "Current context, disclosure and exact release",
            unknown: "How the application uses disclosed labels",
        },
        Operation::ListChannels
        | Operation::ViewChannel
        | Operation::PostChannel
        | Operation::SaveChannelFile => Control {
            level: CHECKED,
            address: "Current network, persona and selected private channel",
            operation: "Request a local listing, a private view, a post or a file",
            fields: "Host references, proposed plain text, separately selected original photo for a new post",
            encryption_recipients: "Host, trusted workshop and readers with the content key",
            host_checks: "Live selection, release, current terms, selected photo digest and separate confirmation",
            unknown: "Recipients may keep copies. Guests can misrepresent displayed text",
        },
        Operation::ReadSnapshot => Control {
            level: "Local snapshot only",
            address: "Host selects a filtered local copy",
            operation: "Host allows one view in the isolated preview",
            fields: "Host filters outcomes. Guest controls display",
            encryption_recipients: "No network recipient",
            host_checks: "One reference, no calls or persistent output",
            unknown: "Whether the viewer displays the history honestly",
        },
        Operation::CreateText | Operation::ReviseText => Control {
            level: CHECKED,
            address: if effect == Operation::CreateText {
                "Host creates an item in the notes collection"
            } else {
                "Host binds the selected note and revision"
            },
            operation: if effect == Operation::CreateText {
                "Guest requests creation. Host submits"
            } else {
                "Guest requests revision. Host reads and submits"
            },
            fields: "Guest writes text. Host builds the record",
            encryption_recipients: "No value sealing. The assigned IDS can read it",
            host_checks: "Item, revision, schema, UTF-8, 4000 byte limit",
            unknown: "Text may contain anything the editor has read",
        },
        Operation::ReadText => Control {
            level: CHECKED,
            address: "Host binds the selected revision",
            operation: "Guest requests a read. Host reads one item",
            fields: "Guest supplies a live reference",
            encryption_recipients: "Inline text readable by IDS, host and editor",
            host_checks: "Selection, exact record, schema, size and UTF-8",
            unknown: "How the editor uses the text",
        },
        Operation::ListItems => Control {
            level: CHECKED,
            address: "Host selects the notes collection",
            operation: "Guest requests a list. Host queries the IDS",
            fields: "Host chooses schema filter and page size",
            encryption_recipients: "Assigned IDS sees the query",
            host_checks: "Collection, filter and returned records",
            unknown: "Whether the provider omitted records",
        },
        Operation::ReturnReference => Control {
            level: CHECKED,
            address: "Host selects the waiting caller",
            operation: "Guest requests a local handoff",
            fields: "Guest returns a reference from this invocation",
            encryption_recipients: "No network recipient",
            host_checks: "Caller, invocation and result reference",
            unknown: "What the caller will request next",
        },
    }
}

#[derive(Serialize)]
struct Example {
    declaration: Control,
    history: &'static str,
}

// The first case mirrors the isolated viewer. The others are comparison
// fixtures, never additions to the release's signed requests.
fn fixtures() -> [Example; 4] {
    [
        Example {
            declaration: control(Operation::ReadSnapshot),
            history: "Viewer received filtered outcomes locally",
        },
        Example {
            declaration: Control {
                encryption_recipients: "Host seals for approved collection key holders",
                host_checks: "Item, revision, inner schema and text length",
                operation: "Guest requests revision. Host seals and submits",
                ..control(Operation::ReviseText)
            },
            history: "Host sealed the checked edit and sent it to the IDS",
        },
        Example {
            declaration: Control {
                level: "Fixed destination and operation, opaque content",
                operation: "Host permits only IDS Submit for the selected item",
                fields: "Guest supplies opaque bytes. Host sets outer fields",
                encryption_recipients: "Guest chooses keys and recipients",
                host_checks: "Item, revision and outer envelope format",
                unknown: "Inner schema, contents and who can read them",
                ..control(Operation::ReviseText)
            },
            history: "Sent an opaque value to the IDS for the selected note",
        },
        Example {
            declaration: Control {
                level: "Arbitrary instruction to a service",
                address: "Host fixes River. Guest chooses any inner target",
                operation: "Guest and River choose the inner action",
                fields: "Guest chooses the instruction and all its fields",
                encryption_recipients: "Guest chooses keys and inner recipients",
                host_checks: "Outer destination, traffic and duration only",
                unknown: "Only endpoints know the action or further disclosures",
            },
            history: "Sent an opaque instruction to River",
        },
    ]
}

pub(in crate::desktop) fn examples() -> serde_json::Value {
    serde_json::json!({"fixture": true, "all_allowed": fixtures()})
}

pub(super) fn compare(rows: &mut Vec<String>) {
    rows.push("Control examples only. All permissions allowed in each case.".into());
    for case in fixtures() {
        rows.push(format!("Example  {}", case.declaration.level));
        case.declaration.rows(rows);
        rows.push(format!("  History  {}", case.history));
    }
}
