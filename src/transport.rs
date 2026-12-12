//! A circuit carried over two byte streams, including subprocess pipes or SSH.
//! Outer framing bounds allocations. Business errors travel inside encrypted replies.
use crate::{
    circuit::{Caller, Connect, Opening, Pattern, Session, Welcome},
    crypto::{Credential, Id, Signed, Wallet},
    lab::Lab,
};
use anyhow::{Context, Result, anyhow, ensure};
use serde::{Serialize, de::DeserializeOwned};
use std::io::{ErrorKind, Read, Write};

/// Distinguish an explicit peer refusal from an interrupted transport.
#[derive(Debug)]
pub(crate) struct Refusal(String);
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Refusal {}

const MAX_FRAME: usize = 1024 * 1024;
pub(crate) fn packet(input: &mut impl Read) -> Result<Option<Vec<u8>>> {
    let mut length = [0; 4];
    loop {
        match input.read(&mut length[..1]) {
            Ok(0) => return Ok(None),
            Ok(_) => break,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        }
    }
    input.read_exact(&mut length[1..])?;
    let size = u32::from_be_bytes(length) as usize;
    ensure!(size > 0 && size <= MAX_FRAME, "invalid frame length");
    let mut bytes = vec![0; size];
    input.read_exact(&mut bytes)?;
    Ok(Some(bytes))
}
pub(crate) fn send(output: &mut impl Write, bytes: &[u8]) -> Result<()> {
    ensure!(
        !bytes.is_empty() && bytes.len() <= MAX_FRAME,
        "frame exceeds transport profile"
    );
    output.write_all(&(bytes.len() as u32).to_be_bytes())?;
    output.write_all(bytes)?;
    output.flush()?;
    Ok(())
}

pub struct Channel<R, W> {
    input: R,
    output: W,
    session: Session,
}
impl<R: Read, W: Write> Channel<R, W> {
    pub fn connect(
        mut input: R,
        mut output: W,
        network: Id,
        actor: &Wallet,
        service: Credential,
    ) -> Result<Self> {
        let opening = Opening::begin(network, actor, service)?;
        send(&mut output, &serde_json::to_vec(&opening.request)?)?;
        let reply = packet(&mut input)?.context("peer closed during introduction")?;
        let outcome: std::result::Result<Signed<Welcome>, String> = serde_json::from_slice(&reply)?;
        let session = opening.finish(&outcome.map_err(|e| {
            if e.starts_with("service unavailable") {
                anyhow!(e)
            } else {
                anyhow!(Refusal(e))
            }
        })?)?;
        Ok(Self {
            input,
            output,
            session,
        })
    }
    pub fn call<I: Serialize, O: DeserializeOwned>(
        &mut self,
        pattern: Pattern,
        request: &I,
    ) -> Result<O> {
        send(&mut self.output, &self.session.request(pattern, request)?)?;
        let reply = packet(&mut self.input)?.context("peer closed before reply")?;
        let outcome: std::result::Result<O, String> = self.session.response(pattern, &reply)?;
        outcome.map_err(|e| anyhow!(Refusal(e)))
    }
}

/// Serve one connection to an explicitly exposed service. The selected wallet
/// stays with the provider. The peer supplies a signed request and an ephemeral
/// encryption key; it never supplies an actor identity on application messages.
pub fn serve<I: DeserializeOwned, O: Serialize>(
    lab: &Lab,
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
    lab: &Lab,
    mut input: impl Read,
    mut output: impl Write,
    select: impl FnOnce(Credential) -> Result<(String, Wallet)>,
    mut handle: impl FnMut(&str, &Wallet, &Caller, I) -> Result<O>,
) -> Result<()> {
    let bytes = packet(&mut input)?.context("no introduction")?;
    let request: Signed<Connect> = serde_json::from_slice(&bytes)?;
    let open = (|| -> Result<_> {
        let (name, service) = select(request.body.service)?;
        let (circuit, welcome) = if let Some(access) = &lab.access {
            let authority = access.authority(request.body.network)?;
            authority.admit(&request)?;
            crate::circuit::Circuit::admitted(
                crate::circuit::Gate::Network(Box::new((authority.clone(), request.clone()))),
                &service,
                &request,
            )?
        } else {
            lab.ncs()?
                .accept(&lab.providers, &lab.directory()?, &service, &request)?
        };
        Ok((name, service, circuit, welcome))
    })();
    let hello = open.as_ref().map(|(_, _, _, w)| w).map_err(|e| {
        if e.is::<std::io::Error>() {
            "service unavailable".to_owned()
        } else {
            e.to_string()
        }
    });
    send(&mut output, &serde_json::to_vec(&hello)?)?;
    let (role, service, mut circuit, _) = open?;
    while let Some(frame) = packet(&mut input)? {
        let reply = circuit.dispatch(&frame, |caller, request| {
            Ok(handle(&role, &service, caller, request).map_err(|e| format!("{e:#}")))
        })?;
        send(&mut output, &reply)?;
    }
    circuit.close();
    Ok(())
}
