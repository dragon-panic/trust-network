mod clock;
mod gardens;
mod merkle;
mod releases;
mod renewal;
use super::{
    World,
    archive_resources::publish,
    archive_trade::start,
    block_market::provision_role,
    personal_network::Node,
    record_directory::consumer,
    resource_operators::{FIRST, Operators, SECOND},
};
use anyhow::{Result, ensure};
use cucumber::then;
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs,
    process::Command,
    time::{Duration, Instant},
};
use trust_network::{
    Address, Id, Wallet,
    archive::{self, Group},
    authorization::{Grant, Rights},
    cas,
    directory::tracker_key,
    profiles,
    resources::{Collection, Data, Target},
};

fn wait(mut test: impl FnMut() -> Result<bool>) -> Result<()> {
    let start = Instant::now();
    while !test()? {
        ensure!(
            start.elapsed() < Duration::from_secs(30),
            "tracker coverage did not converge"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn calls(ops: &Operators, name: &str) -> usize {
    fs::read_to_string(ops.root.join(format!("{name}.traffic")))
        .unwrap_or_default()
        .lines()
        .filter(|s| s.starts_with("tracker_calls "))
        .count()
}

pub(super) fn tracker(
    ops: &Operators,
    name: &str,
    capacity: usize,
    readers: &[Id],
    publishers: &[Id],
) -> Result<Node> {
    let file = format!("{name}-{}.json", Id::new()?);
    let list = |ids: &[Id]| ids.iter().map(ToString::to_string).collect::<Vec<_>>();
    store::save(
        &ops.root.join(&file),
        &json!({"readers":list(readers),"publishers":list(publishers),"concurrency":capacity,"retry_seconds":4}),
    )?;
    start(ops, name, "tracker", &["--policy", &file])
}

#[then(
    "the same signed recording opens through two trackers without disclosing the first purchase to the second"
)]
fn moved(w: &mut World) -> Result<()> {
    trial(w, Trial::Move)
}

#[then("after the supplier and Jo leave an empty mirror learns the recording from renewals alone")]
fn renewed(w: &mut World) -> Result<()> {
    trial(w, Trial::Mirror)
}

#[then(
    "two overloaded trackers shed the recording and recovered operators resume without idle mirror traffic"
)]
fn cascade(w: &mut World) -> Result<()> {
    trial(w, Trial::Cascade)
}

#[then(
    "a linked recording crosses two unavailable trackers and returns directly to the recovered host"
)]
fn linked(w: &mut World) -> Result<()> {
    trial(w, Trial::Linked)
}

#[then("a buyer with an extra fallback can find a supplier after a local transport failure")]
fn partition(w: &mut World) -> Result<()> {
    trial(w, Trial::Partition)
}

#[derive(Clone, Copy, PartialEq)]
enum Trial {
    Move,
    Mirror,
    Cascade,
    Linked,
    Partition,
}

