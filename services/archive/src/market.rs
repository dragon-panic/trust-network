//! Provider storage, independent of any stream, collection or audience.
mod graph;
mod merkle;
use anyhow::{Context, Result, ensure};
use circuit::{Caller, Pattern};
use crypto::{Address, Id, Signed, Wallet};
use inventory::market::*;
use inventory::paid::{Accounts, Claim, Funded, Settlement};
pub use merkle::Memberships;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use store::{Aggregate, Stream, install_or_compare};

/// The first acquisition commits the ordered description. Later purchases
/// in that group need only its authenticated digest.
#[derive(Serialize, Deserialize)]
enum Membership {
    First(Address, Description),
    Known(Address),
}

#[derive(Serialize, Deserialize)]
enum Event {
    Seeded(Box<graph::Accepted>),
    Accepted {
        quote: Signed<StorageQuote>,
        until: u64,
    },
    Retained(Signed<Receipt>),
    Cached {
        block: Block,
        through: u64,
        automatic: bool,
        group: Option<Membership>,
        tracker: Option<Id>,
        manifest: Option<Address>,
    },
    Evicted(Address),
}
type Key = (Id, Id);
struct Agreement {
    quote: Signed<StorageQuote>,
    until: u64,
    receipt: Option<Signed<Receipt>>,
}
impl Agreement {
    fn live(&self, now: u64) -> bool {
        if self.receipt.is_some() {
            self.quote.body.retention.through > now
        } else {
            self.until > now
        }
    }
}
#[derive(Default)]
struct State {
    cache: BTreeMap<Address, (Block, u64)>,
    automatic: BTreeMap<Address, u64>,
    trackers: BTreeMap<Address, Id>,
    manifests: BTreeMap<Address, Address>,
    groups: BTreeMap<Address, Address>,
    descriptions: BTreeMap<Address, Description>,
    agreements: BTreeMap<Key, Agreement>,
    seeds: BTreeMap<Key, graph::Accepted>,
}
impl Aggregate for State {
    type Event = Event;
    fn apply(&mut self, event: &Event) {
        match event {
            Event::Seeded(seed) => {
                let request = seed.request();
                self.seeds
                    .insert((request.buyer.id, request.operation), *seed.clone());
            }
            Event::Cached {
                block,
                through,
                automatic,
                group,
                tracker,
                manifest,
            } => {
                if *automatic {
                    self.automatic.insert(block.hash, *through);
                    self.trackers.remove(&block.hash);
                    self.manifests.remove(&block.hash);
                    if let Some(root) = manifest {
                        self.manifests.insert(block.hash, *root);
                    }
                    if let Some(id) = tracker {
                        self.trackers.insert(block.hash, *id);
                    }
                    if let Some(group) = group {
                        let id = match group {
                            Membership::First(id, group) => {
                                self.descriptions.insert(*id, group.clone());
                                *id
                            }
                            Membership::Known(id) => *id,
                        };
                        self.groups.insert(block.hash, id);
                    } else {
                        self.groups.remove(&block.hash);
                    }
                }
                let previous = self.cache.get(&block.hash).map_or(0, |(_, end)| *end);
                self.cache
                    .insert(block.hash, (*block, previous.max(*through)));
            }
            Event::Evicted(hash) => {
                self.cache.remove(hash);
                self.automatic.remove(hash);
                self.trackers.remove(hash);
                self.manifests.remove(hash);
                self.groups.remove(hash);
            }
            Event::Accepted { quote, until } => {
                let r = &quote.body.retention;
                self.agreements.insert(
                    (r.customer, r.agreement),
                    Agreement {
                        quote: quote.clone(),
                        until: *until,
                        receipt: None,
                    },
                );
            }
            Event::Retained(receipt) => {
                let r = &receipt.body.inventory;
                self.agreements
                    .get_mut(&(r.customer, r.agreement))
                    .unwrap()
                    .receipt = Some(receipt.clone());
            }
        }
    }
}
impl State {
    fn available(&self, hash: Address, now: u64) -> Option<Block> {
        self.agreements
            .values()
            .filter(|a| a.receipt.is_some() && a.live(now))
            .find_map(|a| a.quote.body.retention.block(hash).ok())
            .or_else(|| {
                self.seeds
                    .values()
                    .filter(|a| a.through() > now)
                    .find_map(|a| a.block(hash))
            })
            .or_else(|| {
                self.cache
                    .get(&hash)
                    .filter(|(_, end)| *end > now)
                    .map(|(b, _)| *b)
            })
    }
    fn held(&self, now: u64) -> Result<BTreeMap<Address, u32>> {
        let mut held: BTreeMap<_, _> = self.seed_blocks(now).map(|b| (b.hash, b.bytes)).collect();
        for a in self.agreements.values().filter(|a| a.live(now)) {
            for b in &a.quote.body.retention.blocks {
                ensure!(
                    held.insert(b.hash, b.bytes).is_none_or(|n| n == b.bytes),
                    "inconsistent inventory"
                );
            }
        }
        for (b, end) in self.cache.values() {
            if *end > now {
                held.insert(b.hash, b.bytes);
            }
        }
        Ok(held)
    }
}

// Delivery retries contend only with the same buyer and order. Retention
// decisions never replay the entire provider's delivery history.
#[derive(Serialize, Deserialize)]
enum DeliveryEvent {
    Accepted(Signed<DeliveryQuote>),
    Dispatched(Signed<Dispatch>),
    Funded(Box<Funded>),
    Settled(Box<(Claim, Settlement)>),
}
#[derive(Default)]
struct Delivery {
    accepted: Option<Signed<DeliveryQuote>>,
    dispatch: Option<Signed<Dispatch>>,
    funded: Option<Box<Funded>>,
    settled: Option<Box<(Claim, Settlement)>>,
}
impl Aggregate for Delivery {
    type Event = DeliveryEvent;
    fn apply(&mut self, event: &Self::Event) {
        match event {
            DeliveryEvent::Accepted(q) => self.accepted = Some(q.clone()),
            DeliveryEvent::Dispatched(d) => self.dispatch = Some(d.clone()),
            DeliveryEvent::Funded(f) => self.funded = Some(f.clone()),
            DeliveryEvent::Settled(s) => self.settled = Some(s.clone()),
        }
    }
}

