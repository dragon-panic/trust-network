//! Requests for an operator decision at a local IPC attachment.
//! The console can decline either request. Verify decisions through the
//! directory before relying on them.
use crate::Authority;
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Signer};
use protocol::resources::transfer::Handoff;
use protocol::{
    resolution::{Registration, SubjectStatus},
    resources::Collection,
};
use serde::{Deserialize, Serialize};
use std::{os::unix::net::UnixStream, time::Duration};

/// Local requests carry no operator power or participant key material.
#[derive(Serialize, Deserialize)]
pub enum Request {
    CreateChannel(Workshop),
    ManageChannel(Manage),
    SetStatus(SubjectStatus),
    PeerAuthority(Id),
    ReplacePeer {
        expected: Address,
        next: Credential,
        revision: u64,
    },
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
        Request::SetStatus(change) => set_status(network, change).map(drop),
        Request::PeerAuthority(peer) => peer_authority(network, peer).map(drop),
        Request::ReplacePeer {
            expected,
            next,
            revision,
        } => replace_peer(network, expected, next, revision).map(drop),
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

/// Ask the selected operator to approve one local status revision.
/// An earlier receipt recovered on retry does not prove current status.
pub fn set_status(network: &Authority, change: SubjectStatus) -> Result<Signed<SubjectStatus>> {
    let receipt: Signed<SubjectStatus> = request(network, Request::SetStatus(change))?;
    receipt.verify(network.issuer)?;
    ensure!(
        receipt.body == change && change.revision > 0,
        "wrong status decision"
    );
    Ok(receipt)
}

/// Inspect the local operator's peer pin without contacting that peer.
pub fn peer_authority(network: &Authority, peer: Id) -> Result<(u64, Option<Credential>)> {
    let (revision, current): (u64, Option<Credential>) =
        request(network, Request::PeerAuthority(peer))?;
    ensure!(
        current.is_some() == (revision > 0) && current.is_none_or(|pin| pin.id == peer),
        "wrong operator peer"
    );
    Ok((revision, current))
}

/// Ask the operator to compare the installed key fingerprint and approve a
/// new credential for this peer GUID. Participant attachments are separate.
pub fn replace_peer(
    network: &Authority,
    expected: Address,
    next: Credential,
    revision: u64,
) -> Result<u64> {
    ensure!(
        revision > 0 && next.id != network.issuer.id && expected != Address::of(&next.key),
        "expected a different peer key"
    );
    let (updated, installed): (u64, Credential) = request(
        network,
        Request::ReplacePeer {
            expected,
            next,
            revision,
        },
    )?;
    ensure!(
        installed == next && revision.checked_add(1) == Some(updated),
        "wrong replacement peer"
    );
    Ok(updated)
}

/// Requested local setup. Only the workshop console can approve the audience.
/// A retry must repeat the whole request, including its operation identity.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workshop {
    pub operation: Id,
    pub title: String,
    pub administrator: Id,
    pub members: Vec<Id>,
    pub directory: Id,
    pub retention_days: u32,
}

pub fn create_channel(
    network: &Authority,
    proposal: Workshop,
) -> Result<Signed<protocol::channel::Definition>> {
    let reply: Signed<protocol::channel::Definition> =
        request(network, Request::CreateChannel(proposal.clone()))?;
    reply.verify(network.issuer)?;
    let d = &reply.body;
    d.validate(None)?;
    ensure!(
        d.channel.network == network.issuer
            && d.title == proposal.title
            && d.administrator == proposal.administrator
            && d.retention_days == proposal.retention_days
            && d.discovery.id == proposal.directory,
        "wrong channel creation receipt"
    );
    Ok(reply)
}

/// These are requests for a network decision. They carry no authority by
/// themselves. A removal always replaces both secrets before resuming.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stewardship {
    Remove(Id),
    Rotate { content: bool, topic: bool },
    Appoint(Id),
    Hide(protocol::channel::Pin),
    Reveal(protocol::channel::Pin),
    Retire,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manage {
    pub channel: protocol::channel::Channel,
    pub expected: u64,
    pub action: Stewardship,
}

pub fn manage_channel(
    network: &Authority,
    proposal: Manage,
) -> Result<Signed<protocol::channel::Definition>> {
    ensure!(proposal.channel.network == network.issuer, "wrong workshop");
    let channel = proposal.channel;
    let advance = if matches!(
        proposal.action,
        Stewardship::Remove(_) | Stewardship::Rotate { .. }
    ) {
        2
    } else {
        1
    };
    let revision = proposal
        .expected
        .checked_add(advance)
        .context("invalid revision")?;
    let reply: Signed<protocol::channel::Definition> =
        request(network, Request::ManageChannel(proposal))?;
    reply.verify(network.issuer)?;
    ensure!(
        reply.body.channel == channel
            && reply.body.actor == network.issuer.id
            && reply.body.revision == revision,
        "wrong workshop receipt"
    );
    Ok(reply)
}
