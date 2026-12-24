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
use serde_json::{Value, json};
use service_host::directory_host::{self, Enrollment};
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
) -> Result<(u64, u64, u64)> {
    let mut command = Command::new(program);
    let tracking = std::env::var_os("TN_TRACKING").is_some();
    let double = std::env::var("TN_DOUBLE").ok();
    command
        .current_dir(root)
        .env("TN_COUNTERS", root.join("readers.traffic"))
        .env("TN_MEASURE_OPEN", "1")
        .args([
            "network/attachment.json",
            if double.is_some() {
                "--resource-item"
            } else if tracking {
                "--tracked-item"
            } else if width.is_some() {
                "--grouped-item"
            } else {
                "--item"
            },
            reader,
            &resource.address.to_string(),
        ]);
    if tracking || width.is_some() {
        command.arg(width.unwrap_or(0).to_string());
    }
    if let Some(value) = double {
        command.arg(value);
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
    data.truncate(initial);
    output.read_to_end(&mut data)?;
    let result = process.wait_with_output()?;
    ensure!(
        result.status.success() && data == resource.sealed && initial > 0,
        "outside reader {reader}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let opened = std::str::from_utf8(&result.stderr)?
        .lines()
        .find_map(|line| line.strip_prefix("opened_us "))
        .expect("missing IDS measurement")
        .parse()?;
    Ok((
        first.as_micros() as u64,
        start.elapsed().as_micros() as u64,
        opened,
    ))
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
    by_operator: BTreeMap<String, u64>,
    peaks: BTreeMap<String, Vec<u64>>,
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
            if key.starts_with("peak ") {
                let name = path.file_stem().unwrap().to_string_lossy();
                c.peaks.entry(format!("{name} {key}")).or_default().push(n);
            }
            if key.starts_with("operator_bytes ")
                || key.starts_with("tracker_calls ")
                || key.starts_with("directory_calls ")
                || key.starts_with("tracker ")
                || key.starts_with("discovery ")
                || key.starts_with("stock ")
                || key.starts_with("sign ")
            {
                let name = path.file_stem().unwrap().to_string_lossy();
                let kind = if key.starts_with("sign ") {
                    "signatures"
                } else {
                    key
                };
                *c.by_operator.entry(format!("{name} {kind}")).or_default() += n;
            }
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
                "operator_bytes records" | "operator_bytes tracker" => c.records += n,
                "directory_calls lookup" | "tracker_calls lookup" => c.lookups += n,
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
        let mut opens = results.iter().map(|t| t.2).collect::<Vec<_>>();
        opens.sort();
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
        let mut operators = after.by_operator;
        for (k, v) in after.peaks {
            let start = before.peaks.get(&k).map_or(0, Vec::len);
            if let Some(&peak) = v[start..].iter().max() {
                operators.insert(k, peak);
            }
        }
        for (key, n) in &before.by_operator {
            *operators.entry(key.clone()).or_default() -= n;
        }
        operators.retain(|_, v| *v != 0);
        self.emit(json!({"route":mode,"operators":operators,"p95_open_us":opens[(readers*95).div_ceil(100)-1],"median_open_us":opens[readers/2],"p95_first_us":first[(readers*95).div_ceil(100)-1],"p95_done_us":done[(readers*95).div_ceil(100)-1],"width":width,"warm":warm,"readers":readers,"archives":agents,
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
    let tracking = std::env::var("TN_TRACKING").ok();
    let double = std::env::var("TN_DOUBLE")
        .ok()
        .map(|v| v.parse::<bool>())
        .transpose()?;
    let resource_mode = double.map(|d| (width.expect("linked mask width"), d));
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
        ops.directory.permit_lookup(
            &ops.network,
            trust_network::Id::new()?,
            collection,
            r.id(),
            true,
        )?;
        client.client().grant(
            target,
            ops.mira.sign(Grant {
                issuance: Id::new()?,
                network: ops.network.credential(),
                subject: r.id().into(),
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
    let mirror = Wallet::new()?;
    if tracking.is_some() {
        provision_role(ops, "ads", "tracker", &ads, &buyers)?;
        store::save(
            &root.join(FIRST).join("tracker.json"),
            &ads.id().to_string(),
        )?;
        if tracking.as_deref() == Some("cascade") {
            provision_role(ops, "fallback", "tracker", &mirror, &buyers)?;
        }
    } else {
        provision_role(ops, "ads", "directory", &ads, &buyers)?;
    }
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
    let cascade = tracking.as_deref() == Some("cascade");
    let mut directory = vec![];
    if tracking.is_some() {
        let audience = caches.iter().map(Wallet::id).collect::<Vec<_>>();
        directory.push(super::archive_trackers::tracker(
            ops,
            "ads",
            if cascade { 0 } else { 32 },
            &audience,
            &[supplier.id()],
        )?);
        if cascade {
            directory.push(super::archive_trackers::tracker(
                ops,
                "fallback",
                32,
                &audience,
                &[supplier.id()],
            )?);
        }
    } else {
        directory.push(start(ops, "ads", "directory", &[])?);
    }
    let policy = |publish: bool| {
        let mut p = json!({"upstreams":if publish {vec![origin.id().to_string()]}else{vec![]},
            "resource":resource_mode,"group_width":width,"ttl":3600,"max_block_bytes":4096,"concurrency":8});
        if tracking.is_some() {
            p["trackers"] = json!([{"primary":ads.id().to_string(),"publish":publish,"lookup":!publish,
                "fallbacks":if cascade {vec![mirror.id().to_string()]}else{vec![]}}]);
        } else {
            p[if publish { "publish" } else { "lookup" }] = json!([ads.id().to_string()]);
        }
        p
    };
    let seed = start(ops, "seed", "archive", &[])?;
    store::save(&root.join("publish"), &policy(true))?;
    store::save(&root.join("discover"), &policy(false))?;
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
    let expected = if double.is_some() {
        2
    } else {
        width.map_or(inventory.len(), |w| {
            1 + (inventory.len() - 1).div_ceil(w as usize)
        })
    };
    // Acknowledging a partial mask doesn't mean the final position is
    // discoverable yet. Observe the local provider's live values without
    // adding a test lookup to the workload.
    let dest = if cascade {
        "fallback/tracker"
    } else if tracking.is_some() {
        "ads/tracker"
    } else {
        "ads/directory"
    };
    let records = records::Directory::at(&root.join(dest).join("providers"), ops.network.id());
    let started = Instant::now();
    loop {
        let mut live = 0;
        let mut covered = 0;
        let now = std::time::UNIX_EPOCH.elapsed()?.as_secs();
        for name in [
            "listings",
            "group-listings",
            &format!("tracking/{}", ads.id()),
        ] {
            let dir = root.join("source").join(name);
            if !dir.is_dir() {
                continue;
            }
            for entry in dir.read_dir()? {
                let mut key = entry?.file_name().to_str().unwrap().parse()?;
                if name == "listings" {
                    key = archive::availability_key(key);
                }
                for r in records.lookup(key, None, now)?.records {
                    if r.issuer.id != supplier.id() {
                        continue;
                    }
                    live += 1;
                    let v = r.body.value.unwrap();
                    if let Ok(mask) = serde_json::from_slice::<archive::ResourceMask>(&v) {
                        for i in 0..mask.layout.blocks {
                            let (present, complete) = mask.status(i)?;
                            covered += usize::from(if mask.layout.double {
                                complete
                            } else {
                                present
                            });
                        }
                    } else if let Ok(mask) = serde_json::from_slice::<archive::Coverage>(&v) {
                        covered += mask
                            .mask
                            .iter()
                            .map(|b| b.count_ones() as usize)
                            .sum::<usize>();
                    } else {
                        serde_json::from_slice::<archive::Availability>(&v)?;
                        covered += 1;
                    }
                }
            }
        }
        if live == expected && covered == inventory.len() {
            break;
        }
        ensure!(
            started.elapsed() < Duration::from_secs(60),
            "only {live} of {expected} advertisements for {covered} positions"
        );
        thread::sleep(Duration::from_millis(100));
    }
    let after = counts(root)?;
    trial.emit(json!({"route":"seed","live":expected,"width":width,"blocks":inventory.len(),"advertisements":after.advertisements-before.advertisements,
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
        if width.is_none() && tracking.is_none() {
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
    if report.is_some() && tracking.is_none() {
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