// A local cache entry carries no publication context. Each automatic
// acquisition may identify one tracker and one kind of membership.
enum Origin {
    Local,
    Fill {
        group: Option<Description>,
        tracker: Option<Id>,
    },
    Manifest {
        primary: Id,
        root: Address,
    },
}

/// Only include memberships designated at acquisition.
pub struct TrackedStock {
    pub offer: Address,
    pub retained: BTreeSet<Address>,
    pub live: BTreeMap<Address, u64>,
    pub groups: BTreeMap<Address, Group>,
    pub membership: BTreeMap<Address, Address>,
    pub segments: BTreeMap<Address, Segment>,
}

/// The host owns network access and policy. Neither call holds a journal
/// lock or receives the downstream buyer's identity or order.
pub trait Sourcing: Sync {
    fn track(&self, _hint: protocol::directory::TrackerHint) -> Result<()> {
        anyhow::bail!("tracker disclosure disabled")
    }
    fn segment(&self, _customer: Id, _segment: Segment, _now: u64) -> Result<()> {
        anyhow::bail!("resource descriptions disabled")
    }
    fn describe(&self, _customer: Id, _group: Group, _now: u64) -> Result<()> {
        anyhow::bail!("group descriptions disabled")
    }
    fn track_root(&self, _root: Address) -> Result<()> {
        anyhow::bail!("manifest tracking disabled")
    }
    fn lookup(&self, market: &Market<'_>, hash: Address, now: u64) -> Result<Block>;
    /// Install a verified holding through Market::acquired and return the current time.
    fn acquire(&self, market: &Market<'_>, block: Block, expires: u64) -> Result<u64>;
    fn allow_upload(&self, _bytes: usize, _now: u64) -> Result<()> {
        Ok(())
    }
}

/// A circuit carries one sequential block read at a time. Keep the verified
/// final fragment private to that circuit if the holding expires mid-read.
#[derive(Default)]
pub struct ActiveRead {
    tail: std::sync::Mutex<Option<(Key, Address, Vec<u8>)>>,
    stock: store::Snapshot<State>,
}

pub struct Sale<'a> {
    pub price: u64,
    pub seed_price: u64,
    pub max_term: u64,
    pub graph_file: &'a dyn Fn(&inventory::graph::Claim) -> Result<Settlement>,
    pub pins: Accounts,
    pub file: &'a dyn Fn(&Claim) -> Result<Settlement>,
}

pub struct Market<'a> {
    sale: Option<Sale<'a>>,
    host: &'a Wallet,
    capacity: u64,
    customer_limit: u64,
    automatic_limit: u64,
    events: Stream<State>,
    dir: PathBuf,
    sourcing: Option<&'a dyn Sourcing>,
    read: Option<&'a ActiveRead>,
}
impl<'a> Market<'a> {
    pub fn at(root: &Path, host: &'a Wallet, capacity: u64) -> Self {
        let dir = root.join(host.id().to_string()).join("market");
        Self {
            host,
            capacity,
            customer_limit: u64::MAX,
            automatic_limit: capacity,
            events: Stream::new(dir.join("events")),
            dir,
            sourcing: None,
            sale: None,
            read: None,
        }
    }
    pub fn with_sourcing(mut self, source: &'a dyn Sourcing) -> Self {
        self.sourcing = Some(source);
        self
    }
    pub fn with_sale(mut self, sale: Sale<'a>) -> Self {
        self.sale = Some(sale);
        self
    }
    pub fn with_read(mut self, read: &'a ActiveRead) -> Self {
        self.read = Some(read);
        self
    }
    fn stock(&self) -> Result<std::sync::Arc<State>> {
        if let Some(read) = self.read {
            self.events.snapshot(&read.stock)
        } else {
            Ok(std::sync::Arc::new(self.events.state()?))
        }
    }

    pub fn with_cache_limit(mut self, bytes: u64) -> Self {
        self.automatic_limit = bytes;
        self
    }

    /// Candidates still need a fresh inventory and integrity check at publication.
    pub fn automatic_candidates(&self, now: u64) -> Result<Vec<Address>> {
        let state = self.events.state()?;
        Ok(state
            .automatic
            .into_iter()
            .filter_map(|(hash, end)| {
                (end > now
                    && !state.trackers.contains_key(&hash)
                    && !state.groups.contains_key(&hash))
                .then_some(hash)
            })
            .collect())
    }

