//! Acquisition runs as the Archive, outside both market and purchase journal locks.
use crate::discovery::{self, Discovery};
use crate::groups::{Admissions, Session};
use anyhow::{Context, Result, ensure};
use archive::market::Sourcing;
use client::Authority;
use crypto::{Address, Id, Signed, Wallet};
use market::paid::{Account, Accounts, Claim, Order, Settlement};
use market::{Block, DeliveryQuote, Dispatch, Supply};
use protocol::profiles::ARCHIVE;
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fs::{self, File},
    path::{Path, PathBuf},
    sync::{Condvar, Mutex},
    time::{Duration, Instant},
};
use store::{Aggregate, Stream};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    upstreams: Vec<String>,
    #[serde(default)]
    trackers: Vec<discovery::Route>,
    #[serde(default)]
    lookup: Vec<String>,
    #[serde(default)]
    publish: Vec<String>,
    #[serde(default)]
    cache_bytes: Option<u64>,
    #[serde(default)]
    group_width: Option<u8>,
    #[serde(default)]
    resource: Option<(u8, bool)>,
    #[serde(default)]
    upstream_bytes_per_hour: Option<u64>,
    #[serde(default)]
    upload_bytes_per_second: Option<u64>,
    ttl: u64,
    max_block_bytes: u32,
    concurrency: usize,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trade {
    pub pins: Accounts,
    pub sale_price: u64,
    #[serde(default)]
    pub seed_price: u64,
    #[serde(default)]
    pub max_term: u64,
    pub max_price: u64,
    pub budget: u64,
    pub expires: u64,
}

impl Trade {
    pub fn load(home: &Path, path: &Path) -> Result<Self> {
        let policy: Self = store::load(path)?;
        ensure!(
            policy.pins.custodian.id != policy.pins.clearer.id
                && policy.max_price <= policy.budget
                && (policy.seed_price == 0 || policy.max_term > 300),
            "invalid trading policy"
        );
        // Pin the ledger and lifetime cap. Earnings do not reset either.
        store::install_or_compare(
            &home.join("trading-account"),
            &serde_json::to_vec(&(policy.pins, policy.budget))?,
        )?;
        Ok(policy)
    }
    pub fn accepts(&self, q: &market::DeliveryQuote, now: u64) -> bool {
        q.block.paid_size() && q.terms.price <= self.max_price && now < self.expires
    }
    pub fn purpose() -> Address {
        Address::of(b"archive/acquisition/1")
    }
}

pub struct Distribution {
    pub trade: Option<Trade>,
    home: PathBuf,
    upstreams: Vec<Id>,
    lookup: Vec<Id>,
    pub discovery: Discovery,
    pub trackers: std::collections::BTreeMap<Id, discovery::Context>,
    pub publish: Vec<Id>,
    pub group_width: Option<u8>,
    admissions: Mutex<Admissions>,
    policy: Policy,
    active: Mutex<usize>,
    waiting: std::sync::atomic::AtomicUsize,
    upload: Mutex<(u64, u64)>,
    recent: Mutex<VecDeque<(Id, Option<Duration>)>>,
    free: Condvar,
}

