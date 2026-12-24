mod channel;
use super::*;
pub(crate) use channel::channel;
use circuit::Connect;
use crypto::Signed;
use std::io::{Read, Write};
pub use transport::endpoint::Stream;
pub use transport::*;
/// Serve one connection to an explicitly exposed service. The selected wallet
/// stays with the provider. The peer supplies a signed request and an ephemeral
/// encryption key; it never supplies an actor identity on application messages.
pub fn serve<I: DeserializeOwned, O: Serialize>(
    lab: &Network,
    mut input: impl Read,
    mut output: impl Write,
    exposed: &[(&str, &str)],
    mut handle: impl FnMut(&str, &Wallet, &Caller, I) -> Result<O>,
) -> Result<()> {
    serve_endpoint(
        lab,
        &mut input,
        &mut output,
        |target, profile| {
            let (name, _) = lab
                .attachment
                .roles
                .iter()
                .find(|(name, key)| **key == target && exposed.contains(&(name.as_str(), profile)))
                .context("service unavailable on this access point")?;
            Ok((name.clone(), lab.wallet(name)?))
        },
        |role, service, caller, request| handle(role, service, caller, request),
    )
}

/// A participant may supply its own wallet and keep its journal outside the network installation.
pub fn serve_endpoint<I: DeserializeOwned, O: Serialize>(
    lab: &Network,
    mut input: impl Read,
    output: impl Write,
    select: impl FnOnce(Credential, &str) -> Result<(String, Wallet)>,
    mut handle: impl FnMut(&str, &Wallet, &Caller, I) -> Result<O>,
) -> Result<()> {
    let bytes = packet(&mut input)?.context("no introduction")?;
    let request: Signed<Connect> = serde_json::from_slice(&bytes)?;
    let open = (|| -> Result<_> {
        let (name, service) = select(request.body.service, &request.body.service_profile)?;
        let (circuit, welcome) = if let Some(access) = &lab.access {
            let authority = access.authority(request.body.network)?;
            Circuit::accept_remote(authority, &service, &request)?
        } else {
            lab.ncs()?.accept(&lab.directory()?, &service, &request)?
        };
        Ok(((name, service), circuit, welcome))
    })();
    serve_session(input, output, open, |(role, service), caller, request| {
        handle(role, service, caller, request)
    })
}

pub(super) fn serve_session<S, I: DeserializeOwned, O: Serialize>(
    mut input: impl Read,
    mut output: impl Write,
    session: Result<(S, Circuit, Signed<circuit::Welcome>)>,
    mut handle: impl FnMut(&S, &Caller, I) -> Result<O>,
) -> Result<()> {
    let hello = session.as_ref().map(|(_, _, w)| w).map_err(|e| {
        if e.is::<std::io::Error>() {
            "service unavailable".to_owned()
        } else {
            e.to_string()
        }
    });
    send(&mut output, &serde_json::to_vec(&hello)?)?;
    let (service, mut circuit, _) = session?;
    if circuit.awaiting_limit() {
        let frame = packet_bounded(&mut input, protocol::authorization::LimitRequest::MAX_FRAME)?
            .context("missing circuit limit")?;
        let reply = circuit.bind_limit(&frame)?;
        send(&mut output, &reply)?;
        if circuit.awaiting_limit() {
            return Ok(());
        }
    }
    while let Some(frame) = packet(&mut input)? {
        let reply = circuit.dispatch(&frame, |caller, request| {
            Ok(handle(&service, caller, request).map_err(|e| format!("{e:#}")))
        })?;
        send(&mut output, &reply)?;
    }
    circuit.close();
    Ok(())
}

/// Resolve the requested collection again on every call, including on an open circuit.
pub fn resources(
    lab: &Network,
    provider: &Wallet,
    caller: &Caller,
    request: protocol::resources::Request,
) -> Result<protocol::resources::Reply> {
    limited_resources(
        lab,
        provider,
        caller,
        request,
        protocol::resources::transfer::MAX_REVISIONS,
        None,
    )
}

pub(super) fn limited_resources(
    lab: &Network,
    provider: &Wallet,
    caller: &Caller,
    request: protocol::resources::Request,
    limit: usize,
    placement: Option<&identity::collections::Placement<'_>>,
) -> Result<protocol::resources::Reply> {
    let (actor, ceiling) = caller.for_ids(provider.credential(), request.pattern())?;
    let network = lab.attachment.role("network")?;
    ensure!(caller.network() == network, "wrong IDS network");
    let mut ids = identity::collections::Collections::new(&lab.providers, provider, network)
        .with_revision_limit(limit);
    if let Some(limit) = ceiling {
        ids = ids.with_limit(limit);
    }
    if let Some(retain) = placement {
        ids = ids.with_placement(retain);
    }
    let _permit = if matches!(request, protocol::resources::Request::Public(_)) {
        if let Some(limit) = ceiling {
            // Refuse even a public request before allocating a public slot or
            // returning a signed busy response.
            identity::collections::Collections::check_limit(limit, &request)?;
        }
        cost::count("ids_calls", "observation", 1);
        let Some(permit) = public::Permit::acquire(&public::IDS) else {
            return Ok(protocol::resources::Reply::PublicBusy(public::busy(
                provider, network.id,
            )?));
        };
        Some(permit)
    } else {
        None
    };
    let mut reply = ids.handle(actor, request, |lookup| {
        if lab.access.is_some() {
            lab.authority()?.private_lookup(provider, lookup)
        } else {
            lab.directory()?
                .answer_for(&lab.wallet("network")?, provider.credential(), lookup)
        }
    })?;
    // Only an authorized fresh read gets the local delivery policy. An
    // absent or unreadable hint must leave the item usable on its own.
    if let protocol::resources::Reply::Item {
        data,
        metadata,
        tracker_v1,
    } = &mut reply
        && (matches!(data, protocol::resources::Data::ArchiveLink { .. })
            || metadata.record.body.content.manifest().is_some())
        && let Ok(text) = store::load::<String>(&lab.path.join("tracker.json"))
        && let Ok(primary) = text.parse()
    {
        let busy = store::load(&lab.path.join("tracker-busy.json")).ok();
        *tracker_v1 = Some(Box::new(protocol::directory::TrackerHint { primary, busy }));
    }
    Ok(reply)
}

pub fn serve_resources(lab: &Network, input: impl Read, output: impl Write) -> Result<()> {
    serve(
        lab,
        input,
        output,
        &[("ids", protocol::profiles::IDS)],
        |_, provider, caller, request| resources(lab, provider, caller, request),
    )
}

/// Check the entire set before resolving even the first roster.
pub fn group_actor(
    provider: Credential,
    caller: &Caller,
    request: &protocol::group::Request,
) -> Result<Credential> {
    let mut actor = None;
    for (permission, scope) in request.limit()?.capabilities {
        actor = Some(caller.for_capability(
            provider,
            protocol::profiles::GROUP,
            &permission,
            &scope,
        )?);
    }
    actor.context("missing group")
}