    /// A description cannot cause publication. Only a successful, eligible
    /// acquisition associates a position with this group in the journal.
    pub fn group_inventory(
        &self,
        width: u8,
        now: u64,
    ) -> Result<BTreeMap<Address, (Coverage, u64)>> {
        let state = self.events.state()?;
        let mut live = BTreeMap::new();
        let mut groups = BTreeMap::new();
        for (&hash, id) in &state.groups {
            let group = state
                .descriptions
                .get(id)
                .context("missing group description")?;
            let Description::Group(group) = group else {
                continue;
            };
            let end = state.automatic[&hash];
            if !state.trackers.contains_key(&hash)
                && group.width == width
                && end > now
                && self.check(state.cache[&hash].0).is_ok()
            {
                live.insert(hash, (group.id, end));
                groups.insert(group.id, group);
            }
        }
        let offer = self.terms(now)?.offer;
        let mut values = BTreeMap::new();
        for (id, group) in groups {
            let mut expires = u64::MAX;
            let coverage = Coverage::new(group, offer, |hash| {
                if let Some(&(key, end)) = live.get(&hash)
                    && key == id
                {
                    expires = expires.min(end);
                    return true;
                }
                false
            })?;
            values.insert(id, (coverage, expires));
        }
        Ok(values)
    }
    /// A longer, independent retention agreement cannot extend permission to advertise.
    pub fn publication(&self, hash: Address, now: u64) -> Result<(Availability, Option<u64>)> {
        let state = self.events.state()?;
        self.check(state.available(hash, now).context("block unavailable")?)?;
        Ok((
            Availability {
                provider: self.host.id(),
                hash,
                offer: self.terms(now)?.offer,
            },
            state.automatic.get(&hash).copied().filter(|end| {
                *end > now
                    && !state.trackers.contains_key(&hash)
                    && !state.groups.contains_key(&hash)
            }),
        ))
    }
    pub(crate) fn with_limit(mut self, limit: u64) -> Self {
        self.customer_limit = limit;
        self
    }
    pub fn local_block(&self, hash: Address, now: u64) -> Result<Vec<u8>> {
        let b = self
            .events
            .state()?
            .available(hash, now)
            .context("block unavailable")?;
        self.check(b)
    }
    pub fn dispatched_bytes(&self) -> Result<u64> {
        let orders = self.dir.join("orders");
        if !orders.try_exists()? {
            return Ok(0);
        }
        let mut total = 0u64;
        for row in fs::read_dir(orders)? {
            if let Some(d) = Stream::<Delivery>::new(row?.path()).state()?.dispatch {
                total = total
                    .checked_add(u64::from(d.body.block.bytes))
                    .context("dispatch total overflow")?;
            }
        }
        Ok(total)
    }
    pub fn listing(&self, hash: Address, now: u64) -> Result<Availability> {
        Ok(self.publication(hash, now)?.0)
    }
    fn terms(&self, now: u64) -> Result<Terms> {
        Ok(Terms {
            offer: Address::of(&serde_json::to_vec(&(
                "archive/local/1",
                self.host.credential(),
                self.capacity,
            ))?),
            payout: self.host.credential(),
            price: 0,
            expires: now.checked_add(QUOTE_SECONDS).context("invalid clock")?,
        })
    }
    fn blob(&self, hash: Address) -> PathBuf {
        self.dir.join("blocks").join(hash.to_string())
    }
    fn stage(&self, key: Key) -> PathBuf {
        self.dir
            .join("staging")
            .join(format!("{}-{}", key.0, key.1))
    }
    fn check(&self, block: Block) -> Result<Vec<u8>> {
        use std::io::Read;
        let mut data = Vec::new();
        fs::File::open(self.blob(block.hash))
            .with_context(|| format!("missing block {}", block.hash))?
            .take(u64::from(block.bytes) + 1)
            .read_to_end(&mut data)?;
        ensure!(Block::of(&data)? == block, "corrupt block {}", block.hash);
        Ok(data)
    }
    fn collect(&self, s: &State, now: u64) -> Result<()> {
        let live = s
            .held(now)?
            .keys()
            .map(ToString::to_string)
            .collect::<BTreeSet<_>>();
        let blobs = self.dir.join("blocks");
        fs::create_dir_all(&blobs)?;
        for entry in fs::read_dir(blobs)? {
            let entry = entry?;
            if !live.contains(entry.file_name().to_str().context("invalid block name")?) {
                fs::remove_file(entry.path())?;
            }
        }
        for (&key, a) in &s.agreements {
            let path = self.stage(key);
            if (!a.live(now) || a.receipt.is_some()) && path.try_exists()? {
                fs::remove_dir_all(path)?;
            }
        }
        Ok(())
    }
    fn check_capacity(&self, state: &State, block: Block, now: u64, automatic: bool) -> Result<()> {
        if automatic {
            let used: u64 = state
                .automatic
                .iter()
                .filter(|(hash, end)| **hash != block.hash && **end > now)
                .map(|(hash, _)| u64::from(state.cache[hash].0.bytes))
                .sum();
            ensure!(
                u64::from(block.bytes) <= self.automatic_limit.saturating_sub(used),
                "automatic storage quota exceeded"
            );
        }
        let mut physical = state.held(now)?;
        ensure!(
            physical
                .insert(block.hash, block.bytes)
                .is_none_or(|n| n == block.bytes),
            "conflicting size"
        );
        ensure!(
            physical.values().map(|&n| u64::from(n)).sum::<u64>() <= self.capacity,
            "cache full, evict a holding first"
        );
        Ok(())
    }
    /// Operator inventory is optional and carries no storage promise.
    pub fn cache(&self, hash: Address, bytes: &[u8], through: u64, now: u64) -> Result<()> {
        self.install(hash, bytes, through, now, Origin::Local)
    }
    pub fn acquired(
        &self,
        hash: Address,
        bytes: &[u8],
        through: u64,
        now: u64,
        group: Option<Group>,
    ) -> Result<()> {
        if let Some(g) = &group {
            g.check()?;
            ensure!(g.hashes.contains(&hash), "block outside group");
        }
        self.install(
            hash,
            bytes,
            through,
            now,
            Origin::Fill {
                group: group.map(Description::Group),
                tracker: None,
            },
        )
    }

    /// Only a fill can attach a tracking context. A hit through another
    /// primary never retags the holding, even when it extends a local read.
    pub fn acquired_for(
        &self,
        hash: Address,
        bytes: &[u8],
        through: u64,
        now: u64,
        group: Option<Description>,
        primary: Id,
    ) -> Result<()> {
        ensure!(
            group.as_ref().is_none_or(|g| g.hashes().contains(&hash)),
            "block outside description"
        );
        self.install(
            hash,
            bytes,
            through,
            now,
            Origin::Fill {
                group,
                tracker: Some(primary),
            },
        )
    }

