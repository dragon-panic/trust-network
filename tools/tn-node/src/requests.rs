//! Serialize decisions at the trusted local console. Registration and
//! assignment are independent of the owner's subsequent IDS requests.
use super::Pins;
use anyhow::{Context, Result, ensure};
use client::local_operator::Request;
use crypto::{Address, Wallet};
use runtime::{
    Network,
    directory_host::{self, Enrollment},
};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    fs::File,
    io::Read,
    os::unix::net::UnixStream,
    time::{Duration, Instant},
};

fn approve(console: &mut File) -> Result<()> {
    eprintln!("Type yes to approve >");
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
) -> Result<()> {
    let bytes = transport::packet(stream)?.context("missing application")?;
    let dir = lab.directory()?;
    let request = serde_json::from_slice(&bytes)?;
    match request {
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
                    identity: pins.provider(),
                    permissions: vec![(actor.id, admin.id()), (actor.id, pins.ids.id)],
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
            if let Ok(current) = dir.placement(owner.id, id) {
                ensure!(
                    current.locator == locator,
                    "existing assignment requires handoff"
                );
            } else {
                dir.assign(admin, owner.id, id, 0, locator)?;
            }
        }
    }
    Ok(())
}
