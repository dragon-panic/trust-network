//! Serialize decisions at the trusted local console. Registration and
//! assignment are independent of the owner's subsequent IDS requests.
mod offers;
mod workshop;
use super::Pins;
use anyhow::{Context, Result, ensure};
use client::local_operator::Request;
use crypto::{Address, Wallet};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use service_host::{
    Network,
    directory_host::{self, Enrollment},
};
use std::{
    fs::File,
    io::Read,
    os::unix::net::UnixStream,
    time::{Duration, Instant},
};

fn approve(console: &mut File) -> Result<()> {
    eprintln!("Type yes to approve >");
    confirm(console)
}

pub(super) fn confirm(console: &mut File) -> Result<()> {
    let deadline = Instant::now() + Duration::from_secs(120);
    let mut line = Vec::new();
    loop {
        let left = deadline
            .checked_duration_since(Instant::now())
            .context("operator timeout")?;
        ensure!(
            poll(
                &mut [PollFd::new(console, PollFlags::IN)],
                Some(&Timespec::try_from(left)?)
            )? > 0,
            "operator timeout"
        );
        let mut byte = [0];
        if console.read(&mut byte)? == 0 {
            anyhow::bail!("operator declined")
        }
        if byte[0] == b'\n' {
            break;
        }
        ensure!(line.len() < 64, "operator declined");
        line.push(byte[0]);
    }
    ensure!(line == b"yes", "operator declined");
    Ok(())
}

