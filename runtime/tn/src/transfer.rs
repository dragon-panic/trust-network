//! Prepare a local inventory for the trusted chooser. Received context
//! preferences remain proposals until reviewed in their own pinned context.
use crate::{
    local::{Home, Pin, label, load, names, save},
    preferences, private,
};
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::OpenOptionsExt, path::PathBuf};
use trust_network::{
    Address,
    agent::transfer::{self, Context, Operation, Outcome, Persona},
};

pub fn send(home: &Home, request: PathBuf, file: PathBuf, expected: Address) -> Result<Value> {
    ensure!(!file.try_exists()?, "destination exists");
    let mut choices = vec![];
    for name in home.identities()? {
        let subject = home.subject(&name)?;
        let mut contexts = vec![];
        for network in names(&home.path("networks"))? {
            let pin = Pin {
                issuer: home.authority(&network)?.issuer,
                network: network.clone(),
                subject,
                identity: name.clone(),
            };
            let dir = pin.directory(home)?;
            contexts.push(Context {
                name: network,
                issuer: pin.issuer,
                preferences: json!(preferences::read(&dir)?),
                access: private::choices(&dir, &pin)?,
            });
        }
        choices.push(Persona {
            name,
            subject,
            contexts,
            keys: vec![],
        });
    }
    let Outcome::Sent(package) = home.agent().transfer(Operation::Select {
        recipient: load(&request)?,
        expected,
        choices,
    })?
    else {
        anyhow::bail!("missing package")
    };
    private::save_transfer(file, &package)?;
    Ok(json!({"fingerprint":transfer::fingerprint(&package)?.to_string()}))
}

pub fn accept(home: &Home, file: PathBuf, expected: Address) -> Result<Value> {
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(home.path(".transfer.lock"))?;
    lock.lock()?;
    let mut existing = vec![];
    for name in home.identities()? {
        existing.push((name.clone(), home.subject(&name)?));
    }
    let mut pins = vec![];
    for name in names(&home.path("networks"))? {
        pins.push((name.clone(), home.authority(&name)?.issuer));
    }
    let Outcome::Installed(selected) = home.agent().transfer(Operation::Install {
        package: load(&file)?,
        expected,
        pins: pins.iter().map(|(_, v)| *v).collect(),
        existing,
    })?
    else {
        anyhow::bail!("wrong transfer type")
    };
    for p in &selected {
        let path = home.path("received").join(label(&p.name)?);
        if path.try_exists()? {
            ensure!(
                load::<trust_network::Id>(&path)? == p.subject,
                "persona conflict"
            );
        } else {
            save(&path, &p.subject, false)?;
        }
        for c in &p.contexts {
            let matches: Vec<_> = pins.iter().filter(|(_, v)| *v == c.issuer).collect();
            let [(network, _)] = matches.as_slice() else {
                anyhow::bail!("select an unambiguous trusted network pin")
            };
            let pin = Pin {
                identity: p.name.clone(),
                network: network.clone(),
                subject: p.subject,
                issuer: c.issuer,
            };
            let dir = pin.directory(home)?;
            let document = json!({"format":"tn/preferences/1","subject":p.subject,"issuer":c.issuer,"preferences":c.preferences});
            let path = dir.join("received-preferences").join(expected.to_string());
            if !path.try_exists()? {
                save(&path, &document, false)?;
            }
            for k in &c.access {
                private::received(home, &pin, k)?;
            }
        }
    }
    Ok(json!({"received":selected.len(),"fingerprint":expected.to_string()}))
}

pub fn review(
    home: &Home,
    ctx: Option<&Pin>,
    package: Option<Address>,
    apply: Option<Address>,
) -> Result<Value> {
    let pin = home.context(ctx)?.0;
    let dir = pin.directory(home)?.join("received-preferences");
    let file = if let Some(p) = package {
        dir.join(p.to_string())
    } else {
        let files = names(&dir)?;
        ensure!(
            files.len() == 1,
            "use --package to select a received package fingerprint"
        );
        dir.join(&files[0])
    };
    preferences::restore(home, &pin, load(&file)?, apply)
}
