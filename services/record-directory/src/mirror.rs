//! Discovery fills a bounded volatile cache. Only a seed command journals
//! original evidence. No public listing can extend an issuer's deadline.
use super::*;
use anyhow::Context;
use crypto::Wallet;
use protocol::{
    public::{Evidence, History, MirrorReply, MirrorRequest, Scope, WINDOW},
    resolution::Lookup,
    resources::Link,
};
use service_host::Network;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Default)]
struct Seed(Option<Evidence>);
impl Aggregate for Seed {
    type Event = Evidence;
    fn apply(&mut self, event: &Evidence) {
        self.0 = Some(event.clone())
    }
}

#[derive(Default)]
struct Slot {
    cached: Option<Evidence>,
    history: History,
    retry: u64,
}
#[derive(Default)]
pub(super) struct Mirror {
    entries: Mutex<BTreeMap<Address, Arc<Mutex<Slot>>>>,
    bundles: Mutex<BTreeMap<Address, Evidence>>,
    upstream: AtomicUsize,
    breaker: super::breaker::Breakers,
}
impl Mirror {
    fn slot(&self, key: Address) -> Result<Arc<Mutex<Slot>>> {
        let mut entries = self.entries.lock().unwrap();
        if entries.len() >= 256 && !entries.contains_key(&key) {
            let victim = entries
                .iter()
                .find(|(_, s)| Arc::strong_count(s) == 1)
                .map(|(k, _)| *k)
                .context("too many active mirror lookups")?;
            entries.remove(&victim);
        }
        Ok(entries.entry(key).or_default().clone())
    }
    fn send(&self, value: &Evidence) -> Result<MirrorReply> {
        let bytes = serde_json::to_vec(value)?;
        if bytes.len() <= protocol::directory::MAX_VALUE {
            return Ok(MirrorReply::Inline(Box::new(value.clone())));
        }
        ensure!(bytes.len() <= 256 * 1024, "public bundle too large");
        let hash = Address::of(&bytes);
        let mut bundles = self.bundles.lock().unwrap();
        if bundles.len() >= 256 && !bundles.contains_key(&hash) {
            bundles.pop_first();
        }
        bundles.insert(hash, value.clone());
        Ok(MirrorReply::Digest(hash))
    }
}

impl Provider {
    fn fetch(
        &self,
        lab: &Network,
        owner: &Wallet,
        scope: &Scope,
        max_age: u64,
        history: &mut History,
    ) -> Result<Evidence> {
        let network = lab.authority()?;
        let _guard = Permit::acquire(&self.mirror.upstream)?;
        let key = scope.key(network.issuer.id)?;
        let mut candidates = Vec::new();
        for id in self.neighbors(key) {
            let replica = (|| -> Result<_> {
                let peer = network
                    .locate(id, protocol::profiles::DIRECTORY)?
                    .credential;
                let mut client = network.directory(owner, peer)?;
                client.replica(scope.clone(), max_age, &mut History::default())
            })();
            if let Ok(e) = replica {
                candidates.push(e);
            }
        }
        // Route order cannot decide which replica wins. Check older replies
        // first to detect equivocation, then compare the newest with local history.
        candidates.sort_by_key(|e| match e {
            Evidence::Credential(r) => (0, 0, r.body.revision, r.body.observed),
            Evidence::Edition(p) => {
                let o = &p.observation.body;
                (
                    o.assignment_revision,
                    o.sequence,
                    p.route.body.revision,
                    o.observed.min(p.route.body.observed),
                )
            }
        });
        let mut peers = History::default();
        for value in &candidates {
            peers.accept(network.issuer, scope, value, types::now()?, max_age)?;
        }
        if let Some(value) = candidates.pop() {
            history.accept(network.issuer, scope, &value, types::now()?, max_age)?;
            return Ok(value);
        }
        cost::count("mirror", "origin_refresh", 1);
        let lookup = match scope {
            Scope::Credential(id) => Lookup::new(*id, None)?,
            Scope::Edition(item, _) => {
                Lookup::new(item.collection.subject, Some(item.collection.collection))?
            }
        };
        let irs = network.issuer;
        let credential = protocol::public::credential_key(irs.id, lookup.subject)?;
        let route = self.mirror.breaker.call(owner.id(), irs, credential, || {
            network.public_recognition(lookup)
        })?;
        let value = match scope {
            Scope::Credential(_) => Evidence::Credential(Box::new(route)),
            Scope::Edition(item, schema) => {
                let ids = route
                    .body
                    .assignment
                    .as_ref()
                    .context("missing publication route")?
                    .locator
                    .ids;
                let target = Link::Address {
                    item: *item,
                    schema: schema.clone(),
                };
                let proof = self.mirror.breaker.call(owner.id(), ids, key, || {
                    network.public_at(owner, &target, &route)
                })?;
                Evidence::Edition(Box::new(proof))
            }
        };
        history.accept(network.issuer, scope, &value, types::now()?, max_age)?;
        Ok(value)
    }

