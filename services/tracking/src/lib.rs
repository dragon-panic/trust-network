//! One tracker’s neighbors and signed leases. The swarm client follows referrals between trackers.
use anyhow::{Context, Result, ensure};
use custody::Provider;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};
use {
    circuit::{Caller, Pattern},
    crypto::{Address, Credential, Id, Signed, Statement, Wallet},
    directory::resolve_credential,
    runtime::Network,
    store::{Aggregate, Stream},
};

pub const NEIGHBORS: usize = 4;
pub const REPLICAS: usize = 3;
pub const HOPS: usize = 24;
pub const MAX_TTL: u64 = 86400;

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
pub fn node(id: Id) -> Address {
    Address::of(id.to_string().as_bytes())
}
pub fn distance(a: Address, b: Address) -> [u8; 32] {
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
pub fn recognized(lab: &Network, offer: &Signed<Provider>) -> Result<()> {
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
pub fn verify(lab: &Network, lease: &Signed<Lease>, now: u64) -> Result<()> {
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
    pub neighbors: Vec<Signed<Provider>>,
    pub leases: Vec<Signed<Lease>>,
}

impl Tracker {
    pub fn at(dir: &Path, own: Credential) -> Self {
        Self {
            stream: Stream::new(dir.join("tracker")),
            own,
        }
    }
    pub fn link(&self, lab: &Network, peer: Signed<Provider>) -> Result<()> {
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
    pub fn introduce(&self, lab: &Network, caller: &Caller, peer: Signed<Provider>) -> Result<()> {
        ensure!(
            caller.for_service(self.own, Pattern::Command)? == peer.issuer,
            "neighbor introduction requires operator"
        );
        self.link(lab, peer)
    }
    pub fn record(
        &self,
        lab: &Network,
        caller: &Caller,
        lease: Signed<Lease>,
        now: u64,
    ) -> Result<()> {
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
pub fn issue(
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