    /// Read and verify each candidate once against one inventory snapshot.
    /// Provisioned addresses need a live retention agreement.
    pub fn tracked_stock(
        &self,
        primary: Id,
        provisioned: &BTreeSet<Address>,
        now: u64,
    ) -> Result<TrackedStock> {
        let state = self.events.state()?;
        let mut stock = TrackedStock {
            retained: BTreeSet::new(),
            offer: self.terms(now)?.offer,
            live: BTreeMap::new(),
            groups: BTreeMap::new(),
            membership: BTreeMap::new(),
            segments: BTreeMap::new(),
        };
        for agreement in state
            .agreements
            .values()
            .filter(|a| a.receipt.is_some() && a.live(now))
        {
            let retention = &agreement.quote.body.retention;
            for block in &retention.blocks {
                if provisioned.contains(&block.hash) && self.check(*block).is_ok() {
                    stock.retained.insert(block.hash);
                    let until = stock.live.entry(block.hash).or_default();
                    *until = (*until).max(retention.through);
                }
            }
        }
        for (&hash, &context) in &state.trackers {
            let end = state.automatic[&hash];
            if !state.manifests.contains_key(&hash)
                && context == primary
                && end > now
                && self.check(state.cache[&hash].0).is_ok()
            {
                stock.live.insert(hash, end);
                if let Some(id) = state.groups.get(&hash) {
                    stock.membership.insert(hash, *id);
                    match &state.descriptions[id] {
                        Description::Group(g) => {
                            stock.groups.entry(*id).or_insert_with(|| g.clone());
                        }
                        Description::Resource(s) => {
                            stock.segments.entry(*id).or_insert_with(|| s.clone());
                        }
                    }
                }
            }
        }
        Ok(stock)
    }
    pub fn acquired_manifest(
        &self,
        hash: Address,
        bytes: &[u8],
        through: u64,
        now: u64,
        primary: Id,
        root: Address,
    ) -> Result<()> {
        self.install(
            hash,
            bytes,
            through,
            now,
            Origin::Manifest { primary, root },
        )
    }
    fn install(
        &self,
        hash: Address,
        bytes: &[u8],
        through: u64,
        now: u64,
        origin: Origin,
    ) -> Result<()> {
        let (automatic, group, tracker, manifest) = match origin {
            Origin::Local => (false, None, None, None),
            Origin::Fill { group, tracker } => (true, group, tracker, None),
            Origin::Manifest { primary, root } => (true, None, Some(primary), Some(root)),
        };
        let block = Block::of(bytes)?;
        ensure!(
            block.hash == hash && through > now,
            "invalid cache selection"
        );
        self.events.decide(|s, _| {
            self.check_capacity(s, block, now, automatic)?;
            self.collect(s, now)?;
            install_or_compare(&self.blob(hash), bytes)?;
            let needed = if automatic {
                s.automatic.get(&hash).is_none_or(|end| *end < through)
            } else {
                s.cache.get(&hash).is_none_or(|(_, end)| *end < through)
            };
            Ok((
                needed.then_some(Event::Cached {
                    block,
                    through,
                    automatic,
                    tracker,
                    manifest,
                    group: group
                        .map(|g| -> Result<_> {
                            let id = g.reference()?;
                            Ok(if s.descriptions.contains_key(&id) {
                                Membership::Known(id)
                            } else {
                                Membership::First(id, g)
                            })
                        })
                        .transpose()?,
                }),
                (),
            ))
        })
    }
    pub fn evict(&self, hash: Address, now: u64) -> Result<()> {
        self.events.decide(|s, _| {
            Ok((
                s.cache.contains_key(&hash).then_some(Event::Evicted(hash)),
                (),
            ))
        })?;
        self.reclaim(now)
    }
    pub fn available_until(&self, hash: Address) -> Result<u64> {
        let s = self.events.state()?;
        Ok(s.agreements
            .values()
            .filter(|a| a.receipt.is_some() && a.quote.body.retention.block(hash).is_ok())
            .map(|a| a.quote.body.retention.through)
            .chain([s.seed_end(hash)])
            .chain(s.cache.get(&hash).map(|(_, end)| *end))
            .max()
            .unwrap_or(0))
    }
    pub fn reclaim(&self, now: u64) -> Result<()> {
        self.events.decide(|s, _| {
            self.collect(s, now)?;
            Ok((None, ()))
        })
    }
    fn accept(&self, actor: Id, quote: Signed<StorageQuote>, now: u64) -> Result<Reply> {
        quote.verify(self.host.credential())?;
        let r = &quote.body.retention;
        r.bytes()?;
        ensure!(
            actor == r.customer && r.through > now && quote.body.terms.price == 0,
            "invalid storage quote"
        );
        self.events.decide(|s, _| {
            let previous = s.agreements.get(&(actor, r.agreement));
            if let Some(a) = previous {
                ensure!(a.quote.body.retention == *r, "agreement conflict");
                if let Some(receipt) = &a.receipt {
                    return Ok((None, Reply::Inventory(receipt.clone())));
                }
            }
            let retry = previous.is_some_and(|a| a.live(now));
            if retry {
                ensure!(previous.unwrap().quote == quote, "conflicting quote");
            } else {
                ensure!(
                    quote.body.terms.expires > now
                        && quote.body.terms.offer == self.terms(now)?.offer,
                    "expired or changed terms"
                );
                let committed = s.committed(actor, now)?;
                ensure!(
                    r.bytes()? <= self.customer_limit.saturating_sub(committed),
                    "retention capacity exceeded"
                );
                let mut held = s.held(now)?;
                for b in &r.blocks {
                    ensure!(
                        held.insert(b.hash, b.bytes).is_none_or(|n| n == b.bytes),
                        "conflicting size"
                    );
                }
                ensure!(
                    held.values().map(|&n| u64::from(n)).sum::<u64>() <= self.capacity,
                    "insufficient storage"
                );
                self.collect(s, now)?;
            }
            let missing = r
                .blocks
                .iter()
                .filter(|b| self.check(**b).is_err())
                .map(|b| b.hash)
                .collect();
            let until = r.through.min(now.saturating_add(STAGE_SECONDS));
            Ok((
                (!retry).then_some(Event::Accepted {
                    quote: quote.clone(),
                    until,
                }),
                Reply::Staging { missing },
            ))
        })
    }
    fn put(&self, key: Key, hash: Address, offset: u32, bytes: Vec<u8>, now: u64) -> Result<Reply> {
        let scratch = store::Snapshot::default();
        self.events
            .stage(self.read.map_or(&scratch, |r| &r.stock), |s| {
                let a = s.agreements.get(&key).context("unknown agreement")?;
                ensure!(a.live(now), "expired agreement");
                let block = a.quote.body.retention.block(hash)?;
                ensure!(block.part(offset)? == bytes.len(), "wrong upload length");
                if self.blob(hash).try_exists()? {
                    let data = self.check(block)?;
                    ensure!(
                        data[offset as usize..][..bytes.len()] == bytes,
                        "conflicting upload"
                    );
                    return Ok(Reply::Stored);
                }
                ensure!(a.receipt.is_none(), "committed block missing");
                let stage = self.stage(key).join(hash.to_string());
                fs::create_dir_all(&stage)?;
                install_or_compare(&stage.join(offset.to_string()), &bytes)?;
                let mut data = Vec::new();
                for start in (0..block.bytes).step_by(PART) {
                    let path = stage.join(start.to_string());
                    if !path.try_exists()? {
                        return Ok(Reply::Stored);
                    }
                    data.extend(fs::read(path)?);
                }
                if Block::of(&data)? != block {
                    fs::remove_dir_all(stage)?;
                    anyhow::bail!("incorrect uploaded hash")
                }
                install_or_compare(&self.blob(hash), &data)?;
                fs::remove_dir_all(stage)?;
                Ok(Reply::Stored)
            })
    }
    fn finish(&self, key: Key, now: u64) -> Result<Reply> {
        self.events.decide(|s, _| {
            let a = s.agreements.get(&key).context("unknown agreement")?;
            if let Some(receipt) = &a.receipt {
                return Ok((None, Reply::Inventory(receipt.clone())));
            }
            ensure!(a.live(now), "staging expired");
            let inventory = a.quote.body.retention.clone();
            for block in &inventory.blocks {
                self.check(*block)?;
            }
            let receipt = self.host.sign(Receipt {
                quote: a.quote.reference()?,
                bytes: inventory.bytes()?,
                inventory,
            })?;
            Ok((
                Some(Event::Retained(receipt.clone())),
                Reply::Inventory(receipt),
            ))
        })
    }
    fn delivery_terms(&self, now: u64) -> Result<Terms> {
        let mut terms = self.terms(now)?;
        if let Some(sale) = &self.sale {
            terms.price = sale.price;
        }
        Ok(terms)
    }

