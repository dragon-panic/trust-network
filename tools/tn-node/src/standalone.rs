//! Independent services have their own keys, pinned network and private homes.
use crate::setup;
use anyhow::{Result, ensure};
use client::{
    Authority, ConnectionMethod,
    local_operator::{self, Request},
};
use crypto::Id;
use protocol::{
    profiles::{ARCHIVE, DIRECTORY},
    resolution::Registration,
};
use serde_json::json;
use service_host::{Network, endpoint};
use std::{
    fs,
    io::{self, Write},
    path::Path,
    sync::Arc,
    thread,
};
use tn_node::{Buyer, Distribution, Fill, Lead, Publisher, Session, Source, Trade};
use transport::pipe::Listener;

pub fn directory(home: &Path, attachment: &Path, peers: &[Id]) -> Result<()> {
    run(home, attachment, "directory", DIRECTORY, "records", |lab| {
        let service = records::Provider::new(lab, peers)?;
        Ok(move |lab: &Network, pipe| service.serve(lab, pipe))
    })
}

pub fn archive(
    home: &Path,
    attachment: &Path,
    capacity: u64,
    policy: Option<&Path>,
    trade: Option<&Path>,
) -> Result<()> {
    ensure!(capacity > 0, "archive capacity must be positive");
    run(home, attachment, "archive", ARCHIVE, "blocks", |lab| {
        store::install_or_compare(&home.join("capacity"), &serde_json::to_vec(&capacity)?)?;
        let wallet = lab.wallet("archive")?;
        let trade = trade.map(|p| Trade::load(home, p)).transpose()?;
        let mut distribution = policy
            .map(|p| Distribution::load(home, p, wallet.id()))
            .transpose()?;
        if let Some(d) = &mut distribution {
            d.trade = trade;
        }
        archive::market::Market::at(&lab.providers, &wallet, capacity).reclaim(types::now()?)?;
        let distribution = distribution.map(Arc::new);
        if let Some(d) = distribution.clone() {
            let network = lab.authority()?.clone();
            let providers = lab.providers.clone();
            let home = home.to_owned();
            thread::spawn(move || {
                let publisher = Publisher {
                    home: &home,
                    network: &network,
                    owner: &wallet,
                    market: archive::Market::at(&providers, &wallet, capacity),
                };
                loop {
                    if let Err(e) = publisher
                        .sweep(&d.publish, d.group_width)
                        .and_then(|_| publisher.tracked(&d))
                    {
                        eprintln!("Archive publication: {e:#}");
                    }
                    thread::sleep(std::time::Duration::from_secs(if d.trackers.is_empty() {
                        2
                    } else {
                        1
                    }));
                }
            });
        }
        Ok(move |lab: &Network, stream: transport::endpoint::Stream| {
            let (input, output) = stream.split();
            let read = archive::market::ActiveRead::default();
            let session = Session::default();
            endpoint::serve(
                lab,
                cost::Traffic("archive", input),
                cost::Traffic("archive", output),
                &[("archive", ARCHIVE)],
                |_, host, caller, request| {
                    let mut market =
                        archive::Market::at(&lab.providers, host, capacity).with_read(&read);
                    let source;
                    if let Some(distribution) = &distribution {
                        source = Source {
                            session: &session,
                            distribution,
                            buyer: Buyer {
                                network: lab.authority()?,
                                owner: host,
                            },
                        };
                        market = market
                            .with_cache_limit(distribution.quota(capacity))
                            .with_sourcing(&source);
                    }
                    let file;
                    let graph_file;
                    if let Some(t) = trade {
                        file = move |claim: &market::paid::Claim| {
                            lab.authority()?
                                .channel(host, t.pins.clearer, "clearing/1")?
                                .call(protocol::Pattern::Command, claim)
                        };
                        graph_file = move |claim: &market::graph::Claim| {
                            lab.authority()?
                                .channel(host, t.pins.clearer, "clearing/1")?
                                .call(protocol::Pattern::Command, claim)
                        };
                        market = market.with_sale(archive::market::Sale {
                            price: t.sale_price,
                            seed_price: t.seed_price,
                            max_term: t.max_term,
                            graph_file: &graph_file,
                            pins: t.pins,
                            file: &file,
                        });
                    }
                    if cost::clock().is_some()
                        && matches!(
                            &request,
                            market::Request::Describe(_) | market::Request::DescribeResourceV1(_)
                        )
                    {
                        cost::count(
                            "archive",
                            "description",
                            serde_json::to_vec(&request)?.len() as u64,
                        );
                    }
                    let result = market.handle(caller, request, types::now()?);
                    match &result {
                        Ok(market::Reply::Part { bytes, .. }) => {
                            cost::count("archive", "payload", bytes.len() as u64)
                        }
                        Err(_) => cost::count("archive", "refusal", 1),
                        _ => {}
                    }
                    result
                },
            )
        })
    })
}