impl Distribution {
    pub fn load(home: &Path, file: &Path, owner: Id) -> Result<Self> {
        let mut policy: Policy = store::load(file)?;
        let trackers = discovery::routes(
            std::mem::take(&mut policy.trackers),
            owner,
            policy.group_width,
            policy.resource,
        )?;
        let ids = |values: &[String]| -> Result<Vec<Id>> {
            let ids = values
                .iter()
                .map(|s| s.parse())
                .collect::<Result<Vec<_>>>()?;
            ensure!(
                !ids.contains(&owner) && ids.iter().enumerate().all(|(i, v)| !ids[..i].contains(v)),
                "invalid or duplicate peer"
            );
            Ok(ids)
        };
        let upstreams = ids(&policy.upstreams)?;
        let lookup = ids(&policy.lookup)?;
        let publish = ids(&policy.publish)?;
        ensure!(
            (!upstreams.is_empty() || !lookup.is_empty() || !trackers.is_empty())
                && upstreams.len() <= 8
                && lookup.len() <= 4
                && publish.len() <= 4
                && matches!(policy.group_width, None | Some(32 | 64))
                && matches!(policy.resource, None | Some((32 | 64, _)))
                && policy.cache_bytes != Some(0)
                && policy.upstream_bytes_per_hour != Some(0)
                && policy
                    .upload_bytes_per_second
                    .is_none_or(|n| n >= market::PART as u64)
                && (1..=31536000).contains(&policy.ttl)
                && (1..=market::BLOCK_LIMIT as u32).contains(&policy.max_block_bytes)
                && (1..=32).contains(&policy.concurrency),
            "invalid distribution policy"
        );
        Ok(Self {
            home: home.into(),
            trade: None,
            upstreams,
            lookup,
            trackers,
            discovery: Discovery::default(),
            publish,
            group_width: policy.group_width,
            admissions: Mutex::default(),
            policy,
            active: Mutex::default(),
            waiting: Default::default(),
            upload: Mutex::default(),
            recent: Mutex::default(),
            free: Condvar::new(),
        })
    }

    pub fn quota(&self, capacity: u64) -> u64 {
        self.policy.cache_bytes.unwrap_or(capacity).min(capacity)
    }

    // Reserve a full attempt before the network call. Even after a lost
    // reply the operator may have received all of the requested bytes.
    fn reserve(&self, order: Id, bytes: u32, now: u64) -> Result<()> {
        if let Some(max) = self.policy.upstream_bytes_per_hour {
            let path = self.home.join("transfers").join((now / 3600).to_string());
            Stream::<Transferred>::new(path).decide(|used, _| {
                ensure!(
                    u64::from(bytes) <= max.saturating_sub(used.0),
                    "hourly transfer budget exhausted"
                );
                Ok((Some((order, bytes)), ()))
            })?;
        }
        Ok(())
    }

    fn select(
        &self,
        buyer: &Buyer<'_>,
        hash: Address,
        session: &Session,
        market: &archive::Market<'_>,
        now: u64,
    ) -> Result<Block> {
        let manifest = session
            .root
            .get()
            .map(|&root| market.trail(root, hash, now))
            .transpose()?;
        let group = if manifest.is_some() {
            None
        } else {
            session.membership(hash)
        };
        let primary = session.context();
        let mut leads = self
            .upstreams
            .iter()
            .copied()
            .map(Lead::known)
            .collect::<Vec<_>>();
        let mut remaining = 16usize;
        let mut tried = std::collections::BTreeSet::new();
        let mut checked = Vec::new();
        let mut refused = None;
        for hint in [group.as_ref(), None]
            .into_iter()
            .skip(usize::from(group.is_none()))
        {
            let base = if let Some(&root) = session.root.get() {
                market::merkle_key(root)
            } else {
                hint.map_or_else(|| market::availability_key(hash), |g| g.key())
            };
            let directories = if let Some(id) = primary {
                let route = &self.trackers[&id];
                if route.lookup {
                    self.discovery
                        .order(route, id, protocol::directory::tracker_key(id, base))
                } else {
                    vec![]
                }
            } else {
                self.lookup.clone()
            };
            for (index, id) in directories
                .iter()
                .copied()
                .map(Some)
                .chain([None])
                .enumerate()
            {
                if let Some(id) = id {
                    let candidates = if let (Some(path), Some(primary)) = (&manifest, primary) {
                        self.discovery
                            .merkle_candidates(buyer, primary, id, base, path)
                    } else {
                        self.discovery.candidates(buyer, primary, id, hash, hint)
                    };
                    let ads = match candidates {
                        Ok(ads) => ads,
                        Err(e) if primary.is_some() => {
                            refused = Some(e);
                            vec![]
                        }
                        Err(_) => continue,
                    };
                    checked.push((id, base));
                    for lead in ads {
                        if leads.len() < remaining
                            && !tried.contains(&lead.id)
                            && !leads.iter().any(|l| l.id == lead.id)
                        {
                            leads.push(lead);
                        }
                    }
                    if primary.is_none() && index + 1 < directories.len() {
                        continue;
                    }
                }
                if !leads.is_empty() {
                    // Discovery already orders root offers by verified branch coverage.
                    if manifest.is_none() {
                        self.rank(&mut leads);
                    }
                    if let Ok(q) =
                        buyer.select(&leads, hash, self.policy.max_block_bytes, self.trade)
                    {
                        if let (Some(primary), Some(dest)) = (primary, id) {
                            self.discovery.remember(primary, base, dest);
                        }
                        *session.quote.lock().unwrap() = Some((hash, leads));
                        return Ok(q.body.block);
                    }
                    remaining -= leads.len();
                    tried.extend(leads.drain(..).map(|l| l.id));
                }
                if refused.is_some() || remaining == 0 {
                    break;
                }
            }
            if refused.is_some() || remaining == 0 {
                break;
            }
        }
        // Do not hide a replenished position behind an earlier partial mask.
        for (id, base) in checked {
            self.discovery.forget(primary, id, base);
        }
        if let Some(err) = refused {
            return Err(err.context(format!("tracker lookup stopped for {hash}")));
        }
        anyhow::bail!("no eligible stock for {hash}")
    }

