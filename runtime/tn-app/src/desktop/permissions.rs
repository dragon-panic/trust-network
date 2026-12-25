//! Expand the versioned text adapter before installation and again against
//! host-selected resources. A reviewed operation never accepts a record,
//! a service address, a helper name or a list of capabilities from a guest.
use anyhow::{Result, bail};
use app_runtime::admission::{Declaration, Operation};
use serde_json::{Value, json};
use trust_network::{authorization::CircuitLimit, profiles, resources::Target};

#[derive(Clone, Copy)]
enum Child {
    Read,
    List,
    Submit,
}

impl Child {
    fn name(self) -> &'static str {
        match self {
            Self::Read => "Read",
            Self::List => "List",
            Self::Submit => "Submit",
        }
    }
}

fn children(operation: Operation) -> &'static [Child] {
    use Child::*;
    match operation {
        Operation::ReadText => &[Read],
        Operation::CreateText => &[Submit],
        Operation::ReviseText => &[Read, Submit],
        Operation::ListItems => &[List],
        Operation::ListChannels
        | Operation::ViewChannel
        | Operation::PostChannel
        | Operation::SaveChannelFile
        | Operation::ReadSnapshot
        | Operation::ReturnReference
        | Operation::ListApplications
        | Operation::ReviewApplication => &[],
    }
}

pub(super) fn limit(operation: Operation, target: Target) -> Result<CircuitLimit> {
    let mut capabilities = vec![];
    for child in children(operation) {
        let permission = match (child, target) {
            (Child::Read, Target::Item(_)) | (Child::List, Target::Collection(_)) => target.read(),
            (Child::Submit, Target::Item(_)) => target.submit(),
            _ => bail!("wrong text adapter target"),
        };
        capabilities.push((permission, target.scope()?));
    }
    if capabilities.is_empty() {
        bail!("local delivery cannot open a circuit");
    }
    Ok(CircuitLimit { capabilities })
}

