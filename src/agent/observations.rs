//! Only local classifications enter activity history. Neither the signing
//! schema supplied by a caller nor any field from an error is copied.
use super::{Reply, Request, Response};
use crate::{
    Statement,
    activity::{
        Capture, Category, Claim, Direction, Evidence, Operation, Outcome, Peer, Recipient, Rule,
        Scope, Source, Trace,
    },
};
use anyhow::{Context, Result};
use serde::Deserialize;
use std::io::{Read, Write};

impl Request {
    /// Closed operation vocabulary for the agent audit and its local clients.
    pub fn audit_operation(&self) -> &'static str {
        use crate::{
            Connect,
            audit::Audit,
            resolution::{KeyChange, Registration},
            resources::{Record, schema::Schema},
        };
        match self {
            Request::Secrets { .. } => "secrets",
            Request::Backup(_) => "backup",
            Request::Retention { .. } => "retain",
            Request::Transfer(_) => "transfer",
            Request::Reader { previous, .. } | Request::ReaderAs { previous, .. } => {
                if previous.is_some() {
                    "withdraw"
                } else {
                    "grant"
                }
            }
            Request::Private { .. } | Request::PrivateAs { .. } => "private",
            Request::ManagerReadTask { .. } => "read_task",
            Request::PrepareTask { task, .. } => match **task {
                super::task::Task::Read(_) => "read_task",
                super::task::Task::Edit { .. } => "edit_task",
            },
            Request::ActivateTask { .. } => "activate_task",
            Request::Check { .. } => "check",
            Request::Applications | Request::ApplicationsAt(_) => "applications",
            Request::Manage { .. } => "manage",
            Request::Choose { .. } => "choose",
            Request::Activate { .. } => "activate",
            Request::List => "list",
            Request::Lock => "lock",
            Request::Create { .. } => "create",
            Request::Import { .. } => "import",
            Request::Sign { schema, .. } | Request::SignAs { schema, .. } => {
                match schema.as_str() {
                    Connect::SCHEMA => "connect",
                    Registration::SCHEMA => "register",
                    KeyChange::SCHEMA => "rotate",
                    Record::SCHEMA => "record",
                    Schema::SCHEMA => "schema",
                    Audit::SCHEMA => "audit",
                    crate::custody::Order::SCHEMA => "delivery",
                    crate::custody::Ack::SCHEMA => "acknowledge",
                    _ => "unsupported",
                }
            }
        }
    }
}

fn operation(name: &str) -> Option<Operation> {
    Some(match name {
        "record" => Operation::SignRecord,
        "connect" => Operation::SignIntroduction,
        "list" => Operation::ListKeys,
        "choose" | "activate" => Operation::SelectPersona,
        "check" => Operation::CheckPersona,
        "grant" | "withdraw" => Operation::ChangeReader,
        "private" => Operation::PrivateValue,
        "rotate" | "register" | "schema" | "audit" | "delivery" | "acknowledge" | "retain"
        | "unsupported" => Operation::SignOther,
        "read_task" => Operation::StartReadTask,
        "edit_task" => Operation::StartEditTask,
        "activate_task" => Operation::ActivateTask,
        "unlock" | "idle" | "lock" | "invalid" | "backup" | "secrets" | "transfer" | "manage"
        | "applications" | "create" | "import" => Operation::AgentRequest,
        _ => return None,
    })
}

