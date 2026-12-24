//! Only the running network console can approve a local status change.
use super::Pins;
use anyhow::{Context, Result};
use crypto::Id;
use protocol::resolution::{Participation, SubjectStatus};
use serde_json::{Value, json};
use std::path::Path;

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Change {
    Suspend,
    Reinstate,
    Expel,
}

pub fn grants(pins: &Pins, subject: Id) -> Result<Value> {
    let home = pins
        .network
        .endpoint
        .local_path()?
        .parent()
        .context("missing operator home")?;
    let rights = identity::collections::direct_grants(
        &home.join("ids/providers"),
        pins.ids,
        pins.network.issuer,
        subject,
    )?;
    let mut rows = Vec::new();
    for (collection, grant) in rights {
        rows.push(json!({
            "owner": collection.subject.to_string(),
            "collection": collection.collection.to_string(),
            "grant": grant.reference()?.to_string(),
            "profile": grant.body.profile,
            "scope": grant.body.scope,
            "permissions": grant.body.rights.permissions(),
            "through": grant.body.through,
        }));
    }
    Ok(Value::Array(rows))
}

pub fn command(
    home: &Path,
    pins: &Pins,
    subject: Id,
    request: Option<(Change, u64)>,
) -> Result<()> {
    let receipt = request
        .map(|(action, revision)| {
            let status = match action {
                Change::Suspend => Participation::Suspended,
                Change::Reinstate => Participation::Active,
                Change::Expel => Participation::Expelled,
            };
            client::local_operator::set_status(
                &pins.network,
                SubjectStatus {
                    subject,
                    revision,
                    status,
                },
            )
        })
        .transpose()?;
    let dir = directory::Directory::attach(&home.join("network/providers"), pins.network.issuer);
    let current = dir.subject_status(subject)?;
    println!(
        "{}",
        json!({
            "network": pins.network.issuer.id.to_string(),
            "subject": subject.to_string(),
            "status": current.as_ref().map_or(Participation::Active, |r| r.body.status),
            "revision": current.as_ref().map_or(0, |r| r.body.revision),
            "receipt": receipt,
            "local_ids_grants": grants(pins, subject)?,
        })
    );
    Ok(())
}
