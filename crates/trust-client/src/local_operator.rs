//! Requests for an operator decision at a local IPC attachment.
//! The console can decline either request. Verify decisions through the
//! directory before relying on them.
use crate::Authority;
use anyhow::{Context, Result, ensure};
use crypto::{Credential, Id, Signed, Signer};
use protocol::resources::transfer::Handoff;
use protocol::{resolution::Registration, resources::Collection};
use serde::{Deserialize, Serialize};
use std::{os::unix::net::UnixStream, time::Duration};

/// Local requests carry no operator power or participant key material.
#[derive(Serialize, Deserialize)]
pub enum Request {
    OfferFederation(crate::federation::Terms),
    ConsiderFederation {
        peer: Credential,
        agreement: Box<Signed<crate::federation::Agreement>>,
        stop: bool,
    },
    Permit {
        operation: Id,
        actor: Id,
        service: Id,
        allowed: bool,
    },
    Offer(crate::invitation::Reference),
    WithdrawOffer(Id),
    Redeem(Box<Signed<crate::invitation::Claim>>),
    Enroll(Signed<Registration>),
    EnrollService(Signed<Registration>),
    Host {
        registration: Signed<Registration>,
        endpoint: std::path::PathBuf,
    },
    Admit {
        operation: Id,
        actor: Id,
        provider: Credential,
    },
    Lookup {
        operation: Id,
        collection: Collection,
        reader: Id,
        allowed: bool,
    },
    Switch(Box<Handoff>),
    Assign {
        owner: Credential,
        collection: Collection,
    },
}

pub fn apply(network: &Authority, operation: Request) -> Result<()> {
    match operation {
        Request::Permit {
            operation,
            actor,
            service,
            allowed,
        } => permit(network, operation, actor, service, allowed).map(drop),
        Request::Lookup {
            operation,
            collection,
            reader,
            allowed,
        } => permit_lookup(network, operation, collection, reader, allowed).map(drop),
        other => request(network, other),
    }
}
pub(crate) fn request<R: serde::de::DeserializeOwned>(
    network: &Authority,
    request: Request,
) -> Result<R> {
    let local = network.connection_method()?.local_path()?.join("apply");
    ensure!(
        network.resolve(network.issuer.id)?.credential == network.issuer,
        "network pin mismatch"
    );
    let mut socket = UnixStream::connect(local).context("local operator unavailable")?;
    socket.set_read_timeout(Some(Duration::from_secs(130)))?;
    socket.set_write_timeout(Some(Duration::from_secs(5)))?;
    transport::send(&mut socket, &serde_json::to_vec(&request)?)?;
    let bytes = transport::packet(&mut socket)?.context("operator decision unknown")?;
    let result: Result<R, String> = serde_json::from_slice(&bytes)?;
    result.map_err(anyhow::Error::msg)
}

/// Sign with the operator as recovery authority, then check current recognition.
pub fn enroll(network: &Authority, actor: &impl Signer) -> Result<()> {
    let registration = actor.sign(Registration {
        network: network.issuer.id,
        recovery: network.issuer,
    })?;
    apply(network, Request::Enroll(registration))?;
    ensure!(
        network.resolve(actor.id())?.credential == actor.credential(),
        "registration unconfirmed"
    );
    Ok(())
}

/// Ask for initial placement only. The owner's definition still requires
/// fresh lookup, circuit admission and service authorization.
pub fn assign(network: &Authority, actor: &impl Signer, collection: Collection) -> Result<()> {
    ensure!(
        actor.id() == collection.subject,
        "expected collection owner"
    );
    apply(
        network,
        Request::Assign {
            owner: actor.credential(),
            collection,
        },
    )
}

pub fn permit(
    network: &Authority,
    operation: Id,
    actor: Id,
    service: Id,
    allowed: bool,
) -> Result<Signed<protocol::ConnectPermission>> {
    let receipt: Signed<protocol::ConnectPermission> = request(
        network,
        Request::Permit {
            operation,
            actor,
            service,
            allowed,
        },
    )?;
    receipt.verify(network.issuer)?;
    ensure!(
        receipt.body.operation == operation
            && receipt.body.actor == actor
            && receipt.body.service == service
            && receipt.body.allowed == allowed,
        "wrong admission decision"
    );
    Ok(receipt)
}

pub fn permit_lookup(
    network: &Authority,
    operation: Id,
    collection: Collection,
    reader: Id,
    allowed: bool,
) -> Result<Signed<protocol::resolution::LookupPermission>> {
    let receipt: Signed<protocol::resolution::LookupPermission> = request(
        network,
        Request::Lookup {
            operation,
            collection,
            reader,
            allowed,
        },
    )?;
    receipt.verify(network.issuer)?;
    ensure!(
        receipt.body.operation == operation
            && receipt.body.collection == collection
            && receipt.body.reader == reader
            && receipt.body.allowed == allowed,
        "wrong lookup decision"
    );
    Ok(receipt)
}