    pub(super) fn mirror_request(
        &self,
        lab: &Network,
        owner: &Wallet,
        actor: Credential,
        request: MirrorRequest,
    ) -> Result<MirrorReply> {
        let network = lab.authority()?.issuer;
        let (scope, max_age, seed, replica) = match request {
            MirrorRequest::Bundle(hash) => {
                return Ok(self
                    .mirror
                    .bundles
                    .lock()
                    .unwrap()
                    .get(&hash)
                    .cloned()
                    .map(|e| MirrorReply::Inline(Box::new(e)))
                    .unwrap_or(MirrorReply::Missing));
            }
            MirrorRequest::Discover { scope, max_age } => (scope, max_age, None, false),
            MirrorRequest::Replica { scope, max_age } => (scope, max_age, None, true),
            MirrorRequest::Seed(e) => {
                let scope = e.scope();
                let subject = match &scope {
                    Scope::Credential(id) => *id,
                    Scope::Edition(item, _) => item.collection.subject,
                };
                ensure!(
                    actor.id == subject
                        || actor == owner.credential()
                        || self.peers.contains(&actor.id),
                    "seed requires publisher or configured operator"
                );
                (scope, WINDOW, Some(*e), false)
            }
        };
        let key = scope.key(network.id)?;
        let slot = self.mirror.slot(key)?;
        // Peers answer from local stock only and never wait on a reciprocal miss.
        let mut slot = if replica {
            let Ok(guard) = slot.try_lock() else {
                return Ok(MirrorReply::Missing);
            };
            guard
        } else {
            slot.lock().unwrap()
        };
        let now = types::now()?;
        let path = self.local.root.join("public").join(key.to_string());
        let stream = Stream::<Seed>::new(path.clone());
        if slot.cached.is_none()
            && path.try_exists()?
            && let Some(e) = stream.state()?.0
        {
            let observed = match &e {
                Evidence::Credential(r) => r.body.observed,
                Evidence::Edition(p) => p.observation.body.observed.max(p.route.body.observed),
            };
            slot.history.accept(network, &scope, &e, observed, WINDOW)?;
            slot.cached = Some(e);
        }
        if let Some(value) = seed {
            let mut history = slot.history.clone();
            history.accept(network, &scope, &value, now, WINDOW)?;
            let hash = value.digest()?;
            stream.decide(|state, _| {
                Ok((
                    (state.0.as_ref() != Some(&value)).then_some(value.clone()),
                    (),
                ))
            })?;
            slot.cached = Some(value);
            slot.history = history;
            slot.retry = 0;
            return Ok(MirrorReply::Digest(hash));
        }
        if let Some(value) = &slot.cached
            && value.scope() == scope
            && value.within(now, max_age)
        {
            cost::count("mirror", "hit", 1);
            let result = value.clone();
            drop(slot);
            return self.mirror.send(&result);
        }
        if replica {
            return Ok(MirrorReply::Missing);
        }
        ensure!(slot.retry <= now, "origin cooling down");
        let mut history = slot.history.clone();
        let result =
            service_host::endpoint::with_timeout(std::time::Duration::from_secs(30), || {
                self.fetch(lab, owner, &scope, max_age, &mut history)
            });
        if result.is_err() {
            slot.retry = types::now()?.saturating_add(2);
        }
        let value = result?;
        let reply = self.mirror.send(&value)?;
        slot.history = history;
        slot.cached = Some(value);
        Ok(reply)
    }
}

struct Permit<'a>(&'a AtomicUsize);
impl<'a> Permit<'a> {
    fn acquire(count: &'a AtomicUsize) -> Result<Self> {
        if count.fetch_add(1, Ordering::AcqRel) >= 8 {
            count.fetch_sub(1, Ordering::Release);
            anyhow::bail!("mirror refresh capacity reached")
        }
        Ok(Self(count))
    }
}
impl Drop for Permit<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Release);
    }
}
