//! Cooperative node in the isolated relay namespace. Receives transport pins
//! and a management key. Only the two endpoint guests have service TLS keys.
use anyhow::{Context, Result, ensure};
use client::direct::{Addresses, Peer, Published};
use crypto::{Address, Id, Signed, Wallet};
use runtime::{
    endpoint::{
        link::{Identity, Neighbor, Port, ServiceBinding},
        with_timeout,
    },
    transit::management::{self, BOOTSTRAP, CONTROL, Contact, READER, Standing},
};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    io::{self, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
    },
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
fn read<T: DeserializeOwned>() -> Result<T> {
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(serde_json::from_str(&line)?)
}
fn write(value: impl Serialize) -> Result<()> {
    println!("{}", serde_json::to_string(&value)?);
    io::stdout().flush()?;
    Ok(())
}

#[derive(Default)]
struct Observations {
    bootstrap: AtomicU64,
    forward: AtomicU64,
    returned: AtomicU64,
    exposed: AtomicBool,
    substitute: AtomicBool,
    rejected: AtomicBool,
}

fn bridge(
    input: Arc<Port>,
    output: Arc<Port>,
    standing: Arc<Standing>,
    seen: Arc<Observations>,
    directory: bool,
) {
    let active = Arc::new(());
    loop {
        let Ok(source) = input.accept() else { continue };
        if Arc::strong_count(&active) > 4 {
            source.close();
            continue;
        }
        let token = active.clone();
        let (output, standing, seen) = (output.clone(), standing.clone(), seen.clone());
        thread::spawn(move || {
            let _guard = token;
            let Ok(target) = output.dial() else {
                source.close();
                return;
            };
            let peer = source.hop().peer;
            let mut workers = Vec::new();
            while let Ok(pending) = source.accept() {
                workers.retain(|w: &thread::JoinHandle<()>| !w.is_finished());
                if workers.len() >= 8 {
                    drop(pending);
                    continue;
                }
                let (target, standing, seen) = (target.clone(), standing.clone(), seen.clone());
                workers.push(thread::spawn(move || {
                    // On the first bootstrap the authenticated relay presents
                    // its own substitute endpoint. The laptop must stop before
                    // a signed introduction or any enrollment material.
                    if directory && !seen.substitute.swap(true, SeqCst) {
                        let substitute = Identity::generate().expect("test service");
                        if pending.serve(&[(BOOTSTRAP.ingress, &substitute)]).is_err() {
                            seen.rejected.store(true, SeqCst);
                        } else {
                            seen.exposed.store(true, SeqCst);
                        }
                        return;
                    }
                    let rules = [READER, BOOTSTRAP];
                    let paths = if directory { &rules[..] } else { &rules[..1] };
                    let initial = AtomicU64::new(0);
                    let result = pending.forward(&target, paths, |frame, payload| {
                        for text in [
                            b"Meet at the orchard".as_slice(),
                            b"service_profile",
                            b"application",
                            b"personal/note/1",
                            b"Resolve",
                        ] {
                            if payload.windows(text.len()).any(|v| v == text) {
                                seen.exposed.store(true, SeqCst);
                                anyhow::bail!("cleartext in transit");
                            }
                        }
                        if [BOOTSTRAP.ingress.incoming, BOOTSTRAP.egress.incoming]
                            .contains(&frame.received)
                        {
                            ensure!(
                                initial.fetch_add(frame.size as u64, SeqCst) + frame.size as u64
                                    <= 128 * 1024,
                                "bootstrap exhausted"
                            );
                            seen.bootstrap.fetch_add(frame.size as u64, SeqCst);
                        } else {
                            standing.check(peer, frame.size, now()?)?;
                            let counter = if frame.received == 42 {
                                &seen.forward
                            } else {
                                &seen.returned
                            };
                            counter.fetch_add(frame.size as u64, SeqCst);
                        }
                        Ok(())
                    });
                    if let Err(e) = result
                        && !e.to_string().contains("closed")
                        && !matches!(
                            e.to_string().as_str(),
                            "connection lost" | "sending stopped by peer: error 0"
                        )
                    {
                        eprintln!("relay stream ended. {e}");
                    }
                }));
            }
            for task in workers {
                let _ = task.join();
            }
            target.close();
        });
    }
}

