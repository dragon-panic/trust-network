//! Root leases and opt-in block leases routed between authenticated participant endpoints.
use super::{
    Provider,
    service::{self, Request},
};
use crate::{
    circuit::{Caller, Pattern},
    crypto::{Address, Credential, Id, Signed, Statement, Wallet},
    identity::resolve_credential,
    lab::Lab,
    store::{Aggregate, Stream},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

const NEIGHBORS: usize = 4;
const REPLICAS: usize = 3;
const HOPS: usize = 24;
const MAX_TTL: u64 = 86400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Key {
    Root(Address),
    Block(Address),
}
impl Key {
    pub fn address(self) -> Address {
        let (prefix, address) = match self {
            Self::Root(a) => (b"swarm/root/1".as_slice(), a),
            Self::Block(a) => (b"swarm/block/1".as_slice(), a),
        };
        Address::of(&[prefix, address.as_bytes()].concat())
    }
}
fn node(id: Id) -> Address {
    Address::of(id.to_string().as_bytes())
}
fn distance(a: Address, b: Address) -> [u8; 32] {
    std::array::from_fn(|i| a.as_bytes()[i] ^ b.as_bytes()[i])
}
fn bucket(a: Id, b: Id) -> u32 {
    let bytes = distance(node(a), node(b));
    let mut n = 0;
    for byte in bytes {
        n += byte.leading_zeros();
        if byte != 0 {
            break;
        }
    }
    n
}
fn recognized(lab: &Lab, offer: &Signed<Provider>) -> Result<()> {
    if lab.access.is_some() {
        return offer.verify(lab.resolve(offer.issuer.id)?.credential);
    }
    offer.verify(resolve_credential(
        &lab.providers,
        &lab.directory()?,
        offer.issuer.id,
    )?)?;
    ensure!(offer.body.endpoint.is_absolute(), "invalid local endpoint");
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lease {
    pub key: Key,
    pub provider: Signed<Provider>,
    pub revision: u64,
    pub issued: u64,
    pub until: u64,
    pub withdrawn: bool,
}
impl Statement for Lease {
    const SCHEMA: &'static str = "swarm/provider-lease/1";
}
fn verify(lab: &Lab, lease: &Signed<Lease>, now: u64) -> Result<()> {
    recognized(lab, &lease.body.provider)?;
    lease.verify(lease.body.provider.issuer)?;
    let l = &lease.body;
    ensure!(
        l.revision > 0 && l.issued <= now && l.until > l.issued && l.until - l.issued <= MAX_TTL,
        "invalid provider lease interval or revision"
    );
    Ok(())
}

#[derive(Serialize, Deserialize)]
enum Event {
    Neighbor(Box<Signed<Provider>>),
    Lease(Box<Signed<Lease>>),
}
#[derive(Default)]
struct Directory {
    neighbors: BTreeMap<Id, Signed<Provider>>,
    leases: BTreeMap<(Key, Id), Signed<Lease>>,
}
impl Aggregate for Directory {
    type Event = Event;
    fn apply(&mut self, event: &Event) {
        match event {
            Event::Neighbor(peer) => {
                self.neighbors.insert(peer.issuer.id, (**peer).clone());
            }
            Event::Lease(lease) => {
                self.leases
                    .insert((lease.body.key, lease.issuer.id), (**lease).clone());
            }
        }
    }
}
pub struct Tracker {
    stream: Stream<Directory>,
    own: Credential,
}
#[derive(Serialize, Deserialize)]
pub struct Answer {
    neighbors: Vec<Signed<Provider>>,
    leases: Vec<Signed<Lease>>,
}

impl Tracker {
    pub fn at(dir: &Path, own: Credential) -> Self {
        Self {
            stream: Stream::new(dir.join("tracker")),
            own,
        }
    }
    pub fn link(&self, lab: &Lab, peer: Signed<Provider>) -> Result<()> {
        recognized(lab, &peer)?;
        ensure!(peer.issuer.id != self.own.id, "cannot add self as neighbor");
        self.stream.decide(|s, _| {
            if s.neighbors.get(&peer.issuer.id) == Some(&peer) {
                return Ok((None, ()));
            }
            let prefix = bucket(self.own.id, peer.issuer.id);
            ensure!(
                s.neighbors.contains_key(&peer.issuer.id)
                    || s.neighbors
                        .keys()
                        .filter(|id| bucket(self.own.id, **id) == prefix)
                        .count()
                        < NEIGHBORS,
                "routing bucket full"
            );
            Ok((Some(Event::Neighbor(Box::new(peer))), ()))
        })
    }
    pub fn introduce(&self, lab: &Lab, caller: &Caller, peer: Signed<Provider>) -> Result<()> {
        ensure!(
            caller.for_service(self.own, Pattern::Command)? == peer.issuer,
            "neighbor introduction requires operator"
        );
        self.link(lab, peer)
    }
    pub fn record(&self, lab: &Lab, caller: &Caller, lease: Signed<Lease>, now: u64) -> Result<()> {
        caller.for_service(self.own, Pattern::Command)?;
        verify(lab, &lease, now)?;
        ensure!(
            lease.body.issued.saturating_add(MAX_TTL) > now,
            "lease history expired"
        );
        self.stream.decide(|s, _| {
            if let Some(old) = s.leases.get(&(lease.body.key, lease.issuer.id)) {
                if old == &lease {
                    return Ok((None, ()));
                }
                ensure!(
                    old.body.revision < lease.body.revision && old.body.issued <= lease.body.issued,
                    "stale or conflicting lease revision"
                );
            } else {
                ensure!(
                    s.leases
                        .values()
                        .filter(|prior| prior.body.key == lease.body.key
                            && prior.body.issued.saturating_add(MAX_TTL) > now)
                        .count()
                        < 256,
                    "key registration quota reached"
                );
            }
            Ok((Some(Event::Lease(Box::new(lease))), ()))
        })
    }
    pub fn find(&self, caller: &Caller, key: Key, now: u64) -> Result<Answer> {
        caller.for_service(self.own, Pattern::Query)?;
        let s = self.stream.state()?;
        let mut neighbors: Vec<_> = s.neighbors.into_values().collect();
        neighbors.sort_by_key(|p| distance(node(p.issuer.id), key.address()));
        neighbors.truncate(NEIGHBORS);
        let leases = s
            .leases
            .into_values()
            .filter(|l| {
                l.body.key == key
                    && (l.body.until > now || l.body.issued.saturating_add(MAX_TTL) > now)
            })
            .collect();
        Ok(Answer { neighbors, leases })
    }
    pub fn latest(&self, key: Key, provider: Id) -> Result<Option<Signed<Lease>>> {
        Ok(self.stream.state()?.leases.remove(&(key, provider)))
    }
    pub fn retained_leases(&self, now: u64) -> Result<Vec<Signed<Lease>>> {
        Ok(self
            .stream
            .state()?
            .leases
            .into_values()
            .filter(|l| l.body.issued.saturating_add(MAX_TTL) > now)
            .collect())
    }
}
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
    lab: &Lab,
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
    lab: &Lab,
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
    lab: &Lab,
    dir: &Path,
    entry: &Signed<Provider>,
    key: Key,
    ttl: u64,
    withdrawn: bool,
    now: u64,
) -> Result<(Signed<Lease>, usize)> {
    let provider = super::offer(&dir.join("offer.json"))?;
    let actor: Wallet = crate::reader::load(&dir.join("wallet.json"))?;
    ensure!(
        actor.credential() == provider.issuer && (1..=MAX_TTL).contains(&ttl),
        "invalid operator or lease duration"
    );
    let tracker = Tracker::at(dir, provider.issuer);
    let lease = issue(&tracker, &actor, &provider, key, ttl, withdrawn, now)?;
    let copies = propagate(lab, &actor, entry, &lease, now)?;
    Ok((lease, copies))
}
fn issue(
    tracker: &Tracker,
    actor: &Wallet,
    provider: &Signed<Provider>,
    key: Key,
    ttl: u64,
    withdrawn: bool,
    now: u64,
) -> Result<Signed<Lease>> {
    tracker.stream.decide(|s, _| {
        let revision = s
            .leases
            .get(&(key, actor.id()))
            .map_or(Some(1), |l| l.body.revision.checked_add(1))
            .context("lease revision overflow")?;
        // A withdrawal outlives the maximum remaining lifetime of earlier leases.
        let until = now
            .checked_add(if withdrawn { MAX_TTL } else { ttl })
            .context("lease expiry overflow")?;
        let lease = actor.sign(Lease {
            key,
            provider: provider.clone(),
            revision,
            issued: now,
            until,
            withdrawn,
        })?;
        Ok((Some(Event::Lease(Box::new(lease.clone()))), lease))
    })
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
    lab: &Lab,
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
    let actor: Wallet = crate::reader::load(&dir.join("wallet.json"))?;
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
pub fn join(lab: &Lab, dir: &Path, bootstrap: &Signed<Provider>) -> Result<()> {
    let profile = super::offer(&dir.join("offer.json"))?;
    let wallet: Wallet = crate::reader::load(&dir.join("wallet.json"))?;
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
    lab: &Lab,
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