pub(crate) fn run<F>(
    home: &Path,
    attachment: &Path,
    role: &str,
    profile: &str,
    socket: &str,
    prepare: impl FnOnce(&Network) -> Result<F>,
) -> Result<()>
where
    F: Fn(&Network, transport::endpoint::Stream) -> Result<()> + Send + Sync + 'static,
{
    setup::create(home)?;
    let _guard = setup::lock(&home.join("service"))?;
    let network: Authority = store::load(attachment)?;
    let wallet = setup::key(home, role)?;
    let path = home.join(role);
    let pins = json!({
        "profile":client::PROFILE,"collection":network.issuer.id,
        "roles":{"network":network.issuer,(role):wallet.credential()},
        "networks":{"home":network}
    });
    store::install_or_compare(&path.join("attachment.json"), &serde_json::to_vec(&pins)?)?;
    let lab = Arc::new(Network::open(&path)?);
    let service = Arc::new(prepare(&lab)?);
    let endpoint = home.join(socket);
    let method = ConnectionMethod::from_path(&endpoint)?;
    let mut listener = Listener::bind(&endpoint)?;
    setup::private(&endpoint, true)?;
    let proof = wallet.sign(Registration {
        network: network.issuer.id,
        recovery: network.issuer,
    })?;
    let resolution = match network.resolve(wallet.id()) {
        Ok(current) => current,
        Err(_) => {
            local_operator::apply(&network, Request::EnrollService(proof))?;
            network.resolve(wallet.id())?
        }
    };
    ensure!(
        resolution.credential == wallet.credential(),
        "service key mismatch"
    );
    if let Some(old) = resolution
        .services
        .iter()
        .find(|s| s.body.profile == profile)
    {
        ensure!(
            old.body.methods.len() == 1
                && old.body.methods[0].method == method.method
                && old.body.methods[0].endpoint == method.endpoint,
            "conflicting service endpoint"
        );
    } else {
        let registration = network.service_change(&wallet, profile, vec![method.clone()])?;
        network.register_service(&registration)?;
    }
    ensure!(
        network.locate(wallet.id(), profile)?.endpoint == method,
        "service registration unconfirmed"
    );
    println!(
        "{}",
        json!({"status":"ready","service":wallet.credential(),"guid":wallet.id().to_string(),"profile":profile})
    );
    io::stdout().flush()?;
    let bounded = matches!(
        profile,
        ARCHIVE | protocol::profiles::TRACKER | protocol::profiles::COMMUNITY
    );
    thread::spawn(move || {
        loop {
            if let Ok(pipe) = listener.accept() {
                // Each circuit contributes at most one in-flight request.
                if bounded && Arc::strong_count(&service) > 128 {
                    continue;
                }
                let (lab, service) = (lab.clone(), service.clone());
                thread::spawn(move || {
                    let _ = service(&lab, pipe);
                });
            }
        }
    });
    io::copy(&mut io::stdin().lock(), &mut io::sink())?;
    fs::File::open(home)?.sync_all()?;
    Ok(())
}

