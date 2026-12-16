//! Execute through the offline launcher. Every reader is a new outside SDK process.
use super::{
    World,
    archive_resources::{Resource, publish},
    archive_trade::start,
    block_market::provision_role,
    record_directory::consumer,
    resource_operators::{FIRST, Operators},
};
use anyhow::{Result, ensure};
use cucumber::then;
use runtime::directory_host::{self, Enrollment};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::Barrier,
    thread,
    time::{Duration, Instant},
};
use trust_network::{
    Address, Id, Wallet, archive,
    authorization::{Grant, Rights},
    profiles,
    resolution::Registration,
    resources::{Collection, Target},
};

#[derive(Clone, Copy)]
struct Route<'a> {
    name: &'a str,
    wallet: &'a Wallet,
}

fn read(
    root: &Path,
    program: &Path,
    resource: &Resource,
    reader: &str,
    supplier: Id,
    width: Option<u8>,
) -> Result<(u64, u64)> {
    let mut command = Command::new(program);
    command
        .current_dir(root)
        .env("KERUX_COUNTERS", root.join("readers.traffic"))
        .args([
            "network/attachment.json",
            if width.is_some() {
                "--grouped-item"
            } else {
                "--item"
            },
            reader,
            &resource.address.to_string(),
        ]);
    if let Some(w) = width {
        command.arg(w.to_string());
    }
    let start = Instant::now();
    let mut process = command
        .arg(supplier.to_string())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut output = process.stdout.take().unwrap();
    let mut data = vec![0; resource.sealed.len()];
    let initial = output.read(&mut data)?;
    let first = start.elapsed();
    if initial > 0 {
        output.read_exact(&mut data[initial..])?;
        ensure!(output.read(&mut [0])? == 0, "trailing data");
    }
    let result = process.wait_with_output()?;
    ensure!(
        result.status.success() && data == resource.sealed && initial > 0,
        "outside reader {reader}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok((first.as_micros() as u64, start.elapsed().as_micros() as u64))
}

#[derive(Default)]
struct Counts {
    signatures: u64,
    advertisements: u64,
    descriptions: u64,
    refusals: u64,
    wire: u64,
    records: u64,
    lookups: u64,
    bytes: BTreeMap<String, u64>,
}
fn counts(root: &Path) -> Result<Counts> {
    let mut c = Counts::default();
    for file in root.read_dir()? {
        let path = file?.path();
        if path.extension().is_none_or(|e| e != "traffic") && !path.ends_with("traffic") {
            continue;
        }
        for row in fs::read_to_string(&path)?.lines() {
            let Some((key, n)) = row.rsplit_once(' ') else {
                continue;
            };
            let Ok(n) = n.parse::<u64>() else { continue };
            if key.starts_with("sign ") {
                c.signatures += n;
                if key.contains("directory/record") {
                    c.advertisements += n;
                }
            }
            if key.starts_with("operator_bytes ") {
                c.wire += n;
            }
            match key {
                "archive payload" => {
                    *c.bytes
                        .entry(path.file_stem().unwrap().to_str().unwrap().into())
                        .or_default() += n
                }
                "archive description" => c.descriptions += n,
                "archive refusal" => c.refusals += n,
                "operator_bytes records" => c.records += n,
                "directory_calls lookup" => c.lookups += n,
                _ => {}
            }
        }
    }
    Ok(c)
}

struct Trial<'a> {
    ops: &'a Operators,
    program: &'a Path,
    resource: &'a Resource,
    width: Option<u8>,
    inventory: &'a BTreeMap<Address, Vec<u8>>,
    origin: Route<'a>,
    report: Option<&'a Path>,
}
impl Trial<'_> {
    fn emit(&self, row: Value) -> Result<()> {
        if let Some(path) = self.report {
            let mut out = fs::OpenOptions::new()
                .append(true)
                .create(true)
                .open(path)?;
            writeln!(out, "{row}")?;
            println!("sample {row}");
        }
        Ok(())
    }
    fn dispatches(
        &self,
        routes: &[Route<'_>],
        direct: bool,
    ) -> Result<BTreeMap<(Id, Id, Id), Address>> {
        let mut orders = BTreeMap::new();
        for r in routes.iter().chain((!direct).then_some(&self.origin)) {
            let path = self
                .ops
                .root
                .join(r.name)
                .join("archive/providers")
                .join(r.wallet.id().to_string())
                .join("market/orders");
            if !path.is_dir() {
                continue;
            }
            for order in path.read_dir()? {
                for row in order?.path().read_dir()? {
                    let path = row?.path();
                    if path.extension().is_none_or(|e| e != "json") {
                        continue;
                    }
                    let mut event: Value = store::load(&path)?;
                    if let Some(value) = event.get_mut("Dispatched") {
                        let receipt: trust_network::Signed<archive::Dispatch> =
                            serde_json::from_value(value.take())?;
                        receipt.verify(r.wallet.credential())?;
                        let d = receipt.body;
                        ensure!(
                            orders
                                .insert((r.wallet.id(), d.buyer, d.order), d.block.hash)
                                .is_none(),
                            "duplicate dispatch"
                        );
                    }
                }
            }
        }
        Ok(orders)
    }
    fn wave(&self, mode: &str, readers: usize, routes: &[Route<'_>], warm: bool) -> Result<()> {
        let root = &self.ops.root;
        let direct = mode == "direct";
        let previous = self.dispatches(routes, direct)?;
        let before = counts(root)?;
        let gate = Barrier::new(readers + 1);
        let width = self.width.filter(|_| !direct);
        let (mut results, elapsed) = thread::scope(|s| -> Result<_> {
            let tasks = (0..readers)
                .map(|i| {
                    let id = routes[i % routes.len()].wallet.id();
                    let gate = &gate;
                    s.spawn(move || {
                        gate.wait();
                        read(
                            root,
                            self.program,
                            self.resource,
                            &format!("r{i}/wallet"),
                            id,
                            width,
                        )
                    })
                })
                .collect::<Vec<_>>();
            let clock = Instant::now();
            gate.wait();
            let results = tasks
                .into_iter()
                .map(|t| t.join().unwrap())
                .collect::<Vec<_>>();
            Ok((results, clock.elapsed()))
        })?;
        let failures = results.iter().filter(|r| r.is_err()).count();
        for (i, r) in results.iter_mut().enumerate() {
            if let Err(e) = r {
                eprintln!("retry {mode} {i}: {e:#}");
                *r = read(
                    root,
                    self.program,
                    self.resource,
                    &format!("r{i}/wallet"),
                    routes[i % routes.len()].wallet.id(),
                    width,
                );
            }
        }
        let results = results.into_iter().collect::<Result<Vec<_>>>()?;
        let after = counts(root)?;
        let mut current = self.dispatches(routes, direct)?;
        current.retain(|k, _| !previous.contains_key(k));
        let mut pairs = std::collections::BTreeSet::new();
        let mut duplicates = 0;
        let mut indices = 0;
        let mut fills = BTreeMap::<Address, usize>::new();
        for ((seller, buyer, _), hash) in &current {
            ensure!(self.inventory.contains_key(hash));
            indices += usize::from(*hash == self.resource.index);
            if !direct && *seller == self.origin.wallet.id() {
                ensure!(
                    routes.iter().any(|r| r.wallet.id() == *buyer),
                    "downstream buyer exposed"
                );
                *fills.entry(*hash).or_default() += 1;
                if !pairs.insert((buyer, hash)) {
                    duplicates += 1;
                }
            }
        }
        let fill_count = if warm || direct { 0 } else { routes.len() };
        ensure!(
            duplicates == 0
                && self
                    .inventory
                    .keys()
                    .all(|h| fills.get(h).copied().unwrap_or_default() == fill_count),
            "unexpected per-hash acquisition"
        );
        ensure!(
            current.len() == (readers + fill_count) * self.inventory.len(),
            "missing delivery evidence"
        );
        let sent = |name: &str| {
            after.bytes.get(name).copied().unwrap_or(0)
                - before.bytes.get(name).copied().unwrap_or(0)
        };
        let origin = sent(self.origin.name);
        let blocks = self.inventory.len();
        let payload = (blocks * 4096) as u64;
        let deliveries = routes.iter().map(|r| sent(r.name)).sum::<u64>();
        ensure!(
            deliveries == payload * readers as u64,
            "unexpected delivery payload"
        );
        let upstream = if direct { 0 } else { origin };
        let expected = if warm || direct {
            0
        } else {
            routes.len() as u64 * payload
        };
        ensure!(
            upstream == expected,
            "expected {expected} upstream bytes, received {upstream}"
        );
        let mut first = results.iter().map(|t| t.0).collect::<Vec<_>>();
        first.sort();
        let mut done = results.iter().map(|t| t.1).collect::<Vec<_>>();
        done.sort();
        let mut stored = 0;
        if !direct {
            for route in routes {
                let wallet = route.wallet;
                let market = ::archive::Market::at(
                    &root.join(route.name).join("archive/providers"),
                    wallet,
                    1 << 30,
                );
                for (&hash, data) in self.inventory {
                    ensure!(
                        market.local_block(hash, std::time::UNIX_EPOCH.elapsed()?.as_secs())?
                            == *data
                    );
                    stored += data.len();
                }
            }
        }
        let agents = if direct { 0 } else { routes.len() };
        self.emit(json!({"route":mode,"width":width,"warm":warm,"readers":readers,"archives":agents,
            "resource_bytes":self.resource.sealed.len(),"blocks":blocks,
            "origin_bytes":origin,"all_payload_bytes":upstream+deliveries,"wire_bytes":after.wire-before.wire,
            "fills_per_hash":fill_count,"duplicate_purchases":duplicates,
            "cache_hits":if direct{0}else{(deliveries-upstream)/4096},
            "first_us":first[0],"median_first_us":first[readers/2],"median_done_us":done[readers/2],
            "last_us":done[readers-1],"batch_us":elapsed.as_micros(),
            "peak_cache_bytes":stored,"directory_bytes":after.records-before.records,
            "lookups":after.lookups-before.lookups,"signatures":after.signatures-before.signatures,
            "description_bytes":after.descriptions-before.descriptions,"index_reads":indices,
            "extra_index_reads":indices-(readers+fill_count),"failed_readers":failures,"refusals":after.refusals-before.refusals,
            "credits_per_operator":0}))?;
        Ok(())
    }
    fn cold(&self, routes: &[Route<'_>]) -> Result<()> {
        for r in routes {
            let market = ::archive::Market::at(
                &self.ops.root.join(r.name).join("archive/providers"),
                r.wallet,
                1 << 30,
            );
            for &hash in self.inventory.keys() {
                market.evict(hash, std::time::UNIX_EPOCH.elapsed()?.as_secs())?;
            }
        }
        Ok(())
    }
}

#[then("simultaneous cold readers share one discovered fill per recording block")]
fn demand(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let report = std::env::var_os("TN_DISTRIBUTION").map(std::path::PathBuf::from);
    let width = std::env::var("TN_WIDTH")
        .ok()
        .map(|s| s.parse::<u8>())
        .transpose()?
        .filter(|&n| n > 0);
    let long = std::env::var_os("TN_LONG").is_some();
    let sizes = if report.is_none() {
        vec![2]
    } else if long {
        vec![1]
    } else {
        vec![1, 10, 100]
    };
    let n = *sizes.last().unwrap();
    let root = &ops.root;
    let program = consumer()?;
    let create = |_| Wallet::new();
    let readers = (0..n).map(create).collect::<Result<Vec<_>>>()?;
    let caches = (0..n).map(create).collect::<Result<Vec<_>>>()?;
    let origin = Wallet::new()?;
    let supplier = Wallet::new()?;
    let ads = Wallet::new()?;
    let collection = Collection::named(ops.mira.id(), "trial");
    ops.define(
        &ops.mira,
        collection,
        vec!["artifact/encrypted/1".into()],
        FIRST,
    )?;
    let mut inventory = BTreeMap::new();
    let data = (0..if long { 260000 } else { 9000 })
        .map(|n| (n % 251) as u8)
        .collect();
    let resource = publish(
        ops,
        &origin,
        collection,
        "track",
        data,
        [31; 32],
        &mut inventory,
    )?;
    let target = Target::Item(resource.address.link.item());
    let host = ops.locator(FIRST).ids.id;
    let mut permits = vec![];
    for (i, reader) in readers.iter().enumerate() {
        let dir = root.join(format!("r{i}"));
        fs::create_dir(&dir)?;
        store::save(&dir.join("wallet"), reader)?;
        permits.extend([(reader.id(), host), (reader.id(), ops.network.id())]);
    }
    directory_host::enroll(
        &root.join("network"),
        Enrollment {
            participants: readers
                .iter()
                .map(|r| {
                    r.sign(Registration {
                        network: ops.network.id(),
                        recovery: ops.network.credential(),
                    })
                })
                .collect::<Result<_>>()?,
            permissions: permits,
            identity: None,
        },
    )?;
    let mut client = ops.authority.open_collection(&ops.mira, collection)?;
    for r in &readers {
        ops.directory
            .permit_lookup(&ops.network, collection, r.id(), true)?;
        client.client().grant(
            target,
            ops.mira.sign(Grant {
                issuance: Id::new()?,
                subject: r.id(),
                service: host,
                profile: profiles::IDS.into(),
                scope: target.scope()?,
                rights: Rights::Direct(vec![target.read()]),
                through: u64::MAX,
            })?,
        )?;
    }
    drop(client);
    let names = (0..n).map(|i| format!("x{i}")).collect::<Vec<_>>();
    let routes = caches
        .iter()
        .zip(&names)
        .map(|(wallet, name)| Route { name, wallet })
        .collect::<Vec<_>>();
    let audience = readers.iter().map(Wallet::id).collect::<Vec<_>>();
    for (i, r) in routes.iter().enumerate() {
        provision_role(
            ops,
            r.name,
            "archive",
            r.wallet,
            if i == 0 { &audience } else { &audience[i..=i] },
        )?;
    }
    let mut buyers = caches.iter().map(Wallet::id).collect::<Vec<_>>();
    buyers.push(supplier.id());
    provision_role(ops, "ads", "directory", &ads, &buyers)?;
    buyers.extend(&audience);
    buyers.push(ops.mira.id());
    provision_role(ops, "source", "archive", &supplier, &buyers)?;
    provision_role(
        ops,
        "seed",
        "archive",
        &origin,
        &[ops.mira.id(), supplier.id()],
    )?;
    let directory = start(ops, "ads", "directory", &[])?;
    let seed = start(ops, "seed", "archive", &[])?;
    store::save(
        &root.join("publish"),
        &json!({"upstreams":[origin.id().to_string()],"publish":[ads.id().to_string()],
        "group_width":width,"ttl":3600,"max_block_bytes":4096,"concurrency":8}),
    )?;
    store::save(
        &root.join("discover"),
        &json!({"upstreams":[],"lookup":[ads.id().to_string()],
        "group_width":width,"ttl":3600,"max_block_bytes":4096,"concurrency":8}),
    )?;
    let source = start(ops, "source", "archive", &["--distribution", "publish"])?;
    archive::open(&ops.authority, &ops.mira, origin.credential())?.deposit(
        Id::new()?,
        &inventory,
        u64::MAX,
    )?;
    store::save(&root.join("publisher"), &ops.mira)?;
    let upstream = Route {
        name: "source",
        wallet: &supplier,
    };
    let trial = Trial {
        ops,
        program: &program,
        resource: &resource,
        width,
        inventory: &inventory,
        origin: upstream,
        report: report.as_deref(),
    };
    let before = counts(root)?;
    read(root, &program, &resource, "publisher", supplier.id(), width)?;
    drop(seed);
    let expected = width.map_or(inventory.len(), |w| {
        1 + (inventory.len() - 1).div_ceil(w as usize)
    });
    let started = Instant::now();
    loop {
        let mut applied = 0;
        for name in ["listings", "group-listings"] {
            let dir = root.join("source").join(name);
            if dir.is_dir() {
                for entry in dir.read_dir()? {
                    if entry?.path().join("00000000000000000002.json").is_file() {
                        applied += 1;
                    }
                }
            }
        }
        if applied >= expected {
            break;
        }
        ensure!(
            started.elapsed() < Duration::from_secs(60),
            "only {applied} of {expected} advertisements"
        );
        thread::sleep(Duration::from_millis(100));
    }
    let after = counts(root)?;
    trial.emit(json!({"route":"seed","width":width,"blocks":inventory.len(),"advertisements":after.advertisements-before.advertisements,
        "advertisement_bytes":after.records-before.records,"signatures":after.signatures-before.signatures,
        "description_bytes":after.descriptions-before.descriptions,"origin_bytes":after.bytes.get("seed"),
        "retained_bytes":inventory.len()*4096,"credits_per_operator":0}))?;
    let mut nodes = vec![];
    for route in &routes {
        nodes.push(start(
            ops,
            route.name,
            "archive",
            &["--distribution", "discover"],
        )?);
    }
    for &size in &sizes {
        if width.is_none() {
            trial.wave("direct", size, &[upstream], false)?;
        }
        trial.wave("shared", size, &routes[..1], false)?;
        trial.wave("shared", 1, &routes[..1], true)?;
        if size > 1 && report.is_some() {
            trial.cold(&routes[..1])?;
            trial.wave("separate", size, &routes[..size], false)?;
            trial.cold(&routes[1..size])?;
        }
        if size != n {
            trial.cold(&routes[..1])?;
        }
    }
    drop(source);
    for &size in &sizes {
        trial.wave("supplier-offline", size, &routes[..1], true)?;
    }
    drop(directory);
    trial.wave("both-offline", 1, &routes[..1], true)?;
    if report.is_some() {
        // The sole advertised seller is back. Restart X with a known fallback
        // and no local bytes to isolate the cost of losing the Directory.
        let _source = start(ops, "source", "archive", &["--distribution", "publish"])?;
        drop(nodes.remove(0));
        store::save(
            &root.join("fallback"),
            &json!({"upstreams":[supplier.id().to_string()],
            "lookup":[ads.id().to_string()],"group_width":width,"ttl":3600,
            "max_block_bytes":4096,"concurrency":8}),
        )?;
        let _known = start(ops, "x0", "archive", &["--distribution", "fallback"])?;
        for &size in &sizes {
            trial.cold(&routes[..1])?;
            trial.wave("directory-offline", size, &routes[..1], false)?;
        }
    }
    Ok(())
}

#[then("65 Archives offer the same block and a bounded lookup survives loss of a partial supplier")]
fn popular(w: &mut World) -> Result<()> {
    use trust_network::directory::Record;
    let ops = w.operators.as_ref().unwrap();
    let archives = (0..65).map(|_| Wallet::new()).collect::<Result<Vec<_>>>()?;
    let directory = Wallet::new()?;
    let mut audience = archives.iter().map(Wallet::id).collect::<Vec<_>>();
    audience.push(ops.mira.id());
    provision_role(ops, "ads", "directory", &directory, &audience)?;
    let _ads = start(ops, "ads", "directory", &[])?;
    let mut children = BTreeMap::new();
    let bytes = vec![63; 4096];
    let hash = Address::of(&bytes);
    let key = archive::availability_key(hash);
    let mut ads = vec![];
    for (i, provider) in archives.iter().enumerate() {
        let name = format!("s{i}");
        provision_role(ops, &name, "archive", provider, &[ops.mira.id()])?;
        let service = start(ops, &name, "archive", &[])?;
        let mut buyer = archive::open(&ops.authority, &ops.mira, provider.credential())?;
        let mut inventory = BTreeMap::from([(hash, bytes.clone())]);
        // Each partial supplier holds the popular block and a different neighbor.
        let neighbor = vec![i as u8 + 100; 4096];
        inventory.insert(Address::of(&neighbor), neighbor);
        buyer.deposit(Id::new()?, &inventory, u64::MAX)?;
        let quote = buyer.stock_quote(hash)?;
        let offer = archive::Availability {
            provider: provider.id(),
            hash,
            offer: quote.body.terms.offer,
        };
        let now = std::time::UNIX_EPOCH.elapsed()?.as_secs();
        ads.push(provider.sign(Record {
            network: ops.network.id(),
            key,
            publisher: provider.id(),
            id: Id::for_obligation(key),
            revision: 1,
            issued: now,
            expires: now + 3600,
            value: Some(serde_json::to_vec(&offer)?),
        })?);
        children.insert(provider.id(), service);
    }
    let prior = counts(&ops.root)?;
    let now = Instant::now();
    for (i, provider) in archives.iter().enumerate() {
        let result = ops
            .authority
            .directory(provider, directory.credential())?
            .publish(&ads[i]);
        if i == 64 {
            ensure!(
                format!("{:#}", result.unwrap_err()).contains("directory key full"),
                "unexpected refusal"
            );
        } else {
            result?;
        }
    }
    let listed = counts(&ops.root)?;
    let publish_ms = now.elapsed().as_millis();
    let mut client = ops.authority.directory(&ops.mira, directory.credential())?;
    let now = Instant::now();
    let subset = archive::discover(&mut client, hash, 2)?;
    ensure!(!subset.complete && subset.offers.len() == 32);
    let partial_ms = now.elapsed().as_millis();
    let partial = counts(&ops.root)?;
    let all = archive::discover(&mut client, hash, 4)?;
    ensure!(all.complete && all.offers.len() == 64);
    let found = counts(&ops.root)?;
    drop(children.remove(&subset.offers[0].provider));
    let now = Instant::now();
    assert!(archive::buy_advertised(&ops.authority, &ops.mira, &subset.offers[0]).is_err());
    assert_eq!(
        archive::buy_advertised(&ops.authority, &ops.mira, &subset.offers[1])?,
        bytes
    );
    let retry_ms = now.elapsed().as_millis();
    assert_eq!(
        archive::open(&ops.authority, &ops.mira, archives[64].credential())?.buy(hash)?,
        bytes
    );
    let row = json!({"suppliers":archives.len(),"accepted":all.offers.len(),"rejected":1,
        "two_page_offers":subset.offers.len(),"publish_ms":publish_ms,
        "advertisement_bytes":listed.records-prior.records,"two_page_ms":partial_ms,
        "two_page_bytes":partial.records-listed.records,"four_page_bytes":found.records-partial.records,
        "failed_suppliers":1,"retry_ms":retry_ms,"verified_bytes":bytes.len()});
    println!("popularity {row}");
    if let Some(path) = std::env::var_os("TN_POPULARITY") {
        store::save(Path::new(&path), &row)?;
    }
    Ok(())
}
