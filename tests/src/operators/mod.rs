//! Independent operators. Public attachments pin the network entry points.
//! Each daemon owns one wallet and one private directory.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::Path;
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
            scope.spawn(move || {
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
