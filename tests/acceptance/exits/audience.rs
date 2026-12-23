//! One live IDS subscriber feeds simulated local replicas. Each replica has
//! its own cache, saved links, approval and last processed edition.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
use trust_network::{Credential, Statement};
type Objects = BTreeMap<Address, Vec<u8>>;

#[derive(serde::Deserialize, Serialize)]
struct Gift {
    to: Id,
    amount: u64,
}
impl Statement for Gift {
    const SCHEMA: &'static str = "trial/gift/1";
}

struct Reader {
    follow: Option<Link>,
    pin: Option<Exact>,
    approval: Option<kit::Approval>,
    cache: Objects,
    seen: Exact,
    notices: Vec<u64>,
    late: bool,
    approve: bool,
    installed: bool,
}

fn install(
    r: &Release,
    who: Credential,
    cache: &mut Objects,
    peer: &mut Objects,
    served: &mut usize,
) -> Result<kit::Approval> {
    let bytes = r.link.recover(who, r.link.record.body.item, |h| {
        if let Some(b) = cache.get(&h) {
            return Ok(b.clone());
        }
        let data = peer.get(&h).unwrap_or(&r.objects[&h]).clone();
        if peer.contains_key(&h) {
            *served += data.len();
        }
        cache.insert(h, data.clone());
        Ok(data)
    })?;
    assert_eq!(bytes, r.file);
    let pkg = bundles::inspect(&bytes, who)?;
    let approval = pkg.approve(&pkg.signed.body.capabilities)?;
    assert!(pkg.authorized(&approval));
    peer.extend(cache.clone());
    Ok(approval)
}

fn parallel<T: Send>(values: &mut [T], job: impl Fn(&mut T) -> Result<()> + Sync) -> Result<()> {
    std::thread::scope(|scope| {
        let threads = values
            .chunks_mut(100)
            .map(|group| {
                let check = &job;
                scope.spawn(move || group.iter_mut().try_for_each(check))
            })
            .collect::<Vec<_>>();
        for t in threads {
            t.join().unwrap()?;
        }
        Ok(())
    })
}