fn trial(w: &mut World, trial: Trial) -> Result<()> {
    let partition = trial == Trial::Partition;
    let linked = trial == Trial::Linked;
    let depth = match trial {
        Trial::Move => 0,
        Trial::Mirror => 1,
        _ => 2,
    };
    let ops = w.operators.as_ref().unwrap();
    let home = ops.root.clone();
    let root = &home;
    let (y, x, z) = (Wallet::new()?, Wallet::new()?, Wallet::new()?);
    let a = Wallet::new()?;
    let lee = Wallet::new()?;
    if depth > 0 {
        // Lee has no circuit to the original supplier, X, or any tracker.
        // Z alone arranges the upstream delivery.
        use service_host::directory_host::{Enrollment, enroll};
        use trust_network::resolution::Registration;
        enroll(
            &root.join("network"),
            Enrollment {
                participants: vec![lee.sign(Registration {
                    network: ops.network.id(),
                    recovery: ops.network.credential(),
                })?],
                permissions: vec![
                    (lee.id(), ops.network.id()),
                    (lee.id(), ops.locator(FIRST).ids.id),
                ],
                identity: None,
            },
        )?;
        store::save(&root.join("lee"), &lee)?;
    }
    store::save(&root.join(FIRST).join("tracker.json"), &a.id().to_string())?;
    provision_role(ops, "y", "archive", &y, &[ops.mira.id(), x.id(), z.id()])?;
    provision_role(
        ops,
        "x",
        "archive",
        &x,
        &[ops.jo.id(), ops.mira.id(), z.id()],
    )?;
    let customer = if depth > 0 { lee.id() } else { ops.mira.id() };
    provision_role(ops, "z", "archive", &z, &[customer])?;
    let collection = Collection::named(ops.mira.id(), "recordings");
    ops.define(
        &ops.mira,
        collection,
        vec!["artifact/encrypted/1".into()],
        FIRST,
    )?;
    let mut blocks = BTreeMap::new();
    let item = publish(
        ops,
        &y,
        collection,
        "recording",
        vec![89; 18000],
        [16; 32],
        &mut blocks,
    )?;
    let address = item.address.to_string();
    let key = item.address.link.item();
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    let mut client = route.client();
    let reader = client.open_item(key, item.address.link.schema())?;
    assert_eq!(reader.tracker().unwrap().primary, a.id());
    let Data::ArchiveLink { root: share, .. } = reader.data() else {
        unreachable!()
    };
    let mut groups = vec![];
    let length = item.sealed.len() as u64;
    cas::read_child_grouped(
        &cas::Child {
            share: share.clone(),
            logical_bytes: length,
        },
        0..length,
        32,
        |hash| Ok(blocks[&hash].clone()),
        |hashes| {
            groups.push(Group::new(32, hashes)?);
            Ok(())
        },
        |_| Ok(()),
        std::io::sink(),
    )?;
    assert_eq!(groups.len(), 1);
    let group = if linked {
        archive::resource_key(item.index)
    } else {
        groups[0].id
    };
    let provision = if linked {
        let segment = archive::Segment {
            root: item.index,
            layout: archive::Layout {
                blocks: groups[0].hashes.len() as u64,
                width: 32,
                double: true,
            },
            first: 0,
            hashes: groups[0].hashes.clone(),
        };
        json!({"primary":a.id().to_string(),"publish":true,"hashes":[item.index.to_string()],"segments":[segment]})
    } else {
        json!({"primary":a.id().to_string(),"publish":true,"hashes":[item.index.to_string()],"groups":groups})
    };
    let index = archive::availability_key(item.index);
    // Keep both keys on the same ordered pair to exercise service-wide overload.
    let (b, d) = loop {
        use records::routing::{distance, node};
        let (b, d) = (Wallet::new()?, Wallet::new()?);
        if depth < 2
            || [group, index].iter().all(|key| {
                let key = tracker_key(a.id(), *key);
                distance(node(b.id()), key) < distance(node(d.id()), key)
            })
        {
            break (b, d);
        }
    };
    let clients = [ops.mira.id(), x.id(), y.id(), z.id()];
    for (name, key) in [("a", &a), ("b", &b), ("d", &d)] {
        let mut allowed = clients.to_vec();
        if name == "a" && partition {
            allowed.push(d.id());
        }
        provision_role(ops, name, "tracker", key, &allowed)?;
    }
    let primary = tracker(ops, "a", 4, &clients, &clients)?;
    let other = tracker(
        ops,
        "b",
        if depth == 2 && !partition { 0 } else { 4 },
        &clients,
        &clients,
    )?;
    let mirror = if partition {
        let allowed = clients.iter().map(ToString::to_string).collect::<Vec<_>>();
        store::save(
            &root.join("probe.json"),
            &json!({"readers":allowed,"publishers":allowed,"concurrency":4,"retry_seconds":4,"predecessor":a.id().to_string()}),
        )?;
        start(ops, "d", "tracker", &["--policy", "probe.json"])?
    } else {
        tracker(ops, "d", 4, &clients, &clients)?
    };
    store::save(&root.join(SECOND).join("tracker.json"), &b.id().to_string())?;
    let program = consumer()?;
    store::save(&root.join("jo"), &ops.jo)?;
    store::save(&root.join("owner"), &ops.mira)?;
    let outside = |mode: &str, who: &str, service: Id| -> Result<_> {
        let mut command = Command::new(&program);
        let mode = if linked && mode == "--tracked-item" {
            "--resource-item"
        } else {
            mode
        };
        command
            .current_dir(root)
            .args(["network/attachment.json", mode, who, &address]);
        if mode == "--resource-item" {
            command.args(["32", "true"]);
        }
        if mode == "--tracked-item" {
            command.arg("32");
        }
        Ok(command.arg(service.to_string()).output()?)
    };
    let read = |who: &str, service: Id| -> Result<()> {
        let output = outside("--tracked-item", who, service)?;
        ensure!(
            output.status.success() && output.stdout == item.sealed,
            "outside reader failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(())
    };
    let serve = |name: &str, trackers: serde_json::Value| {
        let file = format!("{name}-{}.json", Id::new()?);
        store::save(
            &root.join(&file),
            &json!({"upstreams":[],"trackers":trackers,"resource":[32,true],"group_width":32,"ttl":3600,"max_block_bytes":4096,"concurrency":4}),
        )?;
        start(ops, name, "archive", &["--distribution", &file])
    };
    let origin = serve("y", json!([provision]))?;
    archive::open(&ops.authority, &ops.mira, y.credential())?.deposit(
        Id::new()?,
        &blocks,
        u64::MAX,
    )?;
    let route = |id: Id, publish: bool| {
        let mut peers = vec![d.id().to_string()];
        if depth == 2 && id == a.id() && (!partition || !publish) {
            peers.push(b.id().to_string());
        }
        // The partition trial stops renewals, restarts two processes and
        // exercises a denied read before using the outstanding mirror lease.
        let lease = if partition { 18 } else { 12 };
        json!({"primary":id.to_string(),"lookup":true,"publish":publish,"lease":lease,"fallbacks":peers})
    };
    let x_node = serve("x", json!([route(a.id(), true), route(b.id(), true)]))?;
    // Observe local journals without adding probes, IRS resolutions or
    // network traffic. An IPC reply can itself expire in flight.
    let positions = groups[0].hashes.len();
    let has = |dest: Id, ctx: Id, seller: Id, base: Address| -> Result<bool> {
        let name = if dest == a.id() {
            "a"
        } else if dest == b.id() {
            "b"
        } else {
            assert_eq!(dest, d.id());
            "d"
        };
        let storage =
            records::Directory::at(&root.join(name).join("tracker/providers"), ops.network.id());
        let page = storage.lookup(
            tracker_key(ctx, base),
            None,
            std::time::UNIX_EPOCH.elapsed()?.as_secs(),
        )?;
        let Some(r) = page.records.iter().find(|r| r.issuer.id == seller) else {
            return Ok(false);
        };
        if base == index {
            return Ok(true);
        }
        let value = r.body.value.as_ref().unwrap();
        if linked {
            let mask: archive::ResourceMask = serde_json::from_slice(value)?;
            Ok((0..positions).all(|i| mask.status(i as u64).is_ok_and(|v| v.1)))
        } else {
            let mask: archive::Coverage = serde_json::from_slice(value)?;
            Ok((0..positions).all(|i| mask.includes(i)))
        }
    };
    let complete = |dest: Id, ctx: Id, seller: Id| -> Result<bool> {
        Ok(has(dest, ctx, seller, index)? && has(dest, ctx, seller, group)?)
    };
    wait(|| complete(a.id(), a.id(), y.id()))?;
    ops.directory.permit_lookup(
        &ops.network,
        trust_network::Id::new()?,
        collection,
        ops.jo.id(),
        true,
    )?;
    let before = calls(ops, "a");
    assert!(!outside("--tracked-item", "jo", x.id())?.status.success());
    let target = Target::Item(key);
    let mut readers = vec![ops.jo.id()];
    if depth > 0 {
        ops.directory.permit_lookup(
            &ops.network,
            trust_network::Id::new()?,
            collection,
            lee.id(),
            true,
        )?;
        readers.push(lee.id());
    }
    for subject in readers {
        let grant = ops.mira.sign(Grant {
            issuance: Id::new()?,
            network: ops.network.credential(),
            subject: subject.into(),
            service: ops.locator(FIRST).ids.id,
            profile: profiles::IDS.into(),
            scope: target.scope()?,
            rights: Rights::Direct(vec![target.read()]),
            through: u64::MAX,
        })?;
        ops.authority
            .open_collection(&ops.mira, collection)?
            .client()
            .grant(target, grant)?;
    }
    assert!(!outside("--item", "jo", x.id())?.status.success());
    assert_eq!(calls(ops, "a"), before);
    read("jo", x.id())?;
    wait(|| complete(a.id(), a.id(), x.id()))?;
    assert_eq!(calls(ops, "d"), 0);
    assert_eq!(calls(ops, "b"), 0);
    drop(origin);
    fs::remove_file(root.join("jo"))?;
    if partition {
        drop(primary);
        // X can only reach D. Wait for its listing there without polling D,
        // since those polls would themselves create demand for health probes.
        let traffic = || fs::read_to_string(root.join("d.traffic")).unwrap_or_default();
        wait(|| Ok(traffic().matches("tracker_calls publish ").count() >= 2))?;
        // Let the old primary leases expire while X can still renew at D.
        // Leave enough time on BOTH mirror records for a new buyer to
        // resolve and quote them, including a failed stock check at Y.
        wait(|| Ok(!has(a.id(), a.id(), x.id(), index)? && !has(a.id(), a.id(), x.id(), group)?))?;
        let mirror_records =
            records::Directory::at(&root.join("d/tracker/providers"), ops.network.id());
        wait(|| {
            let now = std::time::UNIX_EPOCH.elapsed()?.as_secs();
            for base in [index, group] {
                let page = mirror_records.lookup(tracker_key(a.id(), base), None, now)?;
                if !page
                    .records
                    .iter()
                    .any(|r| r.issuer.id == x.id() && r.body.expires >= now + 10)
                {
                    return Ok(false);
                }
            }
            complete(d.id(), a.id(), x.id())
        })?;
        // Keep serving, but disable new announcements on this side of the partition.
        drop(x_node);
        let _stock = start(ops, "x", "archive", &[])?;
        let mut allowed = clients.to_vec();
        allowed.push(d.id());
        let denied = tracker(ops, "a", 4, &[d.id()], &clients)?;
        let _z = serve("z", json!([route(a.id(), false)]))?;
        let previous = calls(ops, "d");
        assert!(!outside("--tracked-item", "lee", z.id())?.status.success());
        assert_eq!(calls(ops, "b"), 0);
        assert_eq!(calls(ops, "d"), previous);
        drop(denied);
        let _returned = tracker(ops, "a", 4, &allowed, &clients)?;
        read("lee", z.id())?;
        assert!(calls(ops, "b") > 0 && calls(ops, "d") > previous);
        let probes = || traffic().matches("tracker predecessor_probe ").count();
        assert!((1..=4).contains(&probes()));
        println!(
            "{}",
            json!({"partition_probes":probes(),"extra_calls":calls(ops,"b")})
        );
        let idle = probes();
        std::thread::sleep(Duration::from_secs(5));
        assert_eq!(probes(), idle);
        return Ok(());
    }
    if depth > 0 {
        drop(primary);
        let busy = tracker(ops, "a", 0, &clients, &clients)?;
        let since = Instant::now();
        let baseline = calls(ops, "a");
        let primary_lookups = || -> Result<_> {
            Ok(fs::read_to_string(root.join("a.traffic"))?
                .matches("tracker_calls lookup ")
                .count())
        };
        let previous_lookups = primary_lookups()?;
        if depth == 1 {
            // Supply the actual service notice to the IDS. Count this
            // administrative call as well as all subsequent operator calls.
            let err = ops
                .authority
                .tracker(&ops.mira, a.id())?
                .health()
                .unwrap_err();
            let notice = err.downcast::<trust_network::directory::Overloaded>()?.0;
            store::save(&root.join(FIRST).join("tracker-busy.json"), &notice)?;
        }
        let _z = serve("z", json!([route(a.id(), false)]))?;
        let missing = outside("--tracked-item", "lee", z.id())?;
        ensure!(
            !missing.status.success()
                && String::from_utf8_lossy(&missing.stderr).contains(&item.index.to_string()),
            "expected missing root: {}",
            String::from_utf8_lossy(&missing.stderr)
        );
        if depth == 1 {
            assert_eq!(primary_lookups()?, previous_lookups);
        }
        let mut first = None;
        let mut root_at = None;
        let mut data_at = None;
        wait(|| {
            if root_at.is_none() && has(d.id(), a.id(), x.id(), index)? {
                root_at = Some(since.elapsed().as_millis());
            }
            if data_at.is_none() && has(d.id(), a.id(), x.id(), group)? {
                data_at = Some(since.elapsed().as_millis());
            }
            if first.is_none() {
                first = root_at.or(data_at);
            }
            Ok(root_at.is_some() && data_at.is_some())
        })?;
        let listings =
            renewal::Listings::new([index, group].map(|base| tracker_key(a.id(), base)), x.id());
        let mirror_revisions = listings.read(ops, "d")?;
        ensure!(!mirror_revisions.contains(&0), "missing mirror lease");
        read("lee", z.id())?;
        let upstream = calls(ops, "a") - baseline;
        let requests = |name: &str| -> Result<_> {
            let mut counters = BTreeMap::new();
            for line in fs::read_to_string(root.join(format!("{name}.traffic")))?.lines() {
                if let Some((kind, amount)) = line.rsplit_once(' ')
                    && (kind.starts_with("tracker_calls ") || kind.starts_with("tracker "))
                {
                    *counters.entry(kind.to_owned()).or_insert(0usize) +=
                        amount.parse::<usize>()?;
                }
            }
            Ok(counters)
        };
        println!(
            "{}",
            json!({"depth":depth,"linked":linked,"a_baseline":baseline,"a":requests("a")?,"b":requests("b")?,"d":requests("d")?,"x":requests("x")?,"z":requests("z")?,"first_offer_ms":first,"index_ms":root_at,"mask_ms":data_at,"verified_ms":since.elapsed().as_millis(),"primary_calls":upstream})
        );
        // Each observer gets one ordinary attempt and at most one probe
        // per signed cooldown, however long the outside read takes.
        let bounded = |name: &str, total: usize| -> Result<()> {
            let health = requests(name)?
                .get("tracker_calls health")
                .copied()
                .unwrap_or(0);
            ensure!(
                // In the single-mirror case the host's health request
                // supplies Z's initial observation.
                total == (if depth == 1 { 1 } else { 2 }) + health,
                "unexpected {name} workload: {total} calls, {health} probes"
            );
            let mut windows = BTreeMap::new();
            for line in fs::read_to_string(root.join(format!("{name}.traffic")))?.lines() {
                if let Some(retry) = line.strip_prefix("tracker_retry deadline ") {
                    *windows.entry(retry.parse::<u64>()?).or_insert(0usize) += 1;
                }
            }
            ensure!(
                windows.values().sum::<usize>() == total && windows.values().all(|&n| n <= 2),
                "repeated request before cooldown"
            );
            let deadlines = windows.keys().copied().collect::<Vec<_>>();
            ensure!(
                deadlines.windows(2).all(|p| p[1] >= p[0] + 4),
                "overlapping cooldown"
            );
            Ok(())
        };
        bounded("a", upstream)?;
        if depth == 2 {
            bounded("b", calls(ops, "b"))?;
            let (returned, recovered) = if linked {
                drop(busy);
                let returned = tracker(ops, "a", 4, &clients, &clients)?;
                wait(|| {
                    Ok(renewal::renewed(listings.read(ops, "a")?, mirror_revisions)
                        && complete(a.id(), a.id(), x.id())?)
                })?;
                drop(other);
                (returned, tracker(ops, "b", 4, &clients, &clients)?)
            } else {
                drop(other);
                let recovered = tracker(ops, "b", 4, &clients, &clients)?;
                wait(|| {
                    Ok(renewal::renewed(listings.read(ops, "b")?, mirror_revisions)
                        && complete(b.id(), a.id(), x.id())?)
                })?;
                let first_revisions = listings.read(ops, "b")?;
                drop(busy);
                let returned = tracker(ops, "a", 4, &clients, &clients)?;
                wait(|| {
                    Ok(renewal::renewed(listings.read(ops, "a")?, first_revisions)
                        && complete(a.id(), a.id(), x.id())?)
                })?;
                (returned, recovered)
            };
            let quiet = (calls(ops, "b"), calls(ops, "d"));
            std::thread::sleep(Duration::from_secs(13));
            assert_eq!(quiet, (calls(ops, "b"), calls(ops, "d")));
            assert_eq!(listings.read(ops, "d")?, [0, 0]);
            assert_eq!(listings.read(ops, "b")?, [0, 0]);
            assert!(complete(a.id(), a.id(), x.id())?);
            drop((returned, recovered));
        } else {
            drop((busy, other));
        }
        drop((mirror, x_node));
        read("lee", z.id())?;
        if depth == 1 {
            drop(_z);
        } else {
            // A warm Archive cannot authorize a new item read.
            w.operators.as_mut().unwrap().stop(FIRST)?;
        }
        assert!(!outside("--tracked-item", "lee", z.id())?.status.success());
        return Ok(());
    }
    let package = ops.export("recordings", Some(SECOND))?;
    let handoff = ops.stage("recordings", SECOND, &package)?;
    ops.switch(&handoff)?;
    let mut route_b = ops.authority.open_collection(&ops.mira, collection)?;
    assert_eq!(
        route_b
            .client()
            .open_item(key, item.address.link.schema())?
            .tracker()
            .unwrap()
            .primary,
        b.id()
    );
    read("owner", x.id())?;
    assert_eq!(calls(ops, "b"), 0);
    let _origin_b = serve(
        "y",
        json!([{"primary":b.id().to_string(),"publish":true,"hashes":[item.index.to_string()],"groups":groups}]),
    )?;
    wait(|| complete(b.id(), b.id(), y.id()))?;
    let _z = serve("z", json!([route(b.id(), false)]))?;
    // A cannot redirect B's clients, even if a host relays its signed notice.
    let path = root.join(SECOND).join("tracker-busy.json");
    let issued = std::time::UNIX_EPOCH.elapsed()?.as_secs();
    store::save(
        &path,
        &a.sign(trust_network::directory::Busy {
            network: ops.network.id(),
            key: None,
            issued,
            retry: issued + 60,
        })?,
    )?;
    let before = calls(ops, "b");
    assert!(!outside("--tracked-item", "owner", z.id())?.status.success());
    assert_eq!(calls(ops, "b"), before);
    assert_eq!(calls(ops, "d"), 0);
    fs::remove_file(path)?;
    read("owner", z.id())?;
    assert!(!has(b.id(), b.id(), x.id(), index)? && !has(b.id(), b.id(), x.id(), group)?);
    assert_eq!(calls(ops, "d"), 0);
    Ok(())
}

#[then("an idle supplier detects overload only at its next scheduled renewal")]
fn idle(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let (a, d, x) = (Wallet::new()?, Wallet::new()?, Wallet::new()?);
    let hash = Address::of(b"quiet");
    provision_role(ops, "x", "archive", &x, &[ops.mira.id()])?;
    for (name, key) in [("a", &a), ("d", &d)] {
        provision_role(ops, name, "tracker", key, &[x.id()])?;
    }
    let primary = tracker(ops, "a", 1, &[], &[x.id()])?;
    let _mirror = tracker(ops, "d", 1, &[], &[x.id()])?;
    store::save(
        &ops.root.join("quiet.json"),
        &json!({"upstreams":[],"trackers":[{
        "primary":a.id().to_string(),"publish":true,"lease":4,"hashes":[hash.to_string()],
        "fallbacks":[d.id().to_string()]}],"ttl":3600,"max_block_bytes":4096,"concurrency":1}),
    )?;
    let _supplier = start(ops, "x", "archive", &["--distribution", "quiet.json"])?;
    archive::open(&ops.authority, &ops.mira, x.credential())?.deposit(
        Id::new()?,
        &BTreeMap::from([(hash, b"quiet".to_vec())]),
        u64::MAX,
    )?;
    // Counting the server request would let us kill it before X had
    // received the acknowledgment, turning this into a lost-reply trial.
    let journal = ops
        .root
        .join("x/tracking")
        .join(a.id().to_string())
        .join(tracker_key(a.id(), archive::availability_key(hash)).to_string());
    let applied = |revision: u64| -> Result<bool> {
        if !journal.is_dir() {
            return Ok(false);
        }
        for file in journal.read_dir()? {
            let path = file?.path();
            if path.extension().is_some_and(|s| s == "json")
                && store::load::<serde_json::Value>(&path)
                    .is_ok_and(|v| v["Applied"]["revision"] == revision)
            {
                return Ok(true);
            }
        }
        Ok(false)
    };
    wait(|| applied(1))?;
    let started = Instant::now();
    let bytes = || -> Result<u64> {
        Ok(fs::read_to_string(ops.root.join("a.traffic"))?
            .lines()
            .filter_map(|r| r.strip_prefix("operator_bytes tracker "))
            .map(str::parse::<u64>)
            .collect::<Result<Vec<_>, _>>()?
            .iter()
            .sum())
    };
    let initial = bytes()?;
    wait(|| applied(4))?;
    let elapsed = started.elapsed().as_millis();
    assert_eq!(calls(ops, "d"), 0);
    let traffic = bytes()? - initial;
    drop(primary);
    let _overloaded = tracker(ops, "a", 0, &[], &[x.id()])?;
    let outage = Instant::now();
    wait(|| applied(5))?;
    assert_eq!(calls(ops, "d"), 1);
    println!(
        "{}",
        json!({"lease":4,"renewals":3,"elapsed_ms":elapsed,"renewal_bytes":traffic,
        "outage_ms":outage.elapsed().as_millis(),"attempts":calls(ops,"a")-4})
    );
    assert_eq!(calls(ops, "a"), 5);
    Ok(())
}
