//! Independent operators. Public attachments pin the network entry points.
//! Each daemon owns one wallet and one private directory.
use crate::{
    crypto::{Credential, Id, Signed, Wallet},
    lab::Lab,
    reader::load,
    transport::{self, Channel},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub mod catalog;
pub(crate) mod decisions;
mod pipe;
pub use pipe::Pipe;
pub mod directory;
pub const PROFILE: &str = "kerux/operators/1";

#[derive(Clone, Deserialize, Serialize)]
pub struct Authority {
    pub issuer: Credential,
    pub endpoint: PathBuf,
}

#[derive(Deserialize)]
pub struct Access {
    pub networks: BTreeMap<String, Authority>,
}
impl Access {
    pub fn authority(&self, id: Id) -> Result<&Authority> {
        self.networks
            .values()
            .find(|a| a.issuer.id == id)
            .context("network not accepted at this endpoint")
    }
}

pub fn connect(path: &Path) -> Result<Pipe> {
    Pipe::connect(path).with_context(|| format!("service unavailable at {}", path.display()))
}

impl Lab {
    pub fn authority(&self) -> Result<&Authority> {
        let network = self.attachment.role("network")?;
        let a = self
            .access
            .as_ref()
            .context("expected an operator attachment")?
            .authority(network.id)?;
        ensure!(a.issuer == network, "network differs from attachment");
        Ok(a)
    }
    pub fn resolve(&self, id: Id) -> Result<directory::Record> {
        self.authority()?.resolve(id)
    }
    pub fn channel(&self, actor: &Wallet, service: Credential) -> Result<Channel<Pipe, Pipe>> {
        let record = self.resolve(service.id)?;
        ensure!(
            record.credential == service,
            "service differs from attachment"
        );
        let stream = connect(&record.endpoint.context("service has no route")?)?;
        Channel::connect(
            stream.try_clone()?,
            stream,
            self.authority()?.issuer.id,
            actor,
            service,
        )
    }
}

/// Serve each circuit on its own pair of stream handles. Never receive a
/// directory name from a peer. The operator chooses it at process startup.
pub fn serve(path: &Path, role: &str, endpoint: &Path) -> Result<()> {
    let lab = Lab::open(path)?;
    ensure!(lab.access.is_some(), "expected an operator attachment");
    let owner: Wallet = load(&path.join("wallet.json"))?;
    if role == "swarm" {
        crate::swarm::offer(&path.join("offer.json"))?.verify(owner.credential())?;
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
                            crate::swarm::service::serve(lab, path, stream.try_clone()?, stream)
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

/// Forward opaque framed messages to a resolved endpoint. A transport can
/// interrupt either direction without accessing service keys or journals.
pub fn relay(lab: &Lab, target: Credential) -> Result<()> {
    let service = lab.resolve(target.id)?;
    ensure!(service.credential == target, "wrong relay destination");
    let mut stream = connect(&service.endpoint.context("no service endpoint")?)?;
    let mut source = std::io::stdin().lock();
    let mut sink = std::io::stdout().lock();
    while let Some(bytes) = transport::packet(&mut source)? {
        transport::send(&mut stream, &bytes)?;
        let reply = transport::packet(&mut stream)?.context("missing service reply")?;
        transport::send(&mut sink, &reply)?;
    }
    Ok(())
}

pub fn account(
    lab: &Lab,
    actor: &Wallet,
    owner: Id,
) -> Result<Signed<crate::payment::budget::Account>> {
    let result: Signed<crate::payment::budget::Account> =
        decisions::Decision::Account(owner).call(lab, actor)?;
    result.verify(lab.attachment.role("payment")?)?;
    ensure!(result.body.owner == owner, "unrelated account statement");
    Ok(result)
}
