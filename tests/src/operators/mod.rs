//! Independent operators. Public attachments pin the network entry points.
//! Each daemon owns one wallet and one private directory.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs::File, io::Write, path::Path, sync::Mutex};
use {
    crypto::{Credential, Signed, Wallet},
    service_host::Network,
    store::load,
    transport::{self},
};
pub mod catalog;
pub use service_host::{directory_host as directory, relay};
pub use swarm::account;
use swarm::decisions;
use transport::{endpoint::Stream, pipe};

/// Keep the provider's verdict even when the client drops the reply.
fn record(evidence: &Mutex<File>, event: directory::IdsDispatch) {
    let mut row = serde_json::to_vec(&serde_json::json!({
        "caller": event.caller,
        "limited": event.limited,
        "operation": event.operation,
        "collection": event.collection,
        "ok": event.ok,
    }))
    .expect("encode IDS evidence");
    row.push(b'\n');
    assert!(
        evidence.lock().unwrap().write_all(&row).is_ok(),
        "could not record IDS evidence"
    );
}

/// Serve each circuit on its own pair of stream handles. Never receive a
/// directory name from a peer. The operator chooses it at process startup.
pub fn serve(path: &Path, role: &str, endpoint: &Path) -> Result<()> {
    let lab = Network::open(path)?;
    ensure!(lab.access.is_some(), "expected an operator attachment");
    let owner: Wallet = load(&path.join("wallet.json"))?;
    if role == "swarm" {
        swarm::offer(&path.join("offer.json"))?.verify(owner.credential())?;
    } else {
        ensure!(
            lab.attachment.role(role)? == owner.credential(),
            "wrong service wallet"
        );
    }
    let evidence = if role == "ids" && std::env::var("TN_TEST_IDS_EVIDENCE").as_deref() == Ok("1") {
        Some(Mutex::new(
            File::options()
                .append(true)
                .create(true)
                .open(path.join("ids-evidence.jsonl"))?,
        ))
    } else {
        None
    };
    let mut listener = pipe::Listener::bind(endpoint)?;
    std::thread::scope(|scope| -> Result<()> {
        loop {
            let stream = match listener.accept() {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("operator rendezvous: {e:#}");
                    continue;
                }
            };
            let lab = &lab;
            let owner = &owner;
            let evidence = evidence.as_ref();
            scope.spawn(move || {
                if let Some(file) = evidence {
                    if directory::serve_observed_ids(lab, owner, stream, |event| {
                        record(file, event)
                    })
                    .is_err()
                    {
                        eprintln!("ids: observed circuit interrupted");
                    }
                    return;
                }
                let handle = || -> Result<()> {
                    match role {
                        "network" | "ids" => directory::serve(lab, role, owner, stream),
                        "swarm" => {
                            let (input, output) = stream.split();
                            swarm::service::serve(lab, path, input, output)
                        }
                        "catalog" => catalog::serve(lab, stream),
                        "collection" | "delegate" | "clearer" | "payment" => {
                            decisions::serve(lab, role, stream)
                        }
                        _ => anyhow::bail!("unknown operator role"),
                    }
                };
                if let Err(e) = handle() {
                    eprintln!("{role}: {e:#}");
                }
            });
        }
    })
}
