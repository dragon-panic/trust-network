//! Root leases and opt-in block leases routed between authenticated participant endpoints.
use super::{
    Provider,
    service::{self, Request},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
pub use tracking::{Answer, Key, Lease, Tracker};
use tracking::{HOPS, MAX_TTL, NEIGHBORS, REPLICAS, distance, issue, node, recognized, verify};
use {
    circuit::Pattern,
    crypto::{Address, Id, Signed, Wallet},
    runtime::Network,
};
#[derive(Serialize, Deserialize)]
pub struct Hop {
    pub peer: Id,
    pub answered: bool,
    pub lease_records: usize,
}
#[derive(Serialize, Deserialize)]
pub struct Lookup {
    pub trace: Vec<Hop>,
    pub candidates: Vec<Signed<Lease>>,
    pub homes: Vec<Signed<Provider>>,
}
/// Iterative XOR lookup. Every discovered endpoint was supplied by a peer and
/// is checked independently against the network identity service.
pub fn lookup(
    lab: &Network,
    actor: &Wallet,
    entry: &Signed<Provider>,
    key: Key,
    now: u64,
) -> Result<Lookup> {
    recognized(lab, entry)?;
    let mut known = BTreeMap::from([(entry.issuer.id, entry.clone())]);
    let mut tried = BTreeSet::new();
    let mut live = BTreeMap::new();
    let mut trace = Vec::new();
    let mut latest: BTreeMap<Id, Signed<Lease>> = BTreeMap::new();
    for _ in 0..HOPS {
        let mut nearest: Vec<_> = known
            .values()
            .filter(|p| !tried.contains(&p.issuer.id) || live.contains_key(&p.issuer.id))
            .collect();
        nearest.sort_by_key(|p| distance(node(p.issuer.id), key.address()));
        let Some(peer) = nearest
            .into_iter()
            .take(NEIGHBORS)
            .find(|p| !tried.contains(&p.issuer.id))
            .cloned()
        else {
            break;
        };
        tried.insert(peer.issuer.id);
        let reply: Result<Answer> = service::with_provider(lab, actor, &peer, |c| {
            c.call(Pattern::Query, &Request::Find(key))
        });
        trace.push(Hop {
            peer: peer.issuer.id,
            answered: reply.is_ok(),
            lease_records: reply.as_ref().map_or(0, |a| a.leases.len()),
        });
        let Ok(answer) = reply else { continue };
        ensure!(
            answer.neighbors.len() <= NEIGHBORS && answer.leases.len() <= 256,
            "oversized tracker reply"
        );
        live.insert(peer.issuer.id, peer);
        for neighbor in answer.neighbors {
            if recognized(lab, &neighbor).is_ok() {
                known.entry(neighbor.issuer.id).or_insert(neighbor);
            }
        }
        for lease in answer.leases {
            if lease.body.key != key || verify(lab, &lease, now).is_err() {
                continue;
            }
            let current = latest.get(&lease.issuer.id);
            if let Some(old) = current
                && old.body.revision == lease.body.revision
            {
                ensure!(old == &lease, "provider signed conflicting revisions");
            }
            if current.is_none_or(|old| old.body.revision < lease.body.revision) {
                latest.insert(lease.issuer.id, lease);
            }
        }
    }
    let mut homes: Vec<_> = live.into_values().collect();
    ensure!(!homes.is_empty(), "no reachable tracker");
    homes.sort_by_key(|p| distance(node(p.issuer.id), key.address()));
    homes.truncate(REPLICAS);
    Ok(Lookup {
        trace,
        candidates: latest
            .into_values()
            .filter(|l| !l.body.withdrawn && l.body.until > now)
            .collect(),
        homes,
    })
}
pub fn propagate(
    lab: &Network,
    actor: &Wallet,
    entry: &Signed<Provider>,
    lease: &Signed<Lease>,
    now: u64,
) -> Result<usize> {
    verify(lab, lease, now)?;
    let route = lookup(lab, actor, entry, lease.body.key, now)?;
    let mut copies = 0;
    for peer in route.homes {
        if service::with_provider(lab, actor, &peer, |c| {
            c.call::<_, ()>(Pattern::Command, &Request::Record(Box::new(lease.clone())))
        })
        .is_ok()
        {
            copies += 1;
        }
    }
    ensure!(copies > 0, "no reachable home accepted lease");
    Ok(copies)
}
/// Save the source revision before forwarding it. Anti-entropy can resume after a crash.
pub fn announce(
    lab: &Network,
    dir: &Path,
    entry: &Signed<Provider>,
    key: Key,
    ttl: u64,
    withdrawn: bool,
    now: u64,
) -> Result<(Signed<Lease>, usize)> {
    let provider = super::offer(&dir.join("offer.json"))?;
    let actor: Wallet = store::load(&dir.join("wallet.json"))?;
    ensure!(
        actor.credential() == provider.issuer && (1..=MAX_TTL).contains(&ttl),
        "invalid operator or lease duration"
    );
    let tracker = Tracker::at(dir, provider.issuer);
    let lease = issue(&tracker, &actor, &provider, key, ttl, withdrawn, now)?;
    let copies = propagate(lab, &actor, entry, &lease, now)?;
    Ok((lease, copies))
}
#[derive(Serialize)]
pub struct BatchRegistration {
    pub announcements: usize,
    pub registration_requests: usize,
    pub acknowledged_records: usize,
}
/// Group distinct address leases by responsible peer. Each signed revision remains
/// independently verifiable and the origin retains it for resynchronization.
pub fn announce_blocks(
    lab: &Network,
    dir: &Path,
    entry: &Signed<Provider>,
    addresses: &[Address],
    ttl: u64,
    now: u64,
) -> Result<BatchRegistration> {
    ensure!(
        !addresses.is_empty()
            && addresses.len() <= 64
            && addresses.iter().collect::<BTreeSet<_>>().len() == addresses.len(),
        "expected 1 to 64 distinct block addresses"
    );
    ensure!((1..=MAX_TTL).contains(&ttl), "invalid lease duration");
    let provider = super::offer(&dir.join("offer.json"))?;
    let actor: Wallet = store::load(&dir.join("wallet.json"))?;
    ensure!(
        provider.issuer == actor.credential(),
        "wrong participant wallet"
    );
    let custody = super::custody::Custody::at(dir, &actor, &provider)?;
    ensure!(
        custody
            .available(None, addresses, now)?
            .into_iter()
            .all(|present| present),
        "advertised inventory unavailable"
    );
    let tracker = Tracker::at(dir, actor.credential());
    let mut destinations: BTreeMap<Id, (Signed<Provider>, Vec<Signed<Lease>>)> = BTreeMap::new();
    for address in addresses {
        let key = Key::Block(*address);
        let lease = issue(&tracker, &actor, &provider, key, ttl, false, now)?;
        for peer in lookup(lab, &actor, entry, key, now)?.homes {
            destinations
                .entry(peer.issuer.id)
                .or_insert_with(|| (peer, Vec::new()))
                .1
                .push(lease.clone());
        }
    }
    let mut covered = BTreeSet::new();
    let mut result = BatchRegistration {
        announcements: addresses.len(),
        registration_requests: 0,
        acknowledged_records: 0,
    };
    for (peer, leases) in destinations.into_values() {
        result.registration_requests += 1;
        let ack: Result<Vec<bool>> = service::with_provider(lab, &actor, &peer, |c| {
            c.call(Pattern::Command, &Request::RecordBatch(leases.clone()))
        });
        if let Ok(ack) = ack {
            ensure!(
                ack.len() == leases.len(),
                "wrong batch acknowledgment length"
            );
            for (lease, accepted) in leases.into_iter().zip(ack) {
                if accepted {
                    result.acknowledged_records += 1;
                    covered.insert(lease.body.key);
                }
            }
        }
    }
    ensure!(
        covered.len() == addresses.len(),
        "some block leases await synchronization"
    );
    Ok(result)
}
pub fn join(lab: &Network, dir: &Path, bootstrap: &Signed<Provider>) -> Result<()> {
    let profile = super::offer(&dir.join("offer.json"))?;
    let wallet: Wallet = store::load(&dir.join("wallet.json"))?;
    ensure!(
        profile.issuer == wallet.credential(),
        "wrong participant wallet"
    );
    service::with_provider(lab, &wallet, bootstrap, |c| {
        c.call::<_, ()>(
            Pattern::Command,
            &Request::Introduce(Box::new(profile.clone())),
        )
    })?;
    Tracker::at(dir, wallet.credential()).link(lab, bootstrap.clone())
}

#[derive(Serialize, Deserialize)]
pub struct Location {
    pub providers: Vec<Signed<Provider>>,
    pub lookup_hops: usize,
    pub empty_replies: usize,
    pub have_queries: usize,
    pub failed_have_queries: usize,
}
/// Confirm candidate holdings at the providers themselves before buying a delivery.
pub fn locate(
    lab: &Network,
    actor: &Wallet,
    entry: &Signed<Provider>,
    key: Key,
    block: Address,
    now: u64,
) -> Result<Location> {
    if let Key::Block(a) = key {
        ensure!(
            a == block,
            "isolated block lookup must name the requested block"
        );
    }
    let directory = lookup(lab, actor, entry, key, now)?;
    let mut found = Location {
        providers: Vec::new(),
        lookup_hops: directory.trace.len(),
        empty_replies: directory
            .trace
            .iter()
            .filter(|h| h.answered && h.lease_records == 0)
            .count(),
        have_queries: directory.candidates.len(),
        failed_have_queries: 0,
    };
    for candidate in directory.candidates {
        let provider = candidate.body.provider;
        let have: Result<bool> = service::with_provider(lab, actor, &provider, |c| match key {
            Key::Root(root) => {
                let flags: Vec<bool> = c.call(
                    Pattern::Query,
                    &Request::Have {
                        root,
                        addresses: vec![block],
                    },
                )?;
                ensure!(flags.len() == 1, "wrong Have reply length");
                Ok(flags[0])
            }
            Key::Block(address) => c.call(Pattern::Query, &Request::HavePublished(address)),
        });
        match have {
            Ok(true) => found.providers.push(provider),
            Ok(false) => (),
            Err(_) => found.failed_have_queries += 1,
        }
    }
    Ok(found)
}
