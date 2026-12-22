//! Explicit, private per-interface policy. No probe or key generation happens
//! on a default local start. Each service holds its own two transport keys.
use crate::{
    Pins,
    direct_attach::{Application, Attachment},
    setup,
};
use anyhow::{Context, Result, ensure};
use client::direct::{ATTACH, Addresses, PROFILE, Peer, Published, READER, ReaderAccess, Service};
use crypto::{Address, Id, Signed, Wallet};
use protocol::profiles;
use serde::{Deserialize, Serialize};
use service_host::{Network, directory_host};
use std::{path::Path, sync::Arc, thread, time::Duration};
use transit::management;
use transport::link::{Identity, Neighbor, Port, ServiceBinding};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    device: String,
    bind: Addresses,
    peer: Peer,
    relay: Option<Relay>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Relay {
    entry: Peer,
    reader: Address,
    control: management::Contact,
}

impl Policy {
    fn load(path: &Path) -> Result<Self> {
        setup::private(path, false)?;
        let policy: Self = store::load(path)?;
        policy.bind.check()?;
        policy.peer.addresses.check()?;
        ensure!(
            policy.bind.directory.ip() != policy.peer.addresses.directory.ip()
                && !policy.device.is_empty()
                && (1..=4096).contains(&policy.peer.certificate.len()),
            "invalid direct link policy"
        );
        if let Some(relay) = &policy.relay {
            relay.entry.addresses.check()?;
            ensure!(
                relay.control.port > 0 && (1..=4096).contains(&relay.entry.certificate.len()),
                "invalid relay policy"
            );
        }
        Ok(policy)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Keys {
    hop: Identity,
    service: Identity,
}

fn keys(home: &Path) -> Result<Keys> {
    let path = home.join("transport.json");
    if !path.try_exists()? {
        store::save(
            &path,
            &Keys {
                hop: Identity::generate()?,
                service: Identity::generate()?,
            },
        )?;
    }
    setup::private(&path, false)?;
    store::load(&path)
}

/// Issue only socket addresses, neighbor certificates and signed bindings.
/// No private file path or interface name belongs in this publication.
pub fn publish(home: &Path, pins: &Pins, path: &Path, seconds: u64) -> Result<Signed<Published>> {
    let _guard = setup::lock(home)?;
    ensure!(!home.join("retired").try_exists()?, "retired operator");
    let policy = Policy::load(path)?;
    let now = types::now()?;
    let until = now
        .checked_add(seconds)
        .filter(|end| *end > now)
        .ok_or_else(|| anyhow::anyhow!("invalid contact lifetime"))?;
    let ids = pins.provider()?.endpoint.destination()?;
    let (_, admin) = pins.service(home, "network")?;
    let (_, storage) = pins.service(home, "ids")?;
    let offer = |role: &str, owner: &Wallet, destination: Id, profile: &str| -> Result<Service> {
        let keys = keys(&home.join(role))?;
        Ok(Service {
            neighbor: policy.relay.as_ref().map_or_else(
                || keys.hop.certificate().to_vec(),
                |relay| relay.entry.certificate.clone(),
            ),
            binding: owner.sign(ServiceBinding {
                network: admin.credential(),
                destination,
                profile: profile.into(),
                certificate: keys.service.certificate().to_vec(),
                from: now,
                until,
            })?,
        })
    };
    let directory = offer("network", &admin, admin.id(), profiles::IRS)?;
    let publication = admin.sign(Published {
        attachment: admin.sign(ServiceBinding {
            profile: PROFILE.into(),
            ..directory.binding.body.clone()
        })?,
        addresses: policy
            .relay
            .as_ref()
            .map_or(policy.bind, |r| r.entry.addresses),
        directory,
        storage: offer("ids", &storage, ids, profiles::IDS)?,
    })?;
    Published::check(&publication, admin.credential(), now)?;
    Ok(publication)
}

pub fn listen(
    path: &Path,
    lab: Arc<Network>,
    owner: Arc<Wallet>,
    role: &'static str,
    limit: u16,
    submissions: Option<std::sync::mpsc::SyncSender<Application>>,
) -> Result<()> {
    let policy = Policy::load(path)?;
    let (local, peer) = match role {
        "network" => (policy.bind.directory, policy.peer.addresses.directory),
        "ids" => (policy.bind.storage, policy.peer.addresses.storage),
        _ => anyhow::bail!("service unavailable on a reader link"),
    };
    let device = policy
        .relay
        .as_ref()
        .map_or_else(|| Address::of(&policy.peer.certificate), |r| r.reader);
    let keys = keys(&lab.path)?;
    let (reader, bootstrap) = if policy.relay.is_some() {
        (
            management::READER.egress.reverse(),
            management::BOOTSTRAP.egress.reverse(),
        )
    } else {
        (READER.reverse(), ATTACH.reverse())
    };
    let control = match policy.relay.as_ref() {
        Some(relay) if role == "network" => {
            let (mut here, mut there) = (local, peer);
            here.set_port(relay.control.port);
            there.set_port(relay.control.port);
            Some((
                Port::bind(
                    &keys.hop,
                    Neighbor {
                        device: policy.device.clone(),
                        local: here,
                        peer: there,
                        certificate: policy.peer.certificate.clone(),
                    },
                )?,
                relay.control.clone(),
            ))
        }
        _ => None,
    };
    let storage = lab.attachment.role("ids")?;
    let network = lab.attachment.role("network")?;
    let attachment = submissions.map(|submissions| {
        Arc::new(Attachment {
            peer: device,
            control,
            bind: policy
                .relay
                .as_ref()
                .map_or(policy.bind, |r| r.entry.addresses),
            storage,
            submissions,
            starts: Default::default(),
        })
    });
    let port = Port::bind(
        &keys.hop,
        Neighbor {
            device: policy.device,
            local,
            peer,
            certificate: policy.peer.certificate,
        },
    )?;
    let service = Arc::new(keys.service);
    thread::Builder::new()
        .name(format!("{role}-accept"))
        .spawn(move || {
            // One acceptor owns the count. A connection retains its token until
            // all of its bounded stream workers have also exited.
            let active = Arc::new(());
            loop {
                let Ok(link) = port.accept() else { continue };
                if Arc::strong_count(&active) > 4 {
                    link.close();
                    continue;
                }
                let token = active.clone();
                let attachment = attachment.clone();
                let (lab, owner, service) = (lab.clone(), owner.clone(), service.clone());
                thread::spawn(move || {
                    let mut workers = Vec::new();
                    while let Ok(pending) = link.accept() {
                        workers.retain(|worker: &thread::JoinHandle<()>| !worker.is_finished());
                        if workers.len() == 8 {
                            drop(pending);
                            continue;
                        }
                        let (lab, owner, service) = (lab.clone(), owner.clone(), service.clone());
                        let attachment = attachment.clone();
                        workers.push(thread::spawn(move || {
                            let _ = transport::with_timeout(Duration::from_secs(30), || {
                                let profiles = [(reader, &*service), (bootstrap, &*service)];
                                let count = if attachment.is_some() { 2 } else { 1 };
                                let (selected, mut stream) = pending.serve(&profiles[..count])?;
                                if selected == 1 {
                                    return attachment
                                        .context("no attachment service")?
                                        .serve(&owner, stream);
                                }
                                let access: Signed<ReaderAccess> = serde_json::from_slice(
                                    &transport::packet_bounded(&mut stream, 4096)?
                                        .context("missing reader access")?,
                                )?;
                                let now = types::now()?;
                                ReaderAccess::check(&access, network, storage, device, now)?;
                                transport::with_timeout(
                                    Duration::from_secs(access.body.until - now),
                                    || {
                                        directory_host::serve_reader(
                                            &lab,
                                            role,
                                            &owner,
                                            stream,
                                            limit.into(),
                                        )
                                    },
                                )
                            });
                        }));
                    }
                    link.close();
                    for worker in workers {
                        let _ = worker.join();
                    }
                    drop(token);
                });
            }
        })?;
    Ok(())
}
