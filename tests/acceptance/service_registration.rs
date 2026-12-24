//! The provider has its own wallet and only a public network attachment.
use super::{
    World,
    resource_operators::{FIRST, Operators, SECOND},
};
use anyhow::{Result, ensure};
use cucumber::{then, when};
use service_host::{
    Network,
    directory_host::{self, Enrollment},
    endpoint::{self, pipe::Listener},
};
use std::{
    fs,
    io::{self, Read, Write},
    sync::mpsc,
    thread,
    time::Duration,
};
use trust_network::{
    ConnectionMethod, Pattern, Wallet,
    resolution::{Lookup, Registration},
};

const ADD: &str = "addition/1";
const SUB: &str = "subtraction/1";

fn provider(ops: &Operators) -> Result<Network> {
    Network::open(&ops.root.join("math"))
}

#[when("both IDS operators stop and a calculator enrolls without placement")]
fn enroll(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    ops.stop(FIRST)?;
    ops.stop(SECOND)?;
    let owner = Wallet::new()?;
    let proof = owner.sign(Registration {
        network: ops.network.id(),
        recovery: ops.jo.credential(),
    })?;
    let records = directory_host::enroll(
        &ops.root.join("network"),
        Enrollment {
            participants: vec![proof],
            identity: None,
            permissions: vec![(ops.mira.id(), owner.id())],
        },
    )?;
    assert_eq!(records.len(), 1);
    assert!(ops.authority.public_provider(owner.id()).is_err());
    let home = ops.root.join("math");
    fs::create_dir(&home)?;
    fs::write(home.join("wallet.json"), serde_json::to_vec(&owner)?)?;
    let pins = serde_json::json!({
        "profile": "tn/operators/1", "collection": owner.id(),
        "roles": {"network":ops.authority.issuer,"add":owner.credential(),"subtract":owner.credential()},
        "networks": {"village":ops.authority},
    });
    fs::write(home.join("attachment.json"), serde_json::to_vec(&pins)?)?;
    for profile in [ADD, SUB] {
        directory_host::advertise(&ops.authority, &owner, profile, &ops.root.join("shared"))?;
    }
    Ok(())
}

/// Deliver one byte per read and write, including the four length bytes.
fn fragmented_pair() -> (endpoint::Stream, endpoint::Stream) {
    struct Reader(mpsc::Receiver<u8>);
    impl Read for Reader {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if buffer.is_empty() {
                return Ok(0);
            }
            match self.0.recv_timeout(Duration::from_secs(5)) {
                Ok(byte) => {
                    buffer[0] = byte;
                    Ok(1)
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => Ok(0),
                Err(mpsc::RecvTimeoutError::Timeout) => Err(io::ErrorKind::TimedOut.into()),
            }
        }
    }
    struct Writer(mpsc::SyncSender<u8>);
    impl Write for Writer {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let Some(&byte) = bytes.first() else {
                return Ok(0);
            };
            self.0.try_send(byte).map_err(|e| match e {
                mpsc::TrySendError::Disconnected(_) => io::ErrorKind::BrokenPipe,
                mpsc::TrySendError::Full(_) => io::ErrorKind::WouldBlock,
            })?;
            Ok(1)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let (a, b) = mpsc::sync_channel(16384);
    let (c, d) = mpsc::sync_channel(16384);
    (
        endpoint::Stream::new(Reader(b), Writer(c)),
        endpoint::Stream::new(Reader(d), Writer(a)),
    )
}

/// Keep the service, signed request and admission check identical across transports.
fn query(ops: &Operators, profile: &str, path: &str, allowed: bool) -> Result<()> {
    let lab = provider(ops)?;

    let actor = if allowed { &ops.mira } else { &ops.jo };
    let target = lab.attachment.role("add")?;
    assert_eq!(
        ops.authority.locate(target.id, profile)?.endpoint,
        ConnectionMethod::from_path(&ops.root.join(path))?
    );
    for pair in [None, Some(fragmented_pair())] {
        let (client, server) = pair.unzip();
        let mut listener = if server.is_none() {
            Some(Listener::bind(&ops.root.join(path))?)
        } else {
            None
        };
        thread::scope(|scope| -> Result<()> {
            let peer = scope.spawn(|| -> Result<()> {
                let stream = match server {
                    Some(stream) => stream,
                    None => listener.as_mut().unwrap().accept()?,
                };
                let (input, output) = stream.split();
                endpoint::serve(
                    &lab,
                    input,
                    output,
                    &[("add", ADD), ("subtract", SUB)],
                    |role, signer, caller, (x, y): (i64, i64)| {
                        assert_eq!(
                            caller.for_service(signer.credential(), Pattern::Query)?,
                            ops.mira.credential()
                        );
                        assert_eq!(caller.profile(), profile);
                        Ok(if role == "add" { x + y } else { x - y })
                    },
                )
            });
            let call = match client {
                Some(stream) => stream.channel(ops.network.credential(), actor, target, profile),
                None => ops.authority.channel(actor, target, profile),
            };
            if allowed {
                let result: i64 = call?.call(Pattern::Query, &(23, 19))?;
                assert_eq!(result, if profile == ADD { 42 } else { 4 });
                peer.join().unwrap()?;
            } else {
                ensure!(
                    call.err()
                        .unwrap()
                        .to_string()
                        .contains("circuit permission denied")
                );
                assert!(peer.join().unwrap().is_err());
            }
            Ok(())
        })?;
    }
    let trace = fs::read_to_string(ops.root.join("traffic"))?;
    assert!(trace.contains("operator_bytes network"));
    assert!(!trace.contains("operator_bytes ids"));
    Ok(())
}

#[then(
    "two profiles under one key answer distinct queries over FIFO and fragmented memory streams"
)]
fn shared(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    query(ops, ADD, "shared", true)?;
    query(ops, SUB, "shared", true)
}