    fn rank(&self, leads: &mut [Lead]) {
        // Break price ties by reliable dispatch, then observed delivery time.
        let recent = self.recent.lock().unwrap();
        leads.sort_by_key(|lead| {
            let mut success = 0;
            let mut failures = 0;
            let mut total = Duration::ZERO;
            for &(_, elapsed) in recent.iter().filter(|(id, _)| *id == lead.id) {
                if let Some(elapsed) = elapsed {
                    success += 1;
                    total += elapsed;
                } else {
                    failures += 1;
                }
            }
            let risk = (failures + 1) * 1000 / (success + failures + 2);
            (risk, total.checked_div(success).unwrap_or(Duration::MAX))
        });
    }

    fn observe(&self, id: Id, elapsed: Option<Duration>) {
        let mut recent = self.recent.lock().unwrap();
        if recent.len() == 256 {
            recent.pop_front();
        }
        recent.push_back((id, elapsed));
    }

    fn limited<T>(&self, work: impl FnOnce() -> Result<T>) -> Result<T> {
        use std::sync::atomic::Ordering;
        let guard = self.active.lock().unwrap();
        let queued = *guard >= self.policy.concurrency;
        if queued {
            let n = self.waiting.fetch_add(1, Ordering::Relaxed) + 1;
            cost::count("peak", "waiting", n as u64);
        }
        let (mut active, _) = self
            .free
            .wait_timeout_while(guard, Duration::from_secs(10), |active| {
                *active >= self.policy.concurrency
            })
            .unwrap();
        if queued {
            self.waiting.fetch_sub(1, Ordering::Relaxed);
        }
        ensure!(*active < self.policy.concurrency, "upstream queue timeout");
        *active += 1;
        cost::count("peak", "active", *active as u64);
        drop(active);
        let result = transport::with_timeout(Duration::from_secs(45), work);
        *self.active.lock().unwrap() -= 1;
        self.free.notify_one();
        result
    }
}

#[derive(Default)]
struct Transferred(u64);
impl Aggregate for Transferred {
    type Event = (Id, u32);
    fn apply(&mut self, (_, bytes): &Self::Event) {
        self.0 = self.0.saturating_add(u64::from(*bytes));
    }
}

pub struct Source<'a> {
    pub distribution: &'a Distribution,
    pub session: &'a Session,
    pub buyer: Buyer<'a>,
}