    fn settle(&self, claim: Claim) -> Result<Reply> {
        let sale = self.sale.as_ref().context("paid delivery disabled")?;
        let d = &claim.dispatch;
        d.verify(self.host.credential())?;
        claim.instruction(sale.pins)?;
        let dir = self
            .dir
            .join("orders")
            .join(format!("{}-{}", d.body.buyer, d.body.order));
        let stream = Stream::<Delivery>::new(dir);
        let state = stream.state()?;
        ensure!(
            state.dispatch.as_ref() == Some(d) && state.funded.as_deref() == Some(&claim.funded),
            "unknown sale"
        );
        if let Some(previous) = state.settled {
            ensure!(previous.0 == claim, "conflicting claim");
            previous.1.check(sale.pins, &claim)?;
            return Ok(Reply::Settled(Box::new(previous.1)));
        }
        let result = (sale.file)(&claim)?;
        result.check(sale.pins, &claim)?;
        stream.decide(|s, _| {
            let pair = Box::new((claim, result.clone()));
            ensure!(
                s.settled.as_ref().is_none_or(|v| v == &pair),
                "conflicting posting"
            );
            Ok((
                s.settled.is_none().then_some(DeliveryEvent::Settled(pair)),
                Reply::Settled(Box::new(result)),
            ))
        })
    }