pub fn handle(
    stream: &mut UnixStream,
    console: &mut File,
    pins: &Pins,
    lab: &Network,
    admin: &Wallet,
    services: &[crypto::Id],
) -> Result<serde_json::Value> {
    let bytes = transport::packet(stream)?.context("missing application")?;
    let dir = lab.directory()?;
    let request = serde_json::from_slice(&bytes)?;
    match request {
        Request::ManageChannel(proposal) => {
            return workshop::manage(console, pins, lab, admin, proposal);
        }
        Request::CreateChannel(proposal) => {
            return workshop::create(console, pins, lab, admin, proposal);
        }
        Request::SetStatus(change) => {
            use protocol::resolution::Participation;
            ensure!(
                change.subject != pins.ids.id && change.subject != admin.id(),
                "cannot disable a core service"
            );
            let current = dir.subject_status(change.subject)?;
            eprintln!(
                "Network {} ({}), subject {}. Current status {:?} revision {}.",
                pins.alias,
                admin.id(),
                change.subject,
                current
                    .as_ref()
                    .map_or(Participation::Active, |r| r.body.status),
                current.as_ref().map_or(0, |r| r.body.revision)
            );
            if change.status == Participation::Active {
                let grants = super::subject::grants(pins, change.subject)?;
                eprintln!(
                    "Local IDS direct grants still on file: {grants}. Review other providers and group rights separately."
                );
            } else if change.status == Participation::Expelled {
                eprintln!("Expulsion permanently prevents this GUID from acting on this network.");
            }
            eprintln!(
                "Approve {:?} at revision {} or return the existing matching receipt?",
                change.status, change.revision
            );
            approve(console)?;
            return Ok(serde_json::to_value(dir.set_status(admin, change)?)?);
        }
        Request::PeerAuthority(peer) => {
            eprintln!(
                "Disclose the operator's current peer key for {peer} on {} ({})?",
                pins.alias,
                admin.id()
            );
            approve(console)?;
            let (revision, current, _) = dir.peer_selection(admin, peer)?;
            return Ok(serde_json::to_value((revision, current))?);
        }
        Request::ReplacePeer {
            expected,
            next,
            revision,
        } => {
            let (head, current, prior) = dir.peer_selection(admin, next.id)?;
            let current = current.context("unknown peer")?;
            let updated = revision.checked_add(1).context("peer revision overflow")?;
            let previous = if current == next {
                ensure!(head == updated, "stale peer revision");
                prior.context("no prior replacement")?
            } else {
                ensure!(head == revision, "stale peer revision");
                current
            };
            ensure!(
                previous.id == next.id
                    && previous != next
                    && Address::of(&previous.key) == expected,
                "previous peer fingerprint mismatch"
            );
            eprintln!(
                "Network {} ({}), peer {} at revision {head}. Installed key {}. Previous key {}. Proposed key {}.",
                pins.alias,
                admin.id(),
                next.id,
                Address::of(&current.key),
                expected,
                Address::of(&next.key)
            );
            eprintln!(
                "Verify both fingerprints independently. Previous pins remain historical. Selecting a former key can reactivate unexpired evidence and mandates. Approve revision {updated} or confirm its retry?"
            );
            approve(console)?;
            dir.replace_peer(admin, previous, next, revision)?;
            return Ok(serde_json::to_value((updated, next))?);
        }
        Request::OfferFederation(terms) => {
            let record = dir.preview_offer(admin, &terms)?;
            eprintln!(
                "Disclose from {} to {} key {}. First approval pins this peer for federation and sponsorship. Exact terms and evidence {}",
                admin.id(),
                terms.recipient.id,
                Address::of(&terms.recipient.key),
                serde_json::to_string(&(&terms, &record))?
            );
            approve(console)?;
            let expected = record.as_ref().map(|r| r.reference()).transpose()?;
            return Ok(serde_json::to_value(dir.offer(admin, terms, expected)?)?);
        }
        Request::ConsiderFederation {
            peer,
            agreement,
            stop,
        } => {
            client::federation::Agreement::verify(&agreement, peer, admin.credential())?;
            eprintln!(
                "{} private evidence at {} from {} key {}. First approval pins this peer for federation and sponsorship. No local credential or assignment change. Exact terms and evidence {}",
                if stop || agreement.body.withdraw {
                    "End"
                } else {
                    "Accept"
                },
                admin.id(),
                peer.id,
                Address::of(&peer.key),
                serde_json::to_string(&agreement.body)?
            );
            approve(console)?;
            return Ok(serde_json::to_value(
                dir.consider(admin, peer, *agreement, stop)?,
            )?);
        }
        Request::Offer(_) | Request::Redeem(_) | Request::WithdrawOffer(_) => {
            return offers::decide(console, pins, lab, admin, request);
        }
        Request::EnrollService(proof) => {
            if !dir.registered(&proof)? {
                eprintln!(
                    "Enroll service {} key {} on {} with recovery {} key {} and no placement or circuit permissions?",
                    proof.issuer.id,
                    Address::of(&proof.issuer.key),
                    admin.id(),
                    proof.body.recovery.id,
                    Address::of(&proof.body.recovery.key)
                );
                approve(console)?;
                dir.register(admin, proof, None)?;
            }
        }
        Request::Host {
            registration,
            endpoint,
        } => {
            let provider = registration.issuer;
            registration.verify(provider)?;
            ensure!(
                registration.body.network == admin.id()
                    && registration.body.recovery == admin.credential()
                    && client::ConnectionMethod::from_path(&endpoint)?.local_path()? == endpoint,
                "wrong service registration"
            );
            eprintln!(
                "Enroll storage operator {} key {} at {:?} with network recovery and directory admission",
                provider.id,
                Address::of(&provider.key),
                endpoint
            );
            approve(console)?;
            let participants = if dir.registered(&registration)? {
                let public = dir.placement(provider.id, provider.id)?;
                ensure!(
                    public.locator.ids == provider
                        && client::ConnectionMethod::decode(&public.locator.access_point)?
                            .local_path()?
                            == endpoint,
                    "conflicting provider placement"
                );
                vec![]
            } else {
                vec![registration]
            };
            directory_host::enroll(
                &lab.path,
                Enrollment {
                    participants,
                    identity: Some(client::Authority::local(provider, &endpoint)?),
                    permissions: vec![(provider.id, admin.id())],
                },
            )?;
        }
        Request::Permit {
            operation,
            actor,
            service,
            allowed,
        } => {
            if allowed {
                dir.credential(actor)?;
                dir.credential(service)?;
            }
            eprintln!(
                "Operation {operation}. Set circuit permission for {actor} to {service} on {} to {allowed}?",
                admin.id()
            );
            approve(console)?;
            let decision = circuit::Ncs::at(&lab.providers, admin.credential())
                .permit(admin, operation, actor, service, allowed)?;
            return Ok(serde_json::to_value(decision)?);
        }
        Request::Admit {
            operation,
            actor,
            provider,
        } => {
            dir.credential(actor)?;
            ensure!(dir.credential(provider.id)? == provider, "unknown provider");
            eprintln!(
                "Operation {operation}. Permit {} to open circuits to {} key {}",
                actor,
                provider.id,
                Address::of(&provider.key)
            );
            approve(console)?;
            circuit::Ncs::at(&lab.providers, admin.credential()).permit(
                admin,
                operation,
                actor,
                provider.id,
                true,
            )?;
        }
        Request::Lookup {
            operation,
            collection,
            reader,
            allowed,
        } => {
            dir.credential(reader)?;
            eprintln!(
                "Operation {operation}. Set private lookup for {} on {}/{} to {}",
                reader, collection.subject, collection.collection, allowed
            );
            approve(console)?;
            let decision = dir.permit_lookup(admin, operation, collection, reader, allowed)?;
            return Ok(serde_json::to_value(decision)?);
        }
        Request::Switch(evidence) => {
            let checkpoint = &evidence.checkpoint.body;
            let c = checkpoint.collection;
            let current = dir.placement(c.subject, c.collection)?;
            let next = evidence.destination(admin.credential(), &checkpoint.source)?;
            if current == checkpoint.source {
                eprintln!(
                    "Move {}/{} at cutoff {} from {} to {} at {:?}",
                    c.subject,
                    c.collection,
                    checkpoint.revision,
                    current.locator.ids.id,
                    next.ids.id,
                    next.access_point
                );
                approve(console)?;
            } else {
                // Only a locally committed successor can skip a fresh approval.
                // The directory still has to match both signed statements.
                ensure!(
                    current.locator == *next
                        && checkpoint.source.revision.checked_add(1) == Some(current.revision)
                        && dir
                            .local_record(c.subject, Some(c.collection))?
                            .body
                            .revision()
                            == current.revision,
                    "conflicting provider"
                );
            }
            dir.switch(admin, *evidence)?;
        }
        Request::Enroll(proof) => {
            let actor = proof.issuer;
            proof.verify(actor)?;
            ensure!(
                proof.body.network == admin.id() && proof.body.recovery == admin.credential(),
                "unaccepted registration terms"
            );
            eprintln!(
                "Enroll {} key {} with recovery {} and permit circuits to directory {} and IDS {}",
                actor.id,
                Address::of(&actor.key),
                admin.id(),
                admin.id(),
                pins.ids.id
            );
            if !services.is_empty() {
                eprintln!(
                    "Also allow circuits to local services {}",
                    services
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            approve(console)?;
            let participants = if dir.registered(&proof)? {
                vec![]
            } else {
                vec![proof]
            };
            directory_host::enroll(
                &lab.path,
                Enrollment {
                    participants,
                    identity: Some(pins.provider()?),
                    permissions: [(actor.id, admin.id()), (actor.id, pins.ids.id)]
                        .into_iter()
                        .chain(services.iter().map(|s| (actor.id, *s)))
                        .collect(),
                },
            )?;
        }
        Request::Assign { owner, collection } => {
            ensure!(
                collection.subject == owner.id
                    && collection.collection != owner.id
                    && dir.credential(owner.id)? == owner,
                "unrecognized collection owner"
            );
            let id = collection.collection;
            let locator = pins.locator()?;
            eprintln!(
                "Assign collection {id} for {} to IDS {}",
                owner.id, pins.ids.id
            );
            approve(console)?;
            dir.assign(admin, owner.id, id, 0, locator.clone())?;
            ensure!(
                dir.placement(owner.id, id)?.locator == locator,
                "existing assignment requires handoff"
            );
        }
    }
    Ok(serde_json::Value::Null)
}

/// The only remotely submitted console request is a signed enrollment claim.
pub fn redeem(
    console: &mut File,
    pins: &Pins,
    lab: &Network,
    admin: &Wallet,
    claim: Box<crypto::Signed<client::invitation::Claim>>,
) -> Result<crypto::Signed<client::invitation::Offer>> {
    Ok(serde_json::from_value(offers::decide(
        console,
        pins,
        lab,
        admin,
        Request::Redeem(claim),
    )?)?)
}