impl Sourcing for Source<'_> {
    fn track(&self, hint: protocol::directory::TrackerHint) -> Result<()> {
        ensure!(
            self.session
                .primary
                .get()
                .is_none_or(|p| *p == Some(hint.primary)),
            "tracker already selected"
        );
        ensure!(
            self.distribution.trackers.contains_key(&hint.primary),
            "tracker not approved"
        );
        self.distribution.discovery.breakers.observe(
            self.buyer.network,
            self.buyer.owner,
            &hint,
        )?;
        self.session.primary.get_or_init(|| Some(hint.primary));
        Ok(())
    }

    fn track_root(&self, root: Address) -> Result<()> {
        let primary = self.session.context().context("select a tracker first")?;
        ensure!(
            self.distribution.trackers[&primary].merkle,
            "manifest tracking disabled"
        );
        ensure!(
            *self.session.root.get_or_init(|| root) == root,
            "manifest already selected"
        );
        self.session.quote.lock().unwrap().take();
        Ok(())
    }

    fn segment(&self, actor: Id, segment: market::Segment, now: u64) -> Result<()> {
        let layout = segment.layout;
        ensure!(
            self.session.root.get().is_none()
                && self.session.context().is_some()
                && self.distribution.policy.resource == Some((layout.width, layout.double)),
            "resource format disabled"
        );
        let description = market::Group {
            id: segment.reference()?,
            width: 64,
            hashes: segment.hashes.clone(),
        };
        self.distribution
            .admissions
            .lock()
            .unwrap()
            .accept(actor, &description, now)?;
        self.session.replace(market::Description::Resource(segment));
        Ok(())
    }

    fn describe(&self, actor: Id, group: market::Group, now: u64) -> Result<()> {
        ensure!(
            self.session.root.get().is_none() && self.distribution.group_width == Some(group.width),
            "group width disabled"
        );
        self.distribution
            .admissions
            .lock()
            .unwrap()
            .accept(actor, &group, now)?;
        self.session.replace(market::Description::Group(group));
        Ok(())
    }

    fn allow_upload(&self, bytes: usize, now: u64) -> Result<()> {
        let d = self.distribution;
        if let Some(limit) = d.policy.upload_bytes_per_second {
            let mut counter = d.upload.lock().unwrap();
            if now > counter.0 {
                *counter = (now, 0);
            }
            ensure!(
                bytes as u64 <= limit.saturating_sub(counter.1),
                "upload rate exceeded"
            );
            counter.1 += bytes as u64;
        }
        Ok(())
    }

    fn lookup(&self, market: &archive::Market<'_>, hash: Address, now: u64) -> Result<Block> {
        let d = self.distribution;
        d.limited(|| {
            // A paid retry can already have all the bytes. It only needs
            // settlement, even when no new upstream offer is available.
            let dir = d.home.join("upstream").join(hash.to_string());
            if let Some(trade) = d.trade
                && dir.join("verified").is_file()
            {
                let history = Stream::<History>::new(dir.join("orders")).state()?;
                if let Some(claim) = history.claim {
                    claim.instruction(trade.pins)?;
                    let b = claim.dispatch.body.block;
                    ensure!(
                        b.hash == hash && b.bytes <= d.policy.max_block_bytes,
                        "wrong staged block"
                    );
                    return Ok(b);
                }
            }
            d.select(&self.buyer, hash, self.session, market, now)
        })
    }

    fn acquire(&self, market: &archive::Market<'_>, block: Block, expires: u64) -> Result<u64> {
        let d = self.distribution;
        ensure!(
            block.bytes <= d.policy.max_block_bytes,
            "oversized acquisition"
        );
        let fill = Fill::lock(&d.home, block.hash)?;
        let now = types::now()?;
        ensure!(now < expires, "expired delivery");
        if let Ok(bytes) = market.local_block(block.hash, now) {
            ensure!(Block::of(&bytes)? == block, "inconsistent block");
            return Ok(now);
        }
        d.limited(|| {
            let now = types::now()?;
            ensure!(now < expires, "expired delivery");
            let cached = self
                .session
                .quote
                .lock()
                .unwrap()
                .take()
                .filter(|(h, leads)| *h == block.hash && leads.iter().all(|l| l.until > now));
            let leads = if let Some((_, leads)) = cached {
                leads
            } else {
                if !d
                    .home
                    .join("upstream")
                    .join(block.hash.to_string())
                    .join("verified")
                    .exists()
                {
                    d.select(&self.buyer, block.hash, self.session, market, now)?;
                }
                self.session
                    .quote
                    .lock()
                    .unwrap()
                    .take()
                    .map(|(_, v)| v)
                    .unwrap_or_default()
            };
            let data = fill.buy(
                &self.buyer,
                &leads,
                Some(block),
                d.policy.max_block_bytes,
                expires,
                Some(d),
            )?;
            let now = types::now()?;
            let group = self.session.membership(block.hash);
            if let Some(primary) = self.session.context() {
                if let Some(&root) = self.session.root.get() {
                    market.acquired_manifest(
                        block.hash,
                        &data,
                        now + d.policy.ttl,
                        now,
                        primary,
                        root,
                    )?;
                } else {
                    market.acquired_for(
                        block.hash,
                        &data,
                        now + d.policy.ttl,
                        now,
                        group,
                        primary,
                    )?;
                }
            } else {
                let ordinary = match group {
                    Some(market::Description::Group(g)) => Some(g),
                    None => None,
                    _ => anyhow::bail!("missing resource tracker"),
                };
                market.acquired(block.hash, &data, now + d.policy.ttl, now, ordinary)?;
            }
            fill.finish()?;
            types::now()
        })
    }
}

