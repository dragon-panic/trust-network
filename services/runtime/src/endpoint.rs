use super::*;
use circuit::Connect;
use crypto::Signed;
use std::io::{Read, Write};
pub use transport::*;
/// Serve one connection to an explicitly exposed service. The selected wallet
/// stays with the provider. The peer supplies a signed request and an ephemeral
/// encryption key; it never supplies an actor identity on application messages.
pub fn serve<I: DeserializeOwned, O: Serialize>(
    lab: &Network,
    mut input: impl Read,
    mut output: impl Write,
    exposed: &[&str],
    mut handle: impl FnMut(&str, &Wallet, &Caller, I) -> Result<O>,
) -> Result<()> {
    serve_endpoint(
        lab,
        &mut input,
        &mut output,
        |target| {
            let (name, _) = lab
                .attachment
                .roles
                .iter()
                .find(|(name, key)| **key == target && exposed.contains(&name.as_str()))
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
    select: impl FnOnce(Credential) -> Result<(String, Wallet)>,
    mut handle: impl FnMut(&str, &Wallet, &Caller, I) -> Result<O>,
) -> Result<()> {
    let bytes = packet(&mut input)?.context("no introduction")?;
    let request: Signed<Connect> = serde_json::from_slice(&bytes)?;
    let open = (|| -> Result<_> {
        let (name, service) = select(request.body.service)?;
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
    )
}

pub(super) fn limited_resources(
    lab: &Network,
    provider: &Wallet,
    caller: &Caller,
    request: protocol::resources::Request,
    limit: usize,
) -> Result<protocol::resources::Reply> {
    let actor = caller.for_service(provider.credential(), request.pattern())?;
    let network = lab.attachment.role("network")?;
    identity::collections::Collections::new(&lab.providers, provider, network)
        .with_revision_limit(limit)
        .handle(actor, request, |lookup| {
            if lab.access.is_some() {
                lab.authority()?.private_lookup(provider, lookup)
            } else {
                lab.directory()?
                    .answer_for(&lab.wallet("network")?, provider.credential(), lookup)
            }
        })
}

pub fn serve_resources(lab: &Network, input: impl Read, output: impl Write) -> Result<()> {
    serve(
        lab,
        input,
        output,
        &["ids"],
        |_, provider, caller, request| resources(lab, provider, caller, request),
    )
}
