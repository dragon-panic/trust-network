//! Concurrent readers can share a verified Directory page, but only under
//! the same disclosure context. No stock query or purchase runs here.
use crate::distribution::{Buyer, Lead};
use anyhow::{Result, ensure};
use client::directory::{Record, tracker_key};
use crypto::{Address, Id, Signed};
use protocol::profiles::DIRECTORY;
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub primary: String,
    #[serde(default)]
    pub lookup: bool,
    #[serde(default)]
    pub publish: bool,
    #[serde(default)]
    pub hashes: Vec<String>,
    #[serde(default)]
    pub merkle: bool,
    #[serde(default)]
    pub roots: Vec<String>,
    #[serde(default)]
    pub groups: Vec<market::Group>,
    #[serde(default)]
    pub segments: Vec<market::Segment>,
    #[serde(default)]
    pub fallbacks: Vec<String>,
    #[serde(default = "lease")]
    pub lease: u64,
}
fn lease() -> u64 {
    60
}

pub struct Context {
    pub lookup: bool,
    pub publish: bool,
    pub hashes: BTreeSet<Address>,
    pub merkle: bool,
    pub roots: BTreeSet<Address>,
    pub groups: Vec<market::Group>,
    pub segments: Vec<market::Segment>,
    pub fallbacks: Vec<Id>,
    pub lease: u64,
}
pub fn routes(
    routes: Vec<Route>,
    owner: Id,
    width: Option<u8>,
    resource: Option<(u8, bool)>,
) -> Result<BTreeMap<Id, Context>> {
    let mut result = BTreeMap::new();
    ensure!(routes.len() <= 4, "too many tracker contexts");
    for r in routes {
        let primary = r.primary.parse()?;
        let mut seen = BTreeSet::from([primary, owner]);
        let fallbacks = r
            .fallbacks
            .iter()
            .map(|s| s.parse())
            .collect::<Result<Vec<_>>>()?;
        ensure!(
            primary != owner
                && !result.contains_key(&primary)
                && (r.lookup || r.publish)
                && (4..=60).contains(&r.lease)
                && fallbacks.len() <= 3
                && fallbacks.iter().all(|id| seen.insert(*id))
                && r.roots.len() <= 64
                && (r.roots.is_empty() || r.merkle && r.publish)
                && (r.publish
                    || r.hashes.is_empty() && r.groups.is_empty() && r.segments.is_empty()),
            "invalid tracker policy"
        );
        let mut fragments = BTreeSet::new();
        for s in &r.segments {
            s.check()?;
            ensure!(
                resource == Some((s.layout.width, s.layout.double))
                    && fragments.insert((s.root, s.first)),
                "invalid provisioned resource"
            );
        }
        for g in &r.groups {
            g.check()?;
            ensure!(width == Some(g.width), "unapproved stock group width");
        }
        let hashes = r.hashes.iter().map(|s| s.parse()).collect::<Result<_>>()?;
        result.insert(
            primary,
            Context {
                lookup: r.lookup,
                publish: r.publish,
                hashes,
                merkle: r.merkle,
                roots: r.roots.iter().map(|s| s.parse()).collect::<Result<_>>()?,
                groups: r.groups,
                segments: r.segments,
                fallbacks,
                lease: r.lease,
            },
        );
    }
    Ok(result)
}