#[derive(Clone, Copy)]
pub struct Lead {
    pub id: Id,
    pub offer: Option<Address>,
    pub until: u64,
}
impl Lead {
    pub fn known(id: Id) -> Self {
        Self {
            id,
            offer: None,
            until: u64::MAX,
        }
    }
}

pub struct Buyer<'a> {
    pub network: &'a Authority,
    pub owner: &'a Wallet,
}

impl Buyer<'_> {
    fn select(
        &self,
        providers: &[Lead],
        hash: Address,
        max: u32,
        trade: Option<Trade>,
    ) -> Result<Signed<DeliveryQuote>> {
        let mut best: Option<Signed<DeliveryQuote>> = None;
        let now = types::now()?;
        for lead in providers {
            let id = lead.id;
            ensure!(id != self.owner.id(), "cannot buy from self");
            let query = || -> Result<_> {
                let peer = self.network.locate(id, ARCHIVE)?.credential;
                cost::count("stock", "queries", 1);
                market::open(self.network, self.owner, peer)?.stock_quote(hash)
            };
            if lead.until > now
                && let Ok(q) = transport::with_timeout(Duration::from_secs(5), query)
                && lead.offer.is_none_or(|offer| q.body.terms.offer == offer)
                && q.body.block.bytes <= max
                && (q.body.terms.price == 0
                    || trade.is_some_and(|t| {
                        t.accepts(&q.body, now) && q.body.terms.payout == q.issuer
                    }))
                && best
                    .as_ref()
                    .is_none_or(|b| q.body.terms.price < b.body.terms.price)
            {
                if q.body.terms.price == 0 {
                    return Ok(q);
                }
                best = Some(q);
            }
        }
        best.with_context(|| format!("no eligible stock for {hash}"))
    }
}

#[derive(Serialize, Deserialize)]
enum Purchase {
    Selected {
        order: Id,
        quote: Signed<DeliveryQuote>,
    },
    Approved(Box<Signed<Order>>),
    Acknowledged(Box<Claim>),
    Posted(Box<Settlement>),
    Verified(Signed<Dispatch>),
    Installed,
    Expired,
    Unavailable,
}
#[derive(Default)]
struct History {
    pending: Option<(Id, Signed<DeliveryQuote>)>,
    approved: Option<Signed<Order>>,
    claim: Option<Claim>,
    posting: Option<Settlement>,
    verified: Option<Signed<Dispatch>>,
}
impl Aggregate for History {
    type Event = Purchase;
    fn apply(&mut self, event: &Purchase) {
        match event {
            Purchase::Selected { order, quote } => self.pending = Some((*order, quote.clone())),
            Purchase::Approved(o) => self.approved = Some(*o.clone()),
            Purchase::Acknowledged(c) => self.claim = Some(*c.clone()),
            Purchase::Posted(p) => self.posting = Some(*p.clone()),
            Purchase::Verified(d) => self.verified = Some(d.clone()),
            Purchase::Expired | Purchase::Installed | Purchase::Unavailable => {
                *self = Self::default()
            }
        }
    }
}

