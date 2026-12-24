//! Trusted sibling processes own the operator homes and agent vault.
pub mod named;
use crate::local::{Home, load, save};
use anyhow::{Context, Result, ensure};
use serde_json::Value;
use std::{
    env, fs,
    os::unix::{fs::MetadataExt, process::CommandExt},
    process::Command,
};
use trust_network::Authority;

fn sibling(name: &str) -> Result<Command> {
    Ok(Command::new(env::current_exe()?.with_file_name(name)))
}

fn node(home: &Home) -> Result<Command> {
    let mut cmd = sibling("tn-node")?;
    cmd.arg("--home").arg(home.path("operator"));
    Ok(cmd)
}

fn result(command: &mut Command) -> Result<Value> {
    let output = command.output().context("install tn-node alongside tn")?;
    ensure!(
        output.status.success(),
        "operator failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(serde_json::from_slice(&output.stdout)?)
}

pub fn init(home: &Home, alias: &str, console_stdin: bool, routed: bool) -> Result<Value> {
    let pin = home.network(alias)?;
    let existing = home.path("operator").try_exists()?;
    ensure!(
        existing || !pin.try_exists()?,
        "network name already attached"
    );
    let vault = home.path("vault.json");
    if !vault.try_exists()? {
        ensure!(
            !existing,
            "participant vault missing, restore it before retrying"
        );
        let mut init = sibling("tn-agent")?;
        init.arg("--home").arg(home.path("")).arg("init");
        if console_stdin {
            init.arg("--console-stdin");
        }
        ensure!(init.status()?.success(), "agent initialization failed");
    }
    let m = fs::symlink_metadata(vault)?;
    ensure!(
        m.is_file() && m.mode() & 0o077 == 0,
        "expected private agent vault"
    );
    let mut init = node(home)?;
    init.arg("init").arg(alias);
    if routed {
        init.arg("--routed");
    }
    let view = result(&mut init)?;
    let network: Authority = serde_json::from_value(view["network"].clone())?;
    if pin.try_exists()? {
        let prior: Authority = load(&pin)?;
        ensure!(network.same_pin(&prior), "conflicting network attachment");
    } else {
        save(&pin, &network, false)?;
    }
    Ok(view)
}

pub fn start(
    home: &Home,
    console_stdin: bool,
    limit: u16,
    archive: bool,
    supplier: Option<trust_network::Id>,
    records: bool,
    link_policy: Option<&std::path::Path>,
) -> Result<Value> {
    let mut start = node(home)?;
    start
        .arg("start")
        .arg("--revision-limit")
        .arg(limit.to_string());
    if console_stdin {
        start.arg("--console-stdin");
    }
    if let Some(path) = link_policy {
        start.arg("--link-policy").arg(path);
    }
    if archive {
        start.arg("--archive");
    }
    if records {
        start.arg("--records");
    }
    if let Some(id) = supplier {
        start.arg("--supplier").arg(id.to_string());
    }
    Err(start.exec()).context("starting tn-node")
}

pub fn status(home: &Home, stop: bool) -> Result<Value> {
    result(node(home)?.arg(if stop { "stop" } else { "status" }))
}