    fn fetch(
        &self,
        actor: Id,
        order: Id,
        quote: Signed<DeliveryQuote>,
        offset: u32,
        now: u64,
    ) -> Result<Reply> {
        quote.verify(self.host.credential())?;
        let block = quote.body.block;
        let terms = &quote.body.terms;
        ensure!(
            terms.price == self.delivery_terms(now)?.price
                && terms.payout == self.host.credential()
                && terms.expires > now
                && terms.offer == self.terms(now)?.offer,
            "invalid delivery terms"
        );
        let len = block.part(offset)?;
        let reference = quote.reference()?;
        let order_dir = self.dir.join("orders").join(format!("{actor}-{order}"));
        let stream = Stream::<Delivery>::new(order_dir);
        let mut served = now;
        if quote.body.supply == Supply::OnDemand && offset == 0 {
            // Bind this order before any external side effect. A replay of
            // an already dispatched order must never buy a second copy.
            let acquire = stream.decide(|s, _| {
                if let Some(d) = &s.dispatch {
                    ensure!(d.body.quote == reference, "order conflict");
                    return Ok((None, false));
                }
                if let Some(q) = &s.accepted {
                    ensure!(q == &quote, "order conflict");
                    return Ok((None, true));
                }
                ensure!(self.sourcing.is_some(), "acquisition disabled");
                Ok((Some(DeliveryEvent::Accepted(quote.clone())), true))
            })?;
            if acquire && self.stock()?.available(block.hash, now).is_none() {
                served = self.sourcing.context("acquisition disabled")?.acquire(
                    self,
                    block,
                    terms.expires,
                )?;
                ensure!(
                    served < terms.expires,
                    "delivery quote expired during acquisition"
                );
            }
        }
        let mut tail = None;
        let pinned = self.read.and_then(|read| {
            let guard = read.tail.lock().unwrap();
            guard
                .as_ref()
                .filter(|(key, q, _)| {
                    offset as usize == PART && *key == (actor, order) && *q == reference
                })
                .map(|(_, _, bytes)| bytes.clone())
        });
        let bytes = if let Some(bytes) = pinned {
            bytes
        } else {
            ensure!(
                self.stock()?.available(block.hash, served) == Some(block),
                "block unavailable"
            );
            let mut data = self.check(block)?;
            if offset == 0 && data.len() > PART && self.read.is_some() {
                tail = Some(((actor, order), reference, data.split_off(PART)));
            }
            data[offset as usize..][..len].to_vec()
        };
        if let Some(policy) = self.sourcing {
            policy.allow_upload(len, served)?;
        }
        let reply = stream.decide(|s, _| {
            ensure!(
                s.accepted.as_ref().is_none_or(|q| q == &quote),
                "order conflict"
            );
            let previous = s.dispatch.as_ref();
            let dispatch = if let Some(d) = previous {
                ensure!(d.body.quote == reference, "order conflict");
                d.clone()
            } else {
                ensure!(offset == 0, "start at first part");
                self.host.sign(Dispatch {
                    buyer: actor,
                    order,
                    quote: reference,
                    block,
                    served,
                })?
            };
            Ok((
                previous
                    .is_none()
                    .then(|| DeliveryEvent::Dispatched(dispatch.clone())),
                Reply::Part {
                    dispatch,
                    offset,
                    bytes,
                },
            ))
        })?;
        if offset == 0
            && let Some(read) = self.read
        {
            *read.tail.lock().unwrap() = tail;
        }
        Ok(reply)
    }
    pub fn handle(&self, caller: &Caller, request: Request, now: u64) -> Result<Reply> {
        ensure!(
            caller.profile() == protocol::profiles::ARCHIVE,
            "wrong market profile"
        );
        let pattern = match &request {
            Request::GraphQuoteV1(_)
            | Request::StorageQuote(_)
            | Request::StockQuote(_)
            | Request::DeliveryQuote(_)
            | Request::ManifestV1(_)
            | Request::CoverageV1(_)
            | Request::RangeV1(_)
            | Request::Have(_)
            | Request::Status(_) => Pattern::Query,
            _ => Pattern::Command,
        };
        let actor = caller.for_service(self.host.credential(), pattern)?;
        match request {
            Request::GraphQuoteV1(request) => self.graph_quote(actor, request, now),
            Request::GraphAcceptV1(funded) => self.graph_accept(actor, *funded, now),
            Request::GraphPartV1 {
                operation,
                hash,
                offset,
            } => self.graph_part(actor, operation, hash, offset, now),
            Request::GraphSettleV1(claim) => self.graph_settle(actor, *claim),
            Request::FundedFetch { funded, offset } => {
                let sale = self.sale.as_ref().context("paid delivery disabled")?;
                let order = funded.check(sale.pins, actor, self.host.credential())?;
                let quote = funded.request.body.quote.0.clone();
                ensure!(
                    quote.body.terms.price == sale.price && quote.body.terms.expires > now,
                    "invalid paid quote"
                );
                let dir = self
                    .dir
                    .join("orders")
                    .join(format!("{}-{order}", actor.id));
                Stream::<Delivery>::new(dir).decide(|s, _| {
                    ensure!(
                        s.funded.as_ref().is_none_or(|f| f == &funded),
                        "changed funding"
                    );
                    ensure!(
                        s.funded.is_some() || (s.dispatch.is_none() && offset == 0),
                        "unknown order"
                    );
                    Ok((
                        s.funded.is_none().then_some(DeliveryEvent::Funded(funded)),
                        (),
                    ))
                })?;
                self.fetch(actor.id, order, quote, offset, now)
            }
            Request::Settle(claim) => {
                ensure!(actor == claim.funded.request.issuer, "wrong buyer");
                self.settle(*claim)
            }
            _ => self.execute(actor.id, request, now),
        }
    }
    fn execute(&self, actor: Id, request: Request, now: u64) -> Result<Reply> {
        match request {
            Request::DescribeResourceV1(segment) => {
                let reference = segment.reference()?;
                self.sourcing
                    .context("resource descriptions disabled")?
                    .segment(actor, segment, now)?;
                Ok(Reply::Described(reference))
            }
            Request::TrackRootV1(root) => {
                self.sourcing
                    .context("manifest tracking disabled")?
                    .track_root(root)?;
                Ok(Reply::TrackingRootV1(root))
            }
            Request::TrackV1(hint) => {
                let primary = hint.primary;
                self.sourcing.context("tracking disabled")?.track(*hint)?;
                Ok(Reply::TrackingV1(primary))
            }
            Request::Describe(group) => {
                group.check()?;
                let id = group.id;
                self.sourcing
                    .context("group descriptions disabled")?
                    .describe(actor, group, now)?;
                Ok(Reply::Described(id))
            }
            Request::StorageQuote(retention) => {
                if self.sale.as_ref().is_some_and(|s| s.seed_price > 0) {
                    ensure!(
                        retention.through <= now.saturating_add(STAGE_SECONDS),
                        "use a paid seed for longer retention"
                    );
                }
                ensure!(
                    retention.customer == actor
                        && retention.through > now
                        && retention.bytes()? <= self.capacity.min(self.customer_limit),
                    "invalid storage request"
                );
                Ok(Reply::StorageQuote(self.host.sign(StorageQuote {
                    retention,
                    terms: self.terms(now)?,
                })?))
            }
            Request::Accept(q) => self.accept(actor, q, now),
            Request::Put {
                agreement,
                hash,
                offset,
                bytes,
            } => self.put((actor, agreement), hash, offset, bytes, now),
            Request::Finish(id) => self.finish((actor, id), now),
            Request::Status(id) => Ok(match self.stock()?.agreements.get(&(actor, id)) {
                Some(a) if a.receipt.is_some() => Reply::Inventory(a.receipt.clone().unwrap()),
                Some(a) if a.live(now) => Reply::StorageQuote(a.quote.clone()),
                _ => Reply::Absent,
            }),
            Request::CoverageV1(path) => Ok(self
                .manifest_stock(&path, now)?
                .map_or(Reply::Absent, Reply::CoverageV1)),
            Request::RangeV1(range) => Ok(self
                .range_stock(range, now)?
                .map_or(Reply::Absent, Reply::RangeV1)),
            Request::Have(hash) => Ok(match self.stock()?.available(hash, now) {
                Some(b) => {
                    self.check(b)?;
                    Reply::Present(b)
                }
                None => Reply::Absent,
            }),
            Request::DeliveryQuote(hash)
            | Request::StockQuote(hash)
            | Request::ManifestV1(hash) => {
                let state = self.stock()?;
                let (block, supply) = if let Some(block) = state.available(hash, now) {
                    let bytes = self.check(block)?;
                    if matches!(request, Request::ManifestV1(_)) {
                        inventory::merkle::Node::decode(hash, &bytes)?;
                    }
                    (block, Supply::Stock)
                } else {
                    ensure!(
                        matches!(request, Request::DeliveryQuote(_)),
                        "block unavailable"
                    );
                    let block = self
                        .sourcing
                        .context("block unavailable")?
                        .lookup(self, hash, now)?;
                    block.check()?;
                    ensure!(block.hash == hash, "wrong source block");
                    self.check_capacity(&state, block, now, true)?;
                    (block, Supply::OnDemand)
                };
                Ok(Reply::DeliveryQuote(self.host.sign(DeliveryQuote {
                    block,
                    supply,
                    terms: self.delivery_terms(now)?,
                })?))
            }
            Request::GraphQuoteV1(_)
            | Request::GraphAcceptV1(_)
            | Request::GraphPartV1 { .. }
            | Request::GraphSettleV1(_)
            | Request::FundedFetch { .. }
            | Request::Settle(_) => {
                anyhow::bail!("requires authenticated payer")
            }
            Request::Fetch {
                order,
                quote,
                offset,
            } => {
                ensure!(quote.body.terms.price == 0, "funding required");
                self.fetch(actor, order, quote, offset, now)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) struct Home(pub(super) PathBuf);
    impl Home {
        pub(super) fn new() -> Result<Self> {
            let path = std::env::temp_dir().join(format!("market-{}", Id::new()?));
            fs::create_dir(&path)?;
            Ok(Self(path))
        }
    }
    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn begin(m: &Market<'_>, r: &Retention, now: u64) -> Result<Vec<Address>> {
        let Reply::StorageQuote(q) =
            m.execute(r.customer, Request::StorageQuote(r.clone()), now)?
        else {
            unreachable!()
        };
        let Reply::Staging { missing } = m.accept(r.customer, q, now)? else {
            unreachable!()
        };
        Ok(missing)
    }

    #[test]
    fn coverage_expires_with_its_first_holding_and_excludes_manual_stock() -> Result<()> {
        let home = Home::new()?;
        let wallet = Wallet::new()?;
        let m = Market::at(&home.0, &wallet, 1024);
        let [a, b, c] = [b"a", b"b", b"c"].map(|bytes| Address::of(bytes));
        let group = Group::new(64, &[a, b, c, b])?;
        m.cache(c, b"c", 99, 1)?;
        m.acquired(a, b"a", 10, 2, Some(group.clone()))?;
        m.acquired(b, b"b", 8, 3, Some(group.clone()))?;
        m.cache(b, b"b", 20, 4)?;
        assert!(m.automatic_candidates(4)?.is_empty());
        let inventory = m.group_inventory(64, 4)?;
        let (coverage, end) = &inventory[&group.id];
        assert_eq!(coverage.mask, [11, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(*end, 8);
        let inventory = m.group_inventory(64, 8)?;
        assert_eq!(inventory[&group.id].0.mask[0], 1);
        assert_eq!(inventory[&group.id].1, 10);
        assert!(m.group_inventory(32, 4)?.is_empty());
        assert!(m.local_block(b, 8).is_ok());
        fs::write(m.blob(a), b"bad")?;
        assert!(m.group_inventory(64, 8)?.is_empty());
        Ok(())
    }

    #[test]
    fn automatic_quota_and_expiry_do_not_interrupt_an_active_read() -> Result<()> {
        let home = Home::new()?;
        let wallet = Wallet::new()?;
        let actor = Id::new()?;
        let order = Id::new()?;
        let active = ActiveRead::default();
        let m = Market::at(&home.0, &wallet, 2 * BLOCK_LIMIT as u64)
            .with_cache_limit(BLOCK_LIMIT as u64)
            .with_read(&active);
        let data = vec![77; BLOCK_LIMIT];
        let hash = Address::of(&data);
        let extra = Address::of(b"another block");
        m.acquired(hash, &data, 12, 10, None)?;
        assert!(m.acquired(extra, b"another block", 15, 10, None).is_err());
        m.cache(extra, b"another block", 15, 10)?;
        assert_eq!(m.automatic_candidates(10)?, [hash]);
        assert_eq!(m.publication(extra, 10)?.1, None);
        let Reply::DeliveryQuote(q) = m.execute(actor, Request::StockQuote(hash), 10)? else {
            unreachable!()
        };
        m.fetch(actor, order, q.clone(), 0, 11)?;
        m.reclaim(12)?;
        assert!(m.automatic_candidates(12)?.is_empty());
        assert!(m.listing(hash, 12).is_err());
        assert!(
            m.fetch(actor, Id::new()?, q.clone(), PART as u32, 12)
                .is_err()
        );
        assert!(
            m.fetch(Id::new()?, order, q.clone(), PART as u32, 12)
                .is_err()
        );
        let Reply::Part { bytes, .. } = m.fetch(actor, order, q, PART as u32, 12)? else {
            unreachable!()
        };
        assert_eq!(bytes, data[PART..]);
        Ok(())
    }

    #[test]
    fn only_first_part_of_an_accepted_demand_order_can_source_stock() -> Result<()> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Source(AtomicUsize);
        impl Sourcing for Source {
            fn lookup(&self, _: &Market<'_>, _: Address, _: u64) -> Result<Block> {
                Block::of(&vec![1; BLOCK_LIMIT])
            }
            fn acquire(&self, m: &Market<'_>, b: Block, _: u64) -> Result<u64> {
                let attempt = self.0.fetch_add(1, Ordering::SeqCst);
                let bytes = vec![if attempt == 0 { 2 } else { 1 }; BLOCK_LIMIT];
                m.cache(b.hash, &bytes, 300, 20)?;
                Ok(20)
            }
        }
        let home = Home::new()?;
        let wallet = Wallet::new()?;
        let source = Source(AtomicUsize::default());
        let m = Market::at(&home.0, &wallet, BLOCK_LIMIT as u64).with_sourcing(&source);
        let hash = Address::of(&vec![1; BLOCK_LIMIT]);
        let actor = Id::new()?;
        let order = Id::new()?;
        let Reply::DeliveryQuote(q) = m.execute(actor, Request::DeliveryQuote(hash), 10)? else {
            unreachable!()
        };
        assert!(m.fetch(actor, order, q.clone(), PART as u32, 10).is_err());
        assert!(
            m.fetch(actor, order, q.clone(), 0, q.body.terms.expires)
                .is_err()
        );
        assert_eq!(source.0.load(Ordering::SeqCst), 0);
        assert!(m.fetch(actor, order, q.clone(), 0, 11).is_err());
        assert!(matches!(
            m.execute(actor, Request::Have(hash), 12)?,
            Reply::Absent
        ));
        assert_eq!(m.dispatched_bytes()?, 0);
        let Reply::DeliveryQuote(other) = m.execute(actor, Request::DeliveryQuote(hash), 12)?
        else {
            unreachable!()
        };
        assert!(m.fetch(actor, order, other, 0, 12).is_err());
        assert_eq!(source.0.load(Ordering::SeqCst), 1);
        m.fetch(actor, order, q.clone(), 0, 13)?;
        let Reply::DeliveryQuote(stock) = m.execute(actor, Request::StockQuote(hash), 21)? else {
            unreachable!()
        };
        m.evict(hash, 22)?;
        assert!(m.fetch(actor, Id::new()?, stock, 0, 22).is_err());
        assert!(m.fetch(actor, order, q, 0, 22).is_err());
        assert_eq!(source.0.load(Ordering::SeqCst), 2);
        Ok(())
    }

    #[test]
    fn incomplete_or_corrupt_upload_cannot_authorize_delivery() -> Result<()> {
        let home = Home::new()?;
        let wallet = Wallet::new()?;
        let m = Market::at(&home.0, &wallet, BLOCK_LIMIT as u64);
        let actor = Id::new()?;
        let id = Id::new()?;
        let data = vec![255; BLOCK_LIMIT];
        let block = Block::of(&data)?;
        let hash = block.hash;
        let r = Retention {
            customer: actor,
            agreement: id,
            through: 10000,
            blocks: vec![block],
        };
        assert_eq!(begin(&m, &r, 10)?, [hash]);
        assert!(
            begin(
                &m,
                &Retention {
                    through: 10001,
                    ..r.clone()
                },
                10
            )
            .is_err()
        );
        let key = (actor, id);
        assert!(m.put(key, hash, 1, vec![0; PART], 11).is_err());
        m.put(key, hash, 0, vec![0; PART], 11)?;
        assert!(m.finish(key, 11).is_err());
        assert!(m.put(key, hash, PART as u32, vec![1; PART], 11).is_err());
        assert!(m.execute(actor, Request::DeliveryQuote(hash), 11).is_err());
        for pos in [0, 0, PART] {
            m.put(key, hash, pos as u32, vec![255; PART], 12)?;
        }
        assert!(m.execute(actor, Request::DeliveryQuote(hash), 12).is_err());
        assert!(m.finish((Id::new()?, id), 12).is_err());
        let Reply::Inventory(first) = m.finish(key, 12)? else {
            unreachable!()
        };
        let reopened = Market::at(&home.0, &wallet, BLOCK_LIMIT as u64);
        let Reply::Inventory(again) = reopened.finish(key, 13)? else {
            unreachable!()
        };
        assert_eq!(first, again);
        Receipt::check(&first, wallet.credential(), &r)?;
        let buyer = Id::new()?;
        let order = Id::new()?;
        let Reply::DeliveryQuote(q) = reopened.execute(buyer, Request::DeliveryQuote(hash), 13)?
        else {
            unreachable!()
        };
        assert!(m.fetch(buyer, order, q.clone(), PART as u32, 13).is_err());
        let Reply::Part { dispatch, .. } = m.fetch(buyer, order, q.clone(), 0, 13)? else {
            unreachable!()
        };
        let Reply::Part {
            dispatch: retry, ..
        } = reopened.fetch(buyer, order, q.clone(), 0, 14)?
        else {
            unreachable!()
        };
        assert_eq!(retry, dispatch);
        assert!(
            m.fetch(buyer, order, q.clone(), 0, q.body.terms.expires)
                .is_err()
        );
        assert_eq!(reopened.dispatched_bytes()?, data.len() as u64);
        Ok(())
    }

    #[test]
    fn reclaim_discards_abandoned_staging_but_preserves_overlapping_terms() -> Result<()> {
        let home = Home::new()?;
        let wallet = Wallet::new()?;
        let m = Market::at(&home.0, &wallet, 4096);
        let data = vec![7; 4096];
        let b = Block::of(&data)?;
        let r = Retention {
            agreement: Id::new()?,
            customer: Id::new()?,
            through: 9000,
            blocks: vec![b],
        };
        let k = (r.customer, r.agreement);
        begin(&m, &r, 10)?;
        m.put(k, b.hash, 0, data.clone(), 10)?;
        let extra = Retention {
            agreement: Id::new()?,
            blocks: vec![Block::of(&[8; 4096])?],
            ..r.clone()
        };
        assert!(begin(&m, &extra, 11).is_err());
        m.reclaim(3610)?;
        assert!(!m.blob(b.hash).exists());
        assert!(m.finish(k, 3610).is_err());
        begin(&m, &r, 3611)?;
        m.put(k, b.hash, 0, data, 3611)?;
        m.finish(k, 3611)?;
        let other = Retention {
            customer: Id::new()?,
            through: 9300,
            ..r
        };
        assert!(begin(&m, &other, 3612)?.is_empty());
        m.finish((other.customer, other.agreement), 3612)?;
        m.reclaim(9000)?;
        assert!(m.blob(b.hash).exists());
        m.reclaim(9300)?;
        assert!(!m.blob(b.hash).exists());
        Ok(())
    }
}
