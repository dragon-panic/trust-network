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
use runtime::{Network, endpoint};
use serde_json::json;
use std::{
    fs,
    io::{self, Write},
    path::Path,
    sync::Arc,
    thread,
};
use transport::pipe::Listener;

pub fn directory(home: &Path, attachment: &Path, peers: &[Id]) -> Result<()> {
    run(home, attachment, "directory", DIRECTORY, "records", |lab| {
        let service = records::Provider::new(lab, peers)?;
        Ok(move |lab: &Network, pipe| service.serve(lab, pipe))
    })
}

pub fn archive(home: &Path, attachment: &Path, capacity: u64) -> Result<()> {
    ensure!(capacity > 0, "archive capacity must be positive");
    run(home, attachment, "archive", ARCHIVE, "blocks", |lab| {
        store::install_or_compare(&home.join("capacity"), &serde_json::to_vec(&capacity)?)?;
        let wallet = lab.wallet("archive")?;
        archive::market::Market::at(&lab.providers, &wallet, capacity).reclaim(types::now()?)?;
        Ok(move |lab: &Network, pipe: transport::pipe::Pipe| {
            endpoint::serve(
                lab,
                pipe.try_clone()?,
                pipe,
                &[("archive", ARCHIVE)],
                |_, host, caller, request| {
                    archive::market::Market::at(&lab.providers, host, capacity).handle(
                        caller,
                        request,
                        types::now()?,
                    )
                },
            )
        })
    })
}

fn run<F>(
    home: &Path,
    attachment: &Path,
    role: &str,
    profile: &str,
    socket: &str,
    prepare: impl FnOnce(&Network) -> Result<F>,
) -> Result<()>
where
    F: Fn(&Network, transport::pipe::Pipe) -> Result<()> + Send + Sync + 'static,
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
        let registration = network.service_change(&wallet, profile, vec![method])?;
        network.register_service(&registration)?;
    }
    ensure!(
        network.locate(wallet.id(), profile)?.endpoint == endpoint,
        "service registration unconfirmed"
    );
    println!(
        "{}",
        json!({"status":"ready","service":wallet.credential(),"guid":wallet.id().to_string(),"profile":profile})
    );
    io::stdout().flush()?;
    thread::spawn(move || {
        loop {
            if let Ok(pipe) = listener.accept() {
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

#[derive(Default)]
struct Advertisements(u64);
impl store::Aggregate for Advertisements {
    type Event = crypto::Signed<client::directory::Record>;
    fn apply(&mut self, signed: &Self::Event) {
        self.0 = signed.body.revision
    }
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
    ensure!(
        (1..=client::directory::MAX_TTL).contains(&ttl),
        "invalid advertisement lifetime"
    );
    let issued = types::now()?;
    let key = market::availability_key(hash);
    let value = if withdraw {
        None
    } else {
        ensure!(
            network.locate(owner.id(), ARCHIVE)?.credential == owner.credential(),
            "unregistered supplier"
        );
        Some(serde_json::to_vec(&market.listing(hash, issued)?)?)
    };
    let ttl = if withdraw {
        ttl
    } else {
        ttl.min(market.available_until(hash)?.saturating_sub(issued))
    };
    ensure!(ttl > 0, "expired holding");
    let destinations = home.join("listings").join(hash.to_string());
    if !withdraw {
        fs::create_dir_all(&destinations)?;
        for id in directories {
            store::install_or_compare(&destinations.join(id.to_string()), b"")?;
        }
    }
    let stream =
        store::Stream::<Advertisements>::new(home.join("advertisements").join(key.to_string()));
    let signed = stream.decide(|state, _| {
        let record = owner.sign(client::directory::Record {
            network: network.issuer.id,
            key,
            publisher: owner.id(),
            id: Id::for_obligation(key),
            revision: state
                .0
                .checked_add(1)
                .ok_or_else(|| anyhow::anyhow!("revision exhausted"))?,
            issued,
            expires: issued + ttl,
            value,
        })?;
        Ok((Some(record.clone()), record))
    })?;
    let mut pending = vec![];
    for &id in directories {
        let send = || -> Result<_> {
            let peer = network.locate(id, DIRECTORY)?.credential;
            let mut directory = network.directory(&owner, peer)?;
            if withdraw {
                directory.withdraw(&signed)
            } else {
                directory.publish(&signed)
            }
        };
        if let Err(e) = send() {
            pending.push((id, e.to_string()));
        }
    }
    println!("{}", json!({"record":signed,"pending":pending}));
    ensure!(
        pending.is_empty(),
        "advertisement pending at {} directories",
        pending.len()
    );
    Ok(())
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
    let dir = home.join("upstream").join(hash.to_string());
    fs::create_dir_all(&dir)?;
    let lock = fs::File::open(&dir)?;
    lock.lock()?;
    let now = types::now()?;
    if evict {
        let destinations = home.join("listings").join(hash.to_string());
        if destinations.try_exists()? {
            let mut ids = vec![];
            for entry in fs::read_dir(&destinations)? {
                ids.push(
                    entry?
                        .file_name()
                        .to_str()
                        .context("bad listing")?
                        .parse()?,
                );
            }
            if !ids.is_empty() {
                advertise(home, &ids, hash, client::directory::MAX_TTL, true)?;
            }
        }
        market.evict(hash, now)?;
        println!(
            "{}",
            json!({"released":hash,"still_available":market.available_until(hash)?>now})
        );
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
        ensure!(provider != owner.id(), "cannot buy from self");
        let peer = network.locate(provider, ARCHIVE)?.credential;
        let mut buyer = market::open(network, &owner, peer)?;
        let pending = dir.join("pending");
        let (order, quote): (Id, crypto::Signed<market::DeliveryQuote>) = if pending.try_exists()? {
            store::load(&pending)?
        } else {
            let q = buyer.quote(hash)?;
            ensure!(
                q.body.terms.price == 0 && q.body.block.bytes <= max_bytes,
                "terms outside operator policy"
            );
            let pair = (Id::new()?, q);
            store::save(&pending, &pair)?;
            pair
        };
        ensure!(
            quote.issuer == peer
                && quote.body.block.hash == hash
                && quote.body.block.bytes <= max_bytes,
            "different pending acquisition"
        );
        let (data, dispatch) = buyer.fetch(order, &quote)?;
        store::save(&dir.join(order.to_string()), &(quote, dispatch))?;
        let size = data.len();
        (data, size)
    };
    ensure!(
        bytes.len() <= max_bytes as usize,
        "block exceeds operator limit"
    );
    market.cache(hash, &bytes, through, types::now()?)?;
    if dir.join("pending").try_exists()? {
        fs::remove_file(dir.join("pending"))?;
    }
    println!(
        "{}",
        json!({"hash":hash,"through":through,"bytes":bytes.len(),"upstream_bytes":upstream,"cost":0})
    );
    Ok(())
}