pub fn advertise(
    home: &Path,
    directories: &[Id],
    hash: crypto::Address,
    ttl: u64,
    withdraw: bool,
) -> Result<()> {
    setup::private(home, true)?;
    let lab = Network::open(&home.join("archive"))?;
    let owner = lab.wallet("archive")?;
    let network = lab.authority()?;
    let capacity = store::load(&home.join("capacity"))?;
    let market = archive::Market::at(&lab.providers, &owner, capacity);
    let _gate = Fill::lock(home, hash)?;
    Publisher {
        home,
        network,
        owner: &owner,
        market,
    }
    .manual(hash, directories, ttl, withdraw)
}

/// The operator chooses one hash and exactly one source. An advisory lock
/// coalesces concurrent acquisitions even across separate CLI processes.
pub fn cache(
    home: &Path,
    hash: crypto::Address,
    source: Option<Id>,
    host_cache: Option<&Path>,
    ttl: u64,
    max_bytes: u32,
    evict: bool,
) -> Result<()> {
    use anyhow::Context;
    use market::Cache;
    setup::private(home, true)?;
    let lab = Network::open(&home.join("archive"))?;
    let owner = lab.wallet("archive")?;
    let network = lab.authority()?;
    let capacity = store::load(&home.join("capacity"))?;
    let market = archive::Market::at(&lab.providers, &owner, capacity);
    let fill = Fill::lock(home, hash)?;
    let now = types::now()?;
    if evict {
        market.evict(hash, now)?;
        let available = market.available_until(hash)? > now;
        Publisher {
            home,
            network,
            owner: &owner,
            market,
        }
        .withdraw_all(hash)?;
        println!("{}", json!({"released":hash,"still_available":available}));
        return Ok(());
    }
    ensure!(
        ttl > 0 && ttl <= 31536000 && max_bytes > 0,
        "invalid cache terms"
    );
    let through = now + ttl;
    let (bytes, upstream) = if let Ok(bytes) = market.local_block(hash, now) {
        (bytes, 0)
    } else if let Some(path) = host_cache {
        ensure!(
            path.join(".tn-private").is_file(),
            "select a host installation"
        );
        let host = local_storage::Installation::open(path)?;
        let bytes = host
            .cache(0)?
            .get(hash)?
            .context("verified block not present")?;
        (bytes, 0)
    } else {
        let provider = source.context("choose --source or --host-cache")?;
        let data = fill.buy(
            &Buyer {
                network,
                owner: &owner,
            },
            &[Lead::known(provider)],
            None,
            max_bytes,
            through,
            None,
        )?;
        let size = data.len();
        (data, size)
    };
    ensure!(
        bytes.len() <= max_bytes as usize,
        "block exceeds operator limit"
    );
    market.cache(hash, &bytes, through, types::now()?)?;
    fill.finish()?;
    println!(
        "{}",
        json!({"hash":hash,"through":through,"bytes":bytes.len(),"upstream_bytes":upstream,"cost":0})
    );
    Ok(())
}

pub fn community(home: &Path, attachment: &Path, authority: Id) -> Result<()> {
    use protocol::{
        community::{Club, SCHEMA},
        profiles::COMMUNITY,
    };
    run(home, attachment, "community", COMMUNITY, "access", |lab| {
        let network = lab.authority()?;
        let desk = keydesk::community::Desk::at(
            &lab.providers,
            Club {
                network: network.issuer,
                desk: lab.attachment.role("community")?,
                authority: network.resolve(authority)?.credential,
            },
        )?;
        Ok(move |lab: &Network, stream: transport::endpoint::Stream| {
            let network = lab.authority()?;
            let (input, output) = stream.split();
            endpoint::serve(
                lab,
                input,
                output,
                &[("community", COMMUNITY)],
                |_, host, caller, request| {
                    desk.handle(
                        caller,
                        request,
                        |id| Ok(network.resolve(id)?.credential),
                        |issue| {
                            let item = issue.pin.item;
                            let mut route = network.open_collection_at(
                                host,
                                item.collection,
                                Some(issue.policy.provider),
                            )?;
                            ensure!(
                                route.revision() == issue.policy.assignment,
                                "assignment changed"
                            );
                            route.client().read(item, SCHEMA)
                        },
                        types::now,
                    )
                },
            )
        })
    })
}