#[then("one moves and withdraws while the other survives an IRS restart")]
fn moved(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let wallet = provider(ops)?.wallet("add")?;
    let method = ConnectionMethod::from_path(&ops.root.join("moved"))?;
    let change = ops.authority.service_change(&wallet, ADD, vec![method])?;
    let conflict = ops.authority.service_change(&wallet, SUB, vec![])?;
    let published = ops.authority.register_service(&change)?;
    assert!(ops.authority.register_service(&conflict).is_err());
    query(ops, ADD, "moved", true)?;
    query(ops, SUB, "shared", true)?;
    let withdraw = ops.authority.service_change(&wallet, ADD, vec![])?;
    let digest = ops.authority.register_service(&withdraw)?;
    directory_host::advertise(&ops.authority, &wallet, SUB, &ops.root.join("shared"))?;
    ops.stop("network")?;
    ops.start("network")?;
    assert_eq!(ops.authority.register_service(&withdraw)?, digest);
    assert_eq!(ops.authority.register_service(&change)?, published);
    assert!(ops.authority.locate(wallet.id(), ADD).is_err());
    query(ops, SUB, "shared", true)
}

#[then("a replacement key must register its own routes")]
fn rotate(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let owner = provider(ops)?.wallet("add")?;
    let old = ops.authority.resolve(owner.id())?;
    let new = Wallet::for_id(owner.id())?;
    ops.authority.rotate(&owner, &new)?;
    let replaced = ops.authority.resolve(owner.id())?;
    assert_eq!(old.service_revision, replaced.service_revision);
    assert!(replaced.services.is_empty());
    assert!(ops.authority.register_service(&old.services[0]).is_err());
    let route = directory_host::advertise(&ops.authority, &new, SUB, &ops.root.join("new"))?;
    assert_eq!(route.credential, new.credential());
    Ok(())
}

#[then("admission, profile, key and replay checks stop mismatched introductions")]
fn denied(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let owner = provider(ops)?.wallet("add")?;
    let other = Wallet::for_id(owner.id())?;
    let old = ops.authority.lookup(&Lookup::new(owner.id(), None)?)?;
    assert!(
        Lookup::new(owner.id(), None)?
            .verify(&old, ops.network.credential())
            .is_err()
    );
    assert!(
        ops.authority
            .channel(&ops.mira, owner.credential(), "addition/2")
            .is_err()
    );
    assert!(
        ops.authority
            .channel(&ops.mira, other.credential(), ADD)
            .is_err()
    );
    let mut forged = old.body;
    forged.services[0].body.methods[0].endpoint = "/other".into();
    let request = Lookup::new(owner.id(), None)?;
    forged.request = request.reference()?;
    assert!(
        request
            .verify(&ops.network.sign(forged)?, ops.network.credential())
            .is_err()
    );
    query(ops, ADD, "shared", false)?;
    query(ops, ADD, "shared", true)
}