fn main() -> Result<()> {
    let laptop: Peer = read()?;
    let west = Identity::generate()?;
    let east = Identity::generate()?;
    let control = Identity::generate()?;
    let owner = Wallet::new()?;
    let here = owner.credential();
    let from = now()?;
    let until = from + 7200;
    let agreement = Id::new()?;
    let contact = Contact {
        port: 44445,
        agreement,
        binding: owner.sign(ServiceBinding {
            network: here,
            destination: Id::new()?,
            profile: management::PROFILE.into(),
            certificate: control.certificate().to_vec(),
            from,
            until,
        })?,
    };
    let entry = Peer {
        addresses: Addresses {
            directory: "10.77.1.2:44443".parse()?,
            storage: "10.77.1.2:44444".parse()?,
        },
        certificate: west.certificate().to_vec(),
    };
    let exit = Peer {
        addresses: Addresses {
            directory: "10.77.2.1:44443".parse()?,
            storage: "10.77.2.1:44444".parse()?,
        },
        certificate: east.certificate().to_vec(),
    };
    let peer = Address::of(&laptop.certificate);
    write(serde_json::json!({"entry":entry,"exit":exit,"reader":peer,"control":contact}))?;
    let host: Signed<Published> = read()?;
    Published::check(&host, host.issuer, now()?)?;
    let standing = Arc::new(Standing::new(
        host.issuer,
        peer,
        agreement,
        until,
        8 * 1024 * 1024,
    ));
    let seen = Arc::new(Observations::default());
    let management = Port::bind(
        &east,
        Neighbor {
            device: "east0".into(),
            local: "10.77.2.1:44445".parse()?,
            peer: "10.77.2.2:44445".parse()?,
            certificate: host.body.directory.neighbor.clone(),
        },
    )?;
    let mut ports = Vec::new();
    for (directory, local, remote, onward, destination, cert) in [
        (
            true,
            entry.addresses.directory,
            laptop.addresses.directory,
            exit.addresses.directory,
            host.body.addresses.directory,
            &host.body.directory.neighbor,
        ),
        (
            false,
            entry.addresses.storage,
            laptop.addresses.storage,
            exit.addresses.storage,
            host.body.addresses.storage,
            &host.body.storage.neighbor,
        ),
    ] {
        let input = Port::bind(
            &west,
            Neighbor {
                device: "west0".into(),
                local,
                peer: remote,
                certificate: laptop.certificate.clone(),
            },
        )?;
        let output = Port::bind(
            &east,
            Neighbor {
                device: "east0".into(),
                local: onward,
                peer: destination,
                certificate: cert.clone(),
            },
        )?;
        let (standing, seen) = (standing.clone(), seen.clone());
        ports.push(output.clone());
        thread::spawn(move || bridge(input, output, standing, seen, directory));
    }
    let contract = standing.clone();
    thread::spawn(move || {
        loop {
            let Ok(link) = management.accept() else {
                continue;
            };
            let result = with_timeout(Duration::from_secs(10), || -> Result<()> {
                let (_, stream) = link.accept()?.serve(&[(CONTROL.reverse(), &control)])?;
                contract.serve(&owner, stream, now()?, || {
                    let directory = ports[0].dial().context("directory hold")?;
                    let storage = ports[1].dial().context("storage hold")?;
                    directory.close();
                    storage.close();
                    Ok(())
                })
            });
            if let Err(e) = result {
                eprintln!("control failed. {e:#}");
            }
        }
    });
    write("listening")?;
    ensure!(read::<String>()? == "stop", "unexpected relay control");
    let usage = standing.withdraw()?;
    let up = seen.forward.load(SeqCst);
    let down = seen.returned.load(SeqCst);
    let bootstrap = seen.bootstrap.load(SeqCst);
    ensure!(
        seen.rejected.load(SeqCst)
            && !seen.exposed.load(SeqCst)
            && bootstrap > 0
            && up > 0
            && down > 0
            && up + down == usage,
        "inconsistent transit observations"
    );
    write(serde_json::json!({"bootstrap":bootstrap,"outbound":up,"return":down}))
}