/// Serialize the explicit cache command and automatic fills across processes.
/// Stock-only upstream requests never wait on another fill.
pub struct Fill {
    _guard: File,
    hash: Address,
    stage: PathBuf,
    history: Stream<History>,
}
impl Fill {
    pub fn lock(home: &Path, hash: Address) -> Result<Self> {
        let dir = home.join("upstream").join(hash.to_string());
        fs::create_dir_all(&dir)?;
        let file = File::open(&dir)?;
        let start = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => break,
                Err(std::fs::TryLockError::WouldBlock)
                    if start.elapsed() < Duration::from_secs(25) =>
                {
                    std::thread::sleep(Duration::from_millis(10))
                }
                Err(e) => return Err(e.into()),
            }
        }
        Ok(Self {
            _guard: file,
            hash,
            history: Stream::new(dir.join("orders")),
            stage: dir.join("verified"),
        })
    }

    // A crash after dispatch can leave only Selected. Resolve that exact
    // order before considering another offer, even after a process restart.
    fn order(
        &self,
        select: impl FnOnce() -> Result<Signed<DeliveryQuote>>,
    ) -> Result<(Id, Signed<DeliveryQuote>)> {
        let mut state = self.history.state()?;
        if let Some((_, q)) = &state.pending
            && state.claim.is_none()
            && q.body.terms.expires <= types::now()?
        {
            ensure!(
                q.body.terms.price == 0,
                "reconcile paid order before replacing it"
            );
            self.history
                .decide(|_, _| Ok((Some(Purchase::Expired), ())))?;
            state = History::default();
        }
        if let Some(pair) = state.pending {
            return Ok(pair);
        }
        let quote = select()?;
        let order = Id::new()?;
        self.history.decide(|_, _| {
            Ok((
                Some(Purchase::Selected {
                    order,
                    quote: quote.clone(),
                }),
                (),
            ))
        })?;
        Ok((order, quote))
    }

    fn account<'a>(buyer: &'a Buyer<'_>, trade: Trade) -> Account<'a, Wallet> {
        Account {
            network: buyer.network,
            payer: buyer.owner,
            pins: trade.pins,
            purpose: Trade::purpose(),
        }
    }

    // A selected order can be in flight at the custodian when this process
    // disappears. Reuse its exact signed request until the claim window ends.
    fn reconcile(&self, buyer: &Buyer<'_>, trade: Trade) -> Result<()> {
        let state = self.history.state()?;
        let Some((_, quote)) = &state.pending else {
            return Ok(());
        };
        if quote.body.terms.price == 0
            || state.posting.is_some()
            || quote.body.terms.expires > types::now()?
        {
            return Ok(());
        }
        if let Some(order) = &state.approved {
            let account = Self::account(buyer, trade);
            let terms = trade.pins.terms(order)?;
            if terms.through >= types::now()? {
                ensure!(state.claim.is_some(), "awaiting unused reservation expiry");
                return Ok(());
            }
            account.authorize(trade.budget)?;
            let (_, lines) = account.statement()?;
            if let Some(line) = lines
                .body
                .orders
                .iter()
                .find(|l| l.reservation.body == terms)
            {
                if line.posting.is_some() {
                    ensure!(state.claim.is_some(), "unrecognized charge");
                    return Ok(());
                }
                if !line.returned {
                    account.release(order)?;
                }
            }
        }
        self.history
            .decide(|_, _| Ok((Some(Purchase::Expired), ())))?;
        self.discard_stage()
    }

    fn paid(
        &self,
        buyer: &Buyer<'_>,
        limits: &Distribution,
        trade: Trade,
        order: Id,
        quote: &Signed<DeliveryQuote>,
    ) -> Result<(Vec<u8>, Signed<Dispatch>)> {
        let state = self.history.state()?;
        let pins = trade.pins;
        let seller = quote.issuer;
        let (bytes, claim) = if let Some(claim) = state.claim {
            let bytes = fs::read(&self.stage)?;
            ensure!(
                Block::of(&bytes)? == quote.body.block
                    && claim.funded.request.body.quote.0 == *quote,
                "damaged pending delivery"
            );
            (bytes, claim)
        } else {
            let now = types::now()?;
            ensure!(
                trade.accepts(&quote.body, now) && now < quote.body.terms.expires,
                "paid purchase disabled or expired"
            );
            let account = Self::account(buyer, trade);
            let request = if let Some(signed) = state.approved {
                signed
            } else {
                let signed = account.approve(
                    seller,
                    quote.body.block,
                    quote.clone(),
                    order,
                    trade.max_price,
                )?;
                self.history
                    .decide(|_, _| Ok((Some(Purchase::Approved(Box::new(signed.clone()))), ())))?;
                signed
            };
            let funded = account.reserve(request, trade.budget)?;
            let mut client = market::open(buyer.network, buyer.owner, seller)?;
            let now = types::now()?;
            ensure!(now < trade.expires, "trading authorization expired");
            limits.reserve(order, quote.body.block.bytes, now)?;
            let (bytes, claim) = client.receive(pins, buyer.owner, funded)?;
            store::install_or_compare(&self.stage, &bytes)?;
            self.history
                .decide(|_, _| Ok((Some(Purchase::Acknowledged(Box::new(claim.clone()))), ())))?;
            (bytes, claim)
        };
        if let Some(posting) = state.posting {
            posting.check(pins, &claim)?;
        } else {
            let posting = market::open(buyer.network, buyer.owner, seller)?.settle(pins, &claim)?;
            self.history
                .decide(|_, _| Ok((Some(Purchase::Posted(Box::new(posting))), ())))?;
        }
        Ok((bytes, claim.dispatch))
    }

    fn discard_stage(&self) -> Result<()> {
        if self.stage.try_exists()? {
            fs::remove_file(&self.stage)?;
        }
        Ok(())
    }

    pub fn buy(
        &self,
        buyer: &Buyer<'_>,
        providers: &[Lead],
        expected: Option<Block>,
        max: u32,
        expires: u64,
        limits: Option<&Distribution>,
    ) -> Result<Vec<u8>> {
        let trade = limits.and_then(|d| d.trade);
        if let Some(t) = trade {
            self.reconcile(buyer, t)?;
        }
        let mut remaining = providers.to_vec();
        let (bytes, dispatch) = loop {
            let (order, quote) = self.order(|| {
                let q = buyer.select(&remaining, self.hash, max, trade)?;
                ensure!(
                    expected.is_none_or(|b| b == q.body.block),
                    "source size changed"
                );
                Ok(q)
            })?;
            let id = quote.issuer.id;
            ensure!(
                id != buyer.owner.id()
                    && quote.body.supply == Supply::Stock
                    && quote.body.block.hash == self.hash
                    && quote.body.block.bytes <= max
                    && expected.is_none_or(|b| b == quote.body.block),
                "different pending acquisition"
            );
            let start = Instant::now();
            if quote.body.terms.price > 0 {
                let d = limits.context("manual cash purchase disabled")?;
                ensure!(
                    types::now()? < expires
                        && (remaining.iter().any(|lead| lead.id == id
                            && lead
                                .offer
                                .is_none_or(|offer| offer == quote.body.terms.offer))
                            || self.history.state()?.claim.is_some()),
                    "pending seller ineligible"
                );
                let pair = self.paid(
                    buyer,
                    d,
                    trade.context("paid purchases disabled")?,
                    order,
                    &quote,
                );
                d.observe(id, pair.is_ok().then(|| start.elapsed()));
                break pair?;
            }
            let mut attempted = false;
            let result = (|| -> Result<_> {
                ensure!(
                    remaining.iter().any(|lead| lead.id == id
                        && lead
                            .offer
                            .is_none_or(|offer| quote.body.terms.offer == offer)),
                    "pending supplier no longer eligible"
                );
                let peer = buyer.network.locate(id, ARCHIVE)?.credential;
                ensure!(peer == quote.issuer, "supplier credential changed");
                let mut client = market::open(buyer.network, buyer.owner, peer)?;
                let now = types::now()?;
                ensure!(now < expires, "expired delivery");
                attempted = true;
                if let Some(limits) = limits {
                    limits.reserve(order, quote.body.block.bytes, now)?;
                }
                client.fetch(order, &quote)
            })();
            if let Some(limits) = limits {
                limits.observe(id, result.is_ok().then(|| start.elapsed()));
            }
            match result {
                Ok(pair) => break pair,
                // An interrupted dispatch is uncertain. Leave the selected
                // order intact for recovery. A refusal can be replaced.
                Err(e) if attempted && !e.is::<transport::Refusal>() => return Err(e),
                Err(e) => {
                    if limits.is_none() || types::now()? >= expires {
                        return Err(e);
                    }
                    self.history
                        .decide(|_, _| Ok((Some(Purchase::Unavailable), ())))?;
                    remaining.retain(|lead| lead.id != id);
                    if remaining.is_empty() {
                        return Err(e);
                    }
                }
            }
        };
        self.history.decide(|s, _| {
            ensure!(
                s.verified.as_ref().is_none_or(|d| d == &dispatch),
                "dispatch changed on retry"
            );
            Ok((
                s.verified.is_none().then_some(Purchase::Verified(dispatch)),
                (),
            ))
        })?;
        Ok(bytes)
    }

    pub fn finish(&self) -> Result<()> {
        self.history
            .decide(|s, _| Ok((s.verified.is_some().then_some(Purchase::Installed), ())))?;
        self.discard_stage()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn concurrent_transfer_attempts_share_the_same_hourly_allowance_after_restart() -> Result<()> {
        let home = std::env::temp_dir().join(format!("archive-limit-{}", Id::new()?));
        fs::create_dir(&home)?;
        let owner = Wallet::new()?;
        let policy = home.join("policy");
        store::save(
            &policy,
            &serde_json::json!({
                "upstreams":[Id::new()?.to_string()], "ttl":60, "concurrency":4,
                "max_block_bytes":4096, "upstream_bytes_per_hour":4096,
                "upload_bytes_per_second":market::PART,
            }),
        )?;
        let d = Distribution::load(&home, &policy, owner.id())?;
        let count = std::thread::scope(|scope| {
            let threads = (0..4)
                .map(|_| scope.spawn(|| d.reserve(Id::new().unwrap(), 4096, 3599)))
                .collect::<Vec<_>>();
            threads
                .into_iter()
                .map(|t| t.join().unwrap())
                .filter(Result::is_ok)
                .count()
        });
        assert_eq!(count, 1);
        let d = Distribution::load(&home, &policy, owner.id())?;
        assert!(d.reserve(Id::new()?, 1, 3599).is_err());
        d.reserve(Id::new()?, 4096, 3600)?;
        let network = Authority::local(owner.credential(), &home)?;
        let source = Source {
            session: &Session::default(),
            distribution: &d,
            buyer: Buyer {
                network: &network,
                owner: &owner,
            },
        };
        source.allow_upload(market::PART, 10)?;
        assert!(source.allow_upload(1, 10).is_err());
        source.allow_upload(1, 11)?;
        fs::remove_dir_all(home)?;
        Ok(())
    }

    #[test]
    fn interrupted_fill_reopens_the_selected_order_without_quoting_again() -> Result<()> {
        let home = std::env::temp_dir().join(format!("archive-fill-{}", Id::new()?));
        let seller = Wallet::new()?;
        let block = Block::of(b"fruit")?;
        let quote = seller.sign(DeliveryQuote {
            block,
            supply: Supply::Stock,
            terms: market::Terms {
                offer: Address::of(b"free"),
                price: 0,
                payout: seller.credential(),
                expires: types::now()? + 300,
            },
        })?;
        let first = Fill::lock(&home, block.hash)?.order(|| Ok(quote.clone()))?;
        let reopened = Fill::lock(&home, block.hash)?;
        assert_eq!(first, reopened.order(|| anyhow::bail!("duplicate order"))?);
        assert_eq!(first.1, quote);
        drop(reopened);
        fs::remove_dir_all(home)?;
        Ok(())
    }
}
