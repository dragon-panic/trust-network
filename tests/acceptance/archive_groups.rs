use super::{
    World, binary,
    personal_network::launch,
    record_directory::{configured_service, service},
};
use anyhow::{Context, Result, ensure};
use cucumber::then;
use std::{
    collections::BTreeMap,
    fs,
    process::Command,
    time::{Duration, Instant},
};
use trust_network::{
    Authority, Id, Wallet,
    archive::{self, Group},
    cas,
    data::Blocks,
    local_operator::{self, Request},
    resolution::Registration,
};

fn wait(mut predicate: impl FnMut() -> Result<bool>) -> Result<()> {
    let start = Instant::now();
    while !predicate()? {
        ensure!(
            start.elapsed() < Duration::from_secs(40),
            "coverage did not converge"
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}

#[then(
    expr = "the Archive restores a gap in a group of width {int} and finds another supplier when a mask goes stale"
)]
fn overlap(w: &mut World, width: u8) -> Result<()> {
    trial(w, Some(width))
}

#[then("three suppliers advertise by hash and a missing position can be restored")]
fn plain(w: &mut World) -> Result<()> {
    trial(w, None)
}

fn trial(w: &mut World, width: Option<u8>) -> Result<()> {
    let root = &w.temp.0;
    w.personal.node = Some(launch(root, &"yes\n".repeat(80))?);
    let network: Authority = store::load(&root.join("client/networks/home"))?;
    let (_records, directory) = service(root, "ads", "directory", &[])?;
    let (origin, y) = service(root, "y", "archive", &[])?;
    let buyer = Wallet::new()?;
    local_operator::apply(
        &network,
        Request::EnrollService(buyer.sign(Registration {
            network: network.issuer.id,
            recovery: network.issuer,
        })?),
    )?;
    let permit = |a, b| local_operator::permit(&network, trust_network::Id::new()?, a, b, true);
    permit(buyer.id(), y.id)?;
    permit(buyer.id(), directory.id)?;
    let launch_archive = |name: &str, discover: bool| {
        let path = root.join(format!("{name}.json"));
        let policy = serde_json::json!({
            "upstreams":if discover {vec![]} else {vec![y.id.to_string()]},
            "lookup":if discover {vec![directory.id.to_string()]} else {vec![]},
            "publish":[directory.id.to_string()],"group_width":width,
            "max_block_bytes":4096,"ttl":3600,"concurrency":4
        });
        store::save(&path, &policy)?;
        configured_service(root, name, "archive", &[], Some(&path))
    };
    let (_z, z) = launch_archive("z", true)?;
    permit(buyer.id(), z.id)?;
    permit(z.id, directory.id)?;
    let mut nodes = vec![];
    let mut suppliers = vec![];
    for name in ["north", "west", "east"] {
        let (node, service) = launch_archive(name, false)?;
        permit(buyer.id(), service.id)?;
        permit(z.id, service.id)?;
        permit(service.id, y.id)?;
        permit(service.id, directory.id)?;
        nodes.push(node);
        suppliers.push(service);
    }
    let samples = (0..27000).map(|n| (n % 233) as u8).collect::<Vec<_>>();
    let mut blobs = BTreeMap::new();
    let mut ordered = vec![];
    let length = samples.len() as u64;
    let (share, stats) = cas::pack(&samples[..], length, &[], cas::Mode::Small, |h, b| {
        ordered.push(h);
        blobs.insert(h, b.to_vec());
        Ok(())
    })?;
    assert_eq!((stats.index_blocks, stats.data_blocks), (1, 7));
    assert_eq!(ordered.pop(), Some(share.root));
    let group = width.map(|n| Group::new(n, &ordered)).transpose()?;
    archive::open(&network, &buyer, y)?.deposit(Id::new()?, &blobs, u64::MAX)?;
    let masks = || -> Result<_> {
        let mut client = network.directory(&buyer, directory)?;
        let Some(group) = &group else {
            let mut seen = BTreeMap::new();
            for (index, &hash) in ordered.iter().enumerate() {
                let found = archive::discover(&mut client, hash, 1)?;
                assert!(found.complete);
                for ad in found.offers {
                    *seen.entry(ad.provider).or_insert(0u8) |= 1 << index;
                }
            }
            return Ok(seen);
        };
        let (offers, complete) = archive::discover_group(&mut client, group, 1)?;
        assert!(complete);
        Ok(offers
            .into_iter()
            .map(|ad| (ad.provider, ad.coverage.mask[0]))
            .collect::<BTreeMap<_, _>>())
    };
    let mut north = archive::open(&network, &buyer, suppliers[0])?;
    if let Some(group) = &group {
        north.describe(group)?;
        assert!(masks()?.is_empty());
        assert!(!root.join("north/upstream").exists());
        let mut forged = group.clone();
        forged.hashes.reverse();
        let mut raw = network.channel(&buyer, suppliers[0], trust_network::profiles::ARCHIVE)?;
        assert!(
            raw.call::<_, archive::Reply>(
                trust_network::Pattern::Command,
                &archive::Request::Describe(forged)
            )
            .is_err()
        );
    }
    let seed = |index: usize, positions: &[usize]| -> Result<()> {
        let mut client = archive::open(&network, &buyer, suppliers[index])?;
        if let Some(group) = &group {
            client.describe(group)?;
        }
        for &i in positions {
            ensure!(client.buy(ordered[i])? == blobs[&ordered[i]]);
        }
        Ok(())
    };
    // The root is discoverable by its ordinary hash and is never in the mask.
    north.buy(share.root)?;
    seed(0, &[0, 1, 2])?;
    seed(1, &[2, 3, 4])?;
    seed(2, &[4, 5, 6])?;
    let child = cas::Child {
        share,
        logical_bytes: length,
    };
    wait(|| {
        let seen = masks()?;
        Ok(seen.get(&suppliers[0].id) == Some(&7)
            && seen.get(&suppliers[1].id) == Some(&28)
            && seen.get(&suppliers[2].id) == Some(&112)
            && !archive::discover(
                &mut network.directory(&buyer, directory)?,
                child.share.root,
                1,
            )?
            .offers
            .is_empty())
    })?;
    // An ordinary hash lookup cannot accidentally find a grouped listing.
    assert_eq!(
        group.is_some(),
        archive::discover(&mut network.directory(&buyer, directory)?, ordered[3], 1)?
            .offers
            .is_empty()
    );
    let evict = |i: usize| -> Result<()> {
        let result = Command::new(binary("tn-node"))
            .current_dir(root)
            .args([
                "--home",
                "west",
                "cache",
                "--hash",
                &ordered[i].to_string(),
                "--evict",
            ])
            .output()?;
        ensure!(
            result.status.success(),
            "eviction: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        Ok(())
    };
    evict(3)?;
    wait(|| Ok(masks()?.get(&suppliers[1].id) == Some(&20)))?;
    let range = 4234..23002;
    let read = || -> Result<Vec<u8>> {
        let pool = archive::Pool::connect(&network, &buyer, y.id, &[z.id], &())?;
        let mut data = vec![];
        if let Some(width) = width {
            let pool = pool.grouped(width)?;
            cas::read_child_grouped(
                &child,
                range.clone(),
                width,
                |h| pool.fetch(y.id, h),
                |g| pool.describe(y.id, g),
                |batch| pool.prepare(y.id, batch),
                &mut data,
            )?;
        } else {
            cas::read_child_batched(
                &child,
                range.clone(),
                |h| pool.fetch(y.id, h),
                |batch| pool.prepare(y.id, batch),
                &mut data,
            )?;
        }
        Ok(data)
    };
    let traffic = || -> Result<u64> {
        Ok(fs::read_to_string(root.join("ads.traffic"))?
            .lines()
            .filter_map(|line| line.strip_prefix("operator_bytes records "))
            .map(str::parse::<u64>)
            .collect::<std::result::Result<Vec<_>, _>>()?
            .iter()
            .sum())
    };
    let before = traffic()?;
    let start = Instant::now();
    let err = read().unwrap_err();
    ensure!(
        format!("{err:#}").contains(&ordered[3].to_string()),
        "wrong uncovered hash: {err:#}"
    );
    let gap_time = start.elapsed();
    let gap_bytes = traffic()? - before;
    seed(1, &[3])?;
    wait(|| Ok(masks()?.get(&suppliers[1].id) == Some(&28)))?;
    // A separate circuit buys the last position without describing the
    // group. West will advertise this backup by hash alone.
    let last = ordered[6];
    if group.is_some() {
        let mut west = archive::open(&network, &buyer, suppliers[1])?;
        assert_eq!(west.buy(last)?, blobs[&last]);
        wait(|| {
            let found = archive::discover(&mut network.directory(&buyer, directory)?, last, 1)?;
            Ok(found.offers.iter().any(|ad| ad.provider == suppliers[1].id))
        })?;
    }
    drop(origin);
    let before = traffic()?;
    let start = Instant::now();
    let got = read().with_context(|| format!("restoring position 3 ({})", ordered[3]))?;
    let elapsed = start.elapsed();
    let resume_bytes = traffic()? - before;
    let description_bytes = group
        .clone()
        .map(|g| serde_json::to_vec(&archive::Request::Describe(g)))
        .transpose()?
        .map_or(0, |v| v.len());
    let report = serde_json::json!({
        "width":width, "gap_ms":gap_time.as_millis(), "gap_directory_bytes":gap_bytes,
        "resume_ms":elapsed.as_millis(), "resume_directory_bytes":resume_bytes,
        "description_json_bytes":description_bytes, "requested_bytes":range.end-range.start,
    });
    ensure!(got == samples[range.start as usize..range.end as usize]);
    // Z acquired exactly positions 1..=5 and the root, including verified
    // blocks from the failed attempt. No request for either neighbor.
    wait(|| Ok(masks()?.get(&z.id) == Some(&62)))?;
    let mut bought = archive::open(&network, &buyer, z)?;
    for (i, h) in ordered.iter().enumerate() {
        assert_eq!(bought.have(*h)?.is_some(), (1..=5).contains(&i));
    }
    if let Some(group) = &group {
        // East disappears before it can withdraw its signed mask. Z must
        // fall back to the ordinary listing within a single purchase.
        drop(nodes.pop().unwrap());
        let seen = masks()?;
        let covering = seen
            .iter()
            .filter_map(|(&id, &mask)| (mask & (1 << 6) != 0).then_some(id))
            .collect::<Vec<_>>();
        assert_eq!(covering, [suppliers[2].id]);
        bought.describe(group)?;
        assert_eq!(bought.buy(last)?, blobs[&last]);
        assert!(bought.have(last)?.is_some());
    }
    evict(2)?;
    evict(3)?;
    evict(4)?;
    wait(|| Ok(!masks()?.contains_key(&suppliers[1].id)))?;
    drop(nodes);
    ensure!(read()? == got);
    if let Some(dir) = std::env::var_os("TN_GROUP_REPORT") {
        store::save(
            &std::path::PathBuf::from(dir).join(format!("{}.json", width.unwrap_or(0))),
            &report,
        )?;
    }
    println!("{report}");
    Ok(())
}