#[then("a thousand simulated readers reconcile the update after the publishing IDS moves")]
fn audience(w: &mut World) -> Result<()> {
    let clock = Instant::now();
    let mut ops = Operators::new(&w.temp.0)?;
    let (old, new) = publication(&ops)?;
    let who = ops.mira.credential();
    let item = old.link.record.body.item;
    let target = Target::Item(item);
    let first = old.link.pin(who, item)?;
    let curator = Wallet::new()?;
    let garden = directory_item(&curator);
    let network = ops.network.id();
    let directory = catalog::publish(
        network,
        &curator,
        garden,
        vec![review(
            network,
            &curator,
            "crop",
            &first,
            "Use on local photos",
        )?],
    )?;
    let mut peers = Objects::new();
    let mut traffic = 0;
    let mut users = vec![];
    let mut receipts = BTreeMap::new();
    let mut debits = BTreeSet::new();

    let mut paid = 0;
    // Seed a single peer for each unique ciphertext. Subsequent SDK reads
    // verify from that store. Group work only to parallelize verification.
    let mut first_cache = Objects::new();
    let path = catalog::browse(network, curator.credential(), garden, &directory, |_| {
        Some(curator.credential())
    })?;
    assert!(path[0].check(who, &old.link)?.1);
    let discovered = clock.elapsed().as_millis();
    let mut first_approval = Some(install(
        &old,
        who,
        &mut first_cache,
        &mut peers,
        &mut traffic,
    )?);
    let installed = clock.elapsed().as_millis();
    for i in 0..1000 {
        let reader = Wallet::new()?;
        let mut cache = Objects::new();
        if i == 0 {
            cache = std::mem::take(&mut first_cache);
        }
        users.push(Reader {
            follow: (i % 5 != 0).then(|| Link::Address {
                item,
                schema: kit::SCHEMA.into(),
            }),
            pin: (i % 4 == 0).then(|| first.clone()),
            approval: first_approval.take(),
            cache,
            seen: first.clone(),
            notices: vec![],
            late: i % 3 == 0,
            approve: i % 7 != 0,
            installed: false,
        });
        if (i * 13 % 1000) < 125 {
            let gift = reader.sign(Gift {
                to: who.id,
                amount: 2,
            })?;
            gift.verify(reader.credential())?;
            assert_eq!(gift.body.to, who.id);
            assert!(debits.insert(reader.id()));
            receipts.insert(gift.reference()?, gift.body.amount);
            if i == 0 {
                paid = clock.elapsed().as_millis();
            }
        }
    }
    let peer = &peers;
    let cc = curator.credential();
    parallel(&mut users[1..], |u| {
        let paths = catalog::browse(network, cc, garden, &directory, |id| {
            (id == cc.id).then_some(cc)
        })?;
        assert_eq!(paths[0].check(who, &old.link)?, (first.clone(), true));
        let bytes = old.link.recover(who, item, |h| {
            u.cache.insert(h, peer[&h].clone());
            Ok(peer[&h].clone())
        })?;
        let pkg = bundles::inspect(&bytes, who)?;
        u.approval = Some(pkg.approve(&pkg.signed.body.capabilities)?);
        Ok(())
    })?;
    traffic += users[1..]
        .iter()
        .flat_map(|u| u.cache.values())
        .map(Vec::len)
        .sum::<usize>();
    let cohort = users.iter().filter(|u| u.follow.is_some()).count();
    let pinned = users.iter().filter(|u| u.pin.is_some()).count();
    // Friday noon, then Saturday noon. The simulated clock controls event
    // scheduling only. The actual grant and cutoff use service clocks.
    let friday = 12 * 3600;
    let saturday = friday + 86400;
    let backup = ops.export("applications", Some(SECOND))?;
    let ready = ops.stage("applications", SECOND, &backup)?;
    ops.switch(&ready)?;
    ops.stop(FIRST)?;
    grant(&ops, item, SECOND)?;
    let mut route = ops.authority.open_collection(&ops.jo, item.collection)?;
    let cursor = route.client().snapshot(target)?.cursor;
    let update = publish(&ops, &new)?;
    let batch = route.client().poll(target, cursor)?;
    assert_eq!(batch.notices.len(), 1);
    assert_eq!(
        (batch.notices[0].item, batch.notices[0].revision),
        (item, update.revision)
    );
    assert_eq!(
        route
            .client()
            .open_item(item, kit::SCHEMA)?
            .metadata()
            .record,
        new.link.record
    );
    let mut late = ops.authority.open_collection(&ops.jo, item.collection)?;
    let snapshot = late.client().snapshot(target)?.page.unwrap();
    assert_eq!(snapshot.records[0].record, new.link.record);
    let mut delays = vec![];
    for (i, u) in users.iter_mut().enumerate() {
        let Some(link) = &u.follow else {
            continue;
        };
        let arrival = saturday + if u.late { 2 * 86400 } else { 0 } + (i % 60) * 60;
        let record = if u.late {
            &snapshot.records[0].record
        } else {
            &new.link.record
        };
        for _ in 0..2 {
            let pin = Record::verify(record, who, link.item(), link.schema())?;
            assert!(link.matches(&pin));
            if pin == u.seen {
                continue;
            }
            assert_eq!(pin, update);
            u.seen = pin;
            u.notices.push(update.revision);
            delays.push(arrival - saturday);
        }
    }
    let reader = users
        .iter_mut()
        .find(|u| u.follow.is_some() && u.approve && !u.late)
        .unwrap();
    let before = peers.values().map(Vec::len).sum::<usize>();
    let approval = install(&new, who, &mut reader.cache, &mut peers, &mut traffic)?;
    let incremental = peers.values().map(Vec::len).sum::<usize>() - before;
    reader.installed = true;
    assert!(bundles::inspect(&new.file, who)?.authorized(&approval));
    parallel(&mut users, |u| {
        if u.follow.is_some() && u.approve && !u.installed {
            let bytes = new.link.recover(who, item, |h| {
                Ok(u.cache
                    .entry(h)
                    .or_insert_with(|| peers[&h].clone())
                    .clone())
            })?;
            let pkg = bundles::inspect(&bytes, who)?;
            assert!(!pkg.authorized(u.approval.as_ref().unwrap()));
            u.installed = pkg.authorized(&pkg.approve(&pkg.signed.body.capabilities)?);
        }
        if let Some(pin) = &u.pin {
            assert_eq!(old.link.pin(who, item)?, *pin);
            let bytes = old
                .link
                .recover(who, pin.item, |h| Ok(u.cache[&h].clone()))?;
            assert!(bundles::inspect(&bytes, who)?.authorized(u.approval.as_ref().unwrap()));
        }
        assert_eq!(u.installed, u.follow.is_some() && u.approve);
        Ok(())
    })?;
    let updates = users.iter().filter(|u| u.installed).count();
    let missing = users
        .iter()
        .filter(|u| u.follow.is_some() && u.notices.is_empty())
        .count();
    let duplicate = users
        .iter()
        .map(|u| u.notices.len().saturating_sub(1))
        .sum::<usize>();
    assert_eq!(
        (
            cohort,
            pinned,
            receipts.len(),
            debits.len(),
            missing,
            duplicate,
            delays.len()
        ),
        (800, 250, 125, 125, 0, 0, 800)
    );
    delays.sort();
    let net = receipts.values().sum::<u64>();
    assert_eq!(net, 250);
    println!(
        "{}",
        json!({"users":users.len(),"followers":cohort,"pins":pinned,"gifts":receipts.len(),
        "net":net,"notices":delays.len(),"late":delays.iter().filter(|&&v|v>=2*86400).count(),
        "missed":missing,"duplicates":duplicate,"approved_updates":updates,
        "latency_seconds":[delays[399],delays[759],delays[799]],
        "publisher_objects":[before,incremental],"peer_bytes":traffic+incremental*(updates-1),
        "ids_cutoff_bytes":serde_json::to_vec(&backup)?.len(),"measured_ms":[discovered,installed,paid,clock.elapsed().as_millis()]})
    );
    Ok(())
}