pub(super) fn review(declaration: &Declaration) -> Vec<Value> {
    let mut requests = vec![];
    let Some(p) = &declaration.permissions else {
        return requests;
    };
    for &(op, scope) in p.required.iter().chain(&p.optional) {
        let calls = children(op);
        let mut row = json!({
            "operation": op,
            "scope": scope,
            "required": p.required.contains(&(op,scope)),
            "application_control": super::inspect::control(op),
            "host_support": if op.feature() == "applications" {
                "trusted application controls"
            } else if op.feature() == "intents" {
                "private channel with a network and selected persona"
            } else if op == Operation::ReadSnapshot {
                "isolated snapshot preview only"
            } else {
                "desktop with the corresponding library feature enabled"
            },
            "decision": match op {
                Operation::ListChannels | Operation::ViewChannel | Operation::SaveChannelFile => "fresh private channel approval",
                Operation::PostChannel => "fresh host approval and separate signing confirmation for a new event",
                Operation::ListApplications => "host asks before disclosing an inventory",
                Operation::ReviewApplication => "host reviews and confirms changes independently",
                Operation::ReadSnapshot => "explicit local preview",
                Operation::ListItems if declaration.list_on_open.is_some() => "list on direct launch under an existing grant, otherwise ask on request",
                Operation::ReadText | Operation::ListItems => "host asks unless a local rule applies",
                Operation::ReviseText | Operation::CreateText => "host asks unless a local rule applies, separate network signing confirmation",
                Operation::ReturnReference => "fresh host approval",
            },
            "guest_controls": match op {
                Operation::ListChannels => "no arguments",
                Operation::ViewChannel | Operation::SaveChannelFile => "live private reference",
                Operation::PostChannel => "live private reference and proposed text",
                Operation::ListApplications => "view",
                Operation::ReviewApplication => "local selection or release address",
                Operation::ReadText => "live selection",
                Operation::ReadSnapshot => "display of selected outcomes",
                Operation::CreateText | Operation::ReviseText => "inline UTF-8 text only",
                Operation::ListItems => "no arguments",
                Operation::ReturnReference => "accepted reference for the waiting caller",
            }
        });
        if matches!(
            op,
            Operation::ViewChannel | Operation::PostChannel | Operation::SaveChannelFile
        ) {
            let mut agent = vec!["CheckPersona", "SignIntroduction"];
            let operations = match op {
                Operation::ViewChannel => vec!["OpenChannel", "ReadChannel"],
                Operation::PostChannel => {
                    agent.push("SignRecord");
                    vec!["OpenChannel", "StoreAttachment", "Contribute"]
                }
                Operation::SaveChannelFile => vec!["OpenChannel", "ReadAttachment"],
                _ => unreachable!(),
            };
            row["network_adapter"] = json!({
                "local": [profiles::RUNTIME,"OpenCircuit"],
                "signer": [profiles::AGENT,agent],
                "issuer": [profiles::IRS,"ResolveCollection"],
                "assigned_provider": [profiles::CHANNEL,operations],
                "provider_sees": "persona, channel, event metadata and encrypted content. The workshop holds the key."
            });
        } else if !calls.is_empty() {
            let mut agent = vec!["SignIntroduction"];
            let edit = calls.iter().any(|c| matches!(c, Child::Submit));
            agent.insert(
                0,
                if edit {
                    "StartEditTask"
                } else {
                    "StartReadTask"
                },
            );
            agent.push("ActivateTask");
            agent.push("CheckPersona");
            if edit {
                agent.push("SignRecord");
            }
            row["network_adapter"] = json!({
                "local": [profiles::RUNTIME,"OpenCircuit"],
                "signer": [profiles::AGENT,agent],
                "issuer": [profiles::IRS,"ResolveCollection"],
                "assigned_provider": [profiles::IDS,calls.iter().map(|c|c.name()).collect::<Vec<_>>()],
                "provider_sees": if edit {"item and inline text"} else if op==Operation::ListItems {"notes collection and schema filter"} else {"selected item"},
            });
        }
        requests.push(row);
    }
    requests
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_network::{Address, Id, resources::Collection};

    #[test]
    fn control_examples_cannot_expand_the_signed_adapter() -> Result<()> {
        let notes = super::super::sandbox::verify(include_bytes!(
            "../../../../applications/fixtures/notes.tnapp"
        ))?;
        let requests = review(&notes);
        assert_eq!(requests.len(), 5);
        let list = requests
            .iter()
            .find(|r| r["operation"] == "list-items")
            .unwrap();
        assert_eq!(list["required"], false);
        assert!(list["decision"].as_str().unwrap().contains("direct launch"));
        assert_eq!(list["scope"], "collection");
        assert_eq!(
            list["network_adapter"]["assigned_provider"],
            json!([profiles::IDS, ["List"]])
        );
        let edit = requests
            .iter()
            .find(|r| r["operation"] == "revise-text")
            .unwrap();
        let control = &edit["application_control"];
        assert_eq!(control["level"], "Checked operation and fields");
        assert_eq!(
            control["encryption_recipients"],
            "No value sealing. The assigned IDS can read it"
        );
        assert!(!serde_json::to_string(&requests)?.contains("opaque"));
        let observe = super::super::sandbox::verify(include_bytes!(
            "../../../../applications/fixtures/observe.tnapp"
        ))?;
        let requests = review(&observe);
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0]["application_control"]["level"],
            "Local snapshot only"
        );
        assert!(requests[0].get("network_adapter").is_none());
        Ok(())
    }

    #[test]
    fn channel_review_separates_reading_files_and_new_signatures() -> Result<()> {
        let chat = super::super::sandbox::verify(include_bytes!(
            "../../../../applications/fixtures/chat.tnapp"
        ))?;
        let requests = review(&chat);
        assert_eq!(requests.len(), 3);
        for (op, downstream) in [
            ("view-channel", vec!["OpenChannel", "ReadChannel"]),
            (
                "post-channel",
                vec!["OpenChannel", "StoreAttachment", "Contribute"],
            ),
            ("save-channel-file", vec!["OpenChannel", "ReadAttachment"]),
        ] {
            let row = requests.iter().find(|r| r["operation"] == op).unwrap();
            let adapter = &row["network_adapter"];
            assert_eq!(
                adapter["assigned_provider"],
                json!([profiles::CHANNEL, downstream])
            );
            assert_eq!(
                adapter["signer"][1]
                    .as_array()
                    .unwrap()
                    .contains(&json!("SignRecord")),
                op == "post-channel"
            );
        }
        Ok(())
    }

    #[test]
    fn a_text_permission_never_opens_a_collection_write() -> Result<()> {
        let collection = Collection::named(Id::new()?, "notes");
        let item = collection.item(Address::of(b"Friday"));
        for op in Operation::ALL {
            assert_eq!(
                limit(op, Target::Collection(collection)).is_ok(),
                op == Operation::ListItems
            );
            let allowed = limit(op, Target::Item(item));
            if matches!(
                op,
                Operation::ReturnReference
                    | Operation::ListItems
                    | Operation::ListChannels
                    | Operation::ViewChannel
                    | Operation::PostChannel
                    | Operation::SaveChannelFile
                    | Operation::ReadSnapshot
                    | Operation::ListApplications
                    | Operation::ReviewApplication
            ) {
                assert!(allowed.is_err());
                continue;
            }
            let allowed = allowed?;
            assert!(allowed.supported(profiles::IDS));
            assert_eq!(allowed.capabilities.len(), children(op).len());
            for ((permission, scope), child) in allowed.capabilities.iter().zip(children(op)) {
                assert_eq!(permission.name(), child.name());
                assert_eq!(*scope, item.scope()?);
            }
        }
        Ok(())
    }
}