impl Context {
    pub fn order(&self, primary: Id, key: Address) -> Vec<Id> {
        use records::routing::{distance, node};
        let mut ids = self.fallbacks.clone();
        ids.sort_by_key(|id| (distance(node(*id), key), *id));
        ids.insert(0, primary);
        ids
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Query {
    destination: Id,
    primary: Option<Id>,
    key: Address,
}
struct Answer {
    records: Vec<Signed<Record>>,
    until: u64,
    fetched: std::time::Instant,
}
type Slot = Arc<Mutex<Option<Arc<Answer>>>>;
#[derive(Default)]
pub struct Discovery {
    slots: Mutex<BTreeMap<Query, Slot>>,
    pub breakers: crate::breaker::Breakers,
    previous: Mutex<BTreeMap<Address, Id>>,
}

impl Discovery {
    fn records(
        &self,
        buyer: &Buyer<'_>,
        query: Query,
        fresh_after: Option<std::time::Instant>,
    ) -> Result<Option<Arc<Answer>>> {
        let slot = {
            let mut map = self.slots.lock().unwrap();
            if !map.contains_key(&query) && map.len() >= 256 {
                let victim = map
                    .iter()
                    .find(|(_, s)| Arc::strong_count(s) == 1)
                    .map(|(q, _)| *q);
                if let Some(key) = victim {
                    map.remove(&key);
                }
                ensure!(map.len() < 256, "too many pending lookups");
            }
            map.entry(query).or_default().clone()
        };
        let mut entry = slot.lock().unwrap();
        let now = types::now()?;
        if let Some(answer) = &*entry
            && answer.until > now
            && fresh_after.is_none_or(|t| answer.fetched >= t)
        {
            cost::count("discovery", "reused", 1);
            return Ok(Some(answer.clone()));
        }
        let fetch = || -> Result<_> {
            let mut client = if query.primary.is_some() {
                buyer.network.tracker(buyer.owner, query.destination)?
            } else {
                let peer = buyer
                    .network
                    .locate(query.destination, DIRECTORY)?
                    .credential;
                buyer.network.directory(buyer.owner, peer)?
            };
            let mut remaining = 512 * 1024usize;
            let mut records = Vec::new();
            let mut until = now + 15;
            let mut after = None;
            for _ in 0..4 {
                let page = client.lookup(query.key, after)?;
                let size = serde_json::to_vec(&page)?.len();
                ensure!(size <= remaining, "discovery response budget exhausted");
                remaining -= size;
                if !page.complete {
                    cost::count("discovery", "incomplete", 1);
                    until = until.min(now + 2);
                }
                for r in page.records {
                    ensure!(
                        query.primary.is_none() || r.body.id == Id::for_obligation(query.key),
                        "invalid tracker record ID"
                    );
                    if r.body.id == Id::for_obligation(query.key) && r.issuer.id != buyer.owner.id()
                    {
                        until = until.min(r.body.expires);
                        records.push(r);
                    }
                }
                after = page.next;
                if after.is_none() {
                    break;
                }
            }
            if records.is_empty() {
                cost::count("discovery", "empty", 1);
                until = now + 1;
            }
            Ok(Arc::new(Answer {
                records,
                until,
                fetched: std::time::Instant::now(),
            }))
        };
        let answer = if query.primary.is_some() {
            self.breakers.attempt(
                buyer.network,
                buyer.owner,
                query.destination,
                Some(query.key),
                fetch,
            )?
        } else {
            Some(transport::pipe::with_timeout(
                Duration::from_secs(5),
                fetch,
            )?)
        };
        *entry = answer.clone();
        Ok(answer)
    }

    pub fn order(&self, route: &Context, primary: Id, key: Address) -> Vec<Id> {
        let mut ids = route.order(primary, key);
        if let Some(last) = self.previous.lock().unwrap().get(&key)
            && let Some(i) = ids.iter().position(|id| id == last)
            && i > 1
        {
            ids[1..=i].rotate_right(1);
        }
        ids
    }
    pub fn remember(&self, primary: Id, base: Address, dest: Id) {
        let mut previous = self.previous.lock().unwrap();
        if previous.len() >= 256 {
            previous.pop_first();
        }
        previous.insert(tracker_key(primary, base), dest);
    }
    pub fn forget(&self, primary: Option<Id>, destination: Id, base: Address) {
        let key = primary.map_or(base, |id| tracker_key(id, base));
        self.slots.lock().unwrap().remove(&Query {
            primary,
            destination,
            key,
        });
    }

    pub fn merkle_candidates(
        &self,
        buyer: &Buyer<'_>,
        primary: Id,
        destination: Id,
        base: Address,
        trail: &[(market::VerifiedNode, usize)],
    ) -> Result<Vec<Lead>> {
        let query = Query {
            destination,
            primary: Some(primary),
            key: tracker_key(primary, base),
        };
        let Some(answer) = self.records(buyer, query, None)? else {
            return Ok(vec![]);
        };
        let mut ranked = vec![];
        let now = types::now()?;
        let manifest = trail
            .last()
            .is_none_or(|(parent, _)| parent.node().height() > 0);
        for record in answer.records.iter().filter(|r| r.body.live(now)).take(16) {
            let Some(value) = &record.body.value else {
                continue;
            };
            let Ok(market::RootOffer::MerkleV1(mut mask)) = serde_json::from_slice(value) else {
                continue;
            };
            let id = record.issuer.id;
            let mut eligible = true;
            let mut complete = mask.all_nodes;
            for (level, (parent, index)) in trail.iter().enumerate() {
                if level > 0 {
                    // Only a partial ancestor needs another stock query.
                    let query = || -> Result<_> {
                        let peer = buyer
                            .network
                            .locate(id, protocol::profiles::ARCHIVE)?
                            .credential;
                        market::open(buyer.network, buyer.owner, peer)?.coverage(parent, mask.offer)
                    };
                    let Ok(Some(stock)) =
                        transport::pipe::with_timeout(Duration::from_secs(5), query)
                    else {
                        eligible = false;
                        break;
                    };
                    mask = stock.mask;
                }
                if mask.check(parent.node()).is_err() {
                    eligible = false;
                    break;
                }
                let bit = 1u64 << index;
                complete = u64::from_le_bytes(mask.complete) & bit != 0;
                if complete || manifest {
                    // A manifest-only supplier can help even with zero data.
                    complete |= manifest && mask.all_nodes;
                    break;
                }
                if u64::from_le_bytes(mask.presence) & bit == 0 {
                    eligible = false;
                    break;
                }
            }
            if eligible {
                ranked.push((
                    !complete,
                    Lead {
                        id,
                        offer: Some(mask.offer),
                        until: answer.until,
                    },
                ));
            }
        }
        ranked.sort_by_key(|(partial, _)| *partial);
        Ok(ranked.into_iter().map(|(_, lead)| lead).collect())
    }

    pub fn candidates(
        &self,
        buyer: &Buyer<'_>,
        primary: Option<Id>,
        destination: Id,
        hash: Address,
        group: Option<&market::Description>,
    ) -> Result<Vec<Lead>> {
        let base = group.map_or_else(|| market::availability_key(hash), |g| g.key());
        let key = primary.map_or(base, |id| tracker_key(id, base));
        let query = Query {
            destination,
            primary,
            key,
        };
        let since = std::time::Instant::now();
        let Some(answer) = self.records(buyer, query, None)? else {
            return Ok(vec![]);
        };
        let result = Self::matching(&answer, hash, group, primary.is_some())?;
        // A later position in the same batch may have repopulated the cache
        // after an earlier gap. Refresh a negative observation once.
        if result.is_empty()
            && answer.fetched < since
            && let Some(fresh) = self.records(buyer, query, Some(since))?
        {
            return Self::matching(&fresh, hash, group, primary.is_some());
        }
        Ok(result)
    }
    fn matching(
        answer: &Answer,
        hash: Address,
        group: Option<&market::Description>,
        tracked: bool,
    ) -> Result<Vec<Lead>> {
        let now = types::now()?;
        let mut result = Vec::new();
        for record in &answer.records {
            if !record.body.live(now) {
                continue;
            }
            let Some(value) = &record.body.value else {
                continue;
            };
            let id = record.issuer.id;
            if let Some(market::Description::Resource(s)) = group {
                let mask: market::ResourceMask = serde_json::from_slice(value)?;
                mask.check(mask.layout)?;
                if mask.layout == s.layout
                    && let Some(i) = s.hashes.iter().position(|h| *h == hash)
                    && let (true, complete) = mask.status(s.first + i as u64)?
                {
                    result.push((
                        std::cmp::Reverse(u32::from(complete)),
                        Lead {
                            id,
                            offer: Some(mask.offer),
                            until: answer.until,
                        },
                    ));
                }
            } else if let Some(market::Description::Group(g)) = group {
                let coverage = serde_json::from_slice::<market::Coverage>(value);
                let Ok(c) = coverage else {
                    ensure!(!tracked, "invalid tracker group");
                    continue;
                };
                if c.check(g).is_err() {
                    ensure!(!tracked, "invalid tracker coverage");
                    continue;
                }
                if g.hashes
                    .iter()
                    .position(|h| *h == hash)
                    .is_some_and(|i| c.includes(i))
                {
                    let count = c.mask.iter().map(|v| v.count_ones()).sum::<u32>();
                    result.push((
                        std::cmp::Reverse(count),
                        Lead {
                            id,
                            offer: Some(c.offer),
                            until: answer.until,
                        },
                    ));
                }
            } else if let Ok(ad) = serde_json::from_slice::<market::Availability>(value)
                && ad.provider == id
                && ad.hash == hash
            {
                result.push((
                    std::cmp::Reverse(1),
                    Lead {
                        id,
                        offer: Some(ad.offer),
                        until: answer.until,
                    },
                ));
            } else {
                ensure!(!tracked, "invalid tracker availability");
            }
        }
        result.sort_by_key(|(count, _)| *count);
        Ok(result.into_iter().map(|(_, lead)| lead).collect())
    }
}