fn describe(request: &Request) -> (Operation, Scope, Category) {
    use super::private::Access;
    let op = operation(request.audit_operation()).unwrap_or(Operation::AgentRequest);
    match request {
        Request::Private { domain, operation }
        | Request::PrivateAs {
            domain, operation, ..
        } => {
            let collection = domain.collection;
            let (scope, category) = match operation {
                Access::Seal { key, .. } => (Scope::item(collection.item(*key)), Category::Record),
                Access::Read { stored, .. } | Access::Copy { stored } => {
                    (Scope::item(stored.record.body.item), Category::Record)
                }
                Access::Initialize | Access::Rotate { .. } => {
                    (Scope::Collection(collection.collection), Category::Metadata)
                }
            };
            return (op, scope, category);
        }
        Request::Reader { details, .. } | Request::ReaderAs { details, .. } => {
            let scope = details
                .access
                .item()
                .map_or(Scope::Collection(details.collection.collection), |key| {
                    Scope::item(details.collection.item(key))
                });
            return (op, scope, Category::Statement);
        }
        _ => {}
    }
    let (scope, category) = match op {
        Operation::SignRecord => {
            #[derive(Deserialize)]
            struct Target {
                item: crate::resources::Item,
            }
            let target = match request {
                Request::Sign { body, .. } | Request::SignAs { body, .. } => {
                    serde_json::from_str::<Target>(body).ok()
                }
                _ => None,
            };
            (
                target.map_or(Scope::Unknown, |t| Scope::item(t.item)),
                Category::Record,
            )
        }
        Operation::SignIntroduction => (Scope::Persona, Category::Introduction),
        Operation::SignOther => (Scope::Persona, Category::Statement),
        Operation::SelectPersona | Operation::CheckPersona | Operation::ListKeys => {
            (Scope::Persona, Category::Persona)
        }
        _ => (Scope::Session, Category::Metadata),
    };
    (op, scope, category)
}

/// Keep the request, its connection and its validation in the same attempt.
/// In particular a complete but invalid signature is never acknowledged.
pub(super) fn exchange<S: Read + Write, T>(
    trace: &Trace,
    open: impl FnOnce() -> Result<S>,
    request: Request,
    check: impl FnOnce(Reply) -> Result<T>,
) -> Result<(S, T)> {
    let (operation, scope, category) = if trace.enabled() {
        describe(&request)
    } else {
        (Operation::AgentRequest, Scope::Session, Category::Metadata)
    };
    let attempt = trace.attempt(operation, Recipient::Agent, scope);
    let mut outcome = Outcome::LocalFailure;
    let result = (|| {
        let mut stream = open()?;
        let bytes = serde_json::to_vec(&request)?;
        outcome = Outcome::Unknown;
        transport::send(&mut stream, &bytes)?;
        attempt.sent(Direction::Out, category);
        let bytes = transport::packet(&mut stream)?.context("agent closed without replying")?;
        let reply = serde_json::from_slice::<Response>(&bytes)?.map_err(|error| {
            outcome = Outcome::Refused;
            anyhow::Error::msg(error)
        })?;
        let value_returned = matches!(
            &reply,
            Reply::Private(super::private::Output::Opened(_) | super::private::Output::Prepared(_))
        );
        let value = check(reply)?;
        if value_returned {
            attempt.access(Direction::In, Category::Record);
        }
        if operation == Operation::SignRecord {
            attempt.trust(Claim::Record, Evidence::OwnerSignature);
        }
        outcome = Outcome::Acknowledged;
        Ok((stream, value))
    })();
    attempt.finish(outcome);
    result
}

/// Redact records the local operator already holds. This function does not
/// open the mandatory log or contact the agent. No request fingerprint,
/// path, guest, persona or client-supplied action is used to link decisions.
pub fn activity_from_audit(bytes: &[u8], capacity: usize) -> Capture {
    #[derive(Deserialize)]
    struct Decision<'a> {
        time: u64,
        peer: Option<Peer>,
        operation: &'a str,
        decision: &'a str,
        confirmation: Option<bool>,
    }
    let capture = Capture::new(Source::Agent, capacity);
    for line in bytes.split_inclusive(|b| *b == b'\n') {
        let Ok(d) = serde_json::from_slice::<Decision>(line) else {
            capture.gap();
            continue;
        };
        let Some(op) = operation(d.operation) else {
            capture.gap();
            continue;
        };
        let allowed = match d.decision {
            "allow" => true,
            "deny" => false,
            _ => {
                capture.gap();
                continue;
            }
        };
        let rule = if d.confirmation == Some(allowed) {
            Rule::Confirmation
        } else {
            Rule::AgentPolicy
        };
        capture.audit(d.time, d.peer, op, rule, allowed);
    }
    capture
}

#[cfg(test)]
mod tests;
