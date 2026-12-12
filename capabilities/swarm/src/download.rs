//! The viewer allocates its fee ceiling before dispatch. Each address has its own
//! journal so unrelated transfers can run concurrently and restart independently.
use super::{
    Provider,
    delivery::*,
    service::{Link, Request, with_provider},
    settlement, tracker,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Mutex,
};
use {
    crate::decisions::Decision,
    cas::Blocks,
    circuit::Pattern,
    crypto::{Address, Credential, Id, Signed, Wallet},
    payment::{Posting, budget::Limit},
    runtime::Network,
    store::{Aggregate, Stream},
    types::now,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Budget {
    id: Id,
    viewer: Credential,
    root: Address,
    cap: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    purpose: Option<Address>,
}
#[derive(Serialize, Deserialize)]
enum SpendEvent {
    Opened(Budget),
    Released(Address),
    Allocated {
        address: Address,
        request: Address,
        fee: u64,
    },
}
#[derive(Clone, Copy)]
struct Claim {
    request: Address,
    fee: u64,
    prior: Option<Address>,
}
impl Claim {
    fn journal(self, dir: &Path, address: Address) -> Stream<Transfer> {
        let path = dir.join("orders").join(address.to_string());
        // The first attempt uses the block address. Each replacement has its own request subdirectory.
        Stream::new(if self.prior.is_some() {
            path.join(self.request.to_string())
        } else {
            path
        })
    }
}
#[derive(Default)]
struct Spend {
    budget: Option<Budget>,
    claims: BTreeMap<Address, Vec<Claim>>,
    released: BTreeSet<Address>,
    total: u64,
}
impl Aggregate for Spend {
    type Event = SpendEvent;
    fn apply(&mut self, e: &SpendEvent) {
        match e {
            SpendEvent::Opened(b) => self.budget = Some(*b),
            SpendEvent::Released(request) => {
                if self.released.insert(*request) {
                    let claim = self
                        .claims
                        .values()
                        .flatten()
                        .find(|c| c.request == *request)
                        .expect("known refund");
                    self.total -= claim.fee;
                }
            }
            SpendEvent::Allocated {
                address,
                request,
                fee,
            } => {
                let attempts = self.claims.entry(*address).or_default();
                attempts.push(Claim {
                    request: *request,
                    fee: *fee,
                    prior: attempts.last().map(|c| c.request),
                });
                self.total += fee;
            }
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
enum BlockEvent {
    Authorized(Box<payment::Funding>),
    Dispatching(Box<FundedOrder>),
    Verified(Box<Evidence>),
    Posted(Signed<Posting>),
    Expired,
    Relayed,
}
#[derive(Default)]
struct Transfer {
    authorization: Option<payment::Funding>,
    pending: Option<FundedOrder>,
    evidence: Option<Evidence>,
    posting: Option<Signed<Posting>>,
    expired: bool,
    relayed: bool,
}
impl Aggregate for Transfer {
    type Event = BlockEvent;
    fn apply(&mut self, e: &BlockEvent) {
        match e {
            BlockEvent::Authorized(t) => self.authorization = Some((**t).clone()),
            BlockEvent::Dispatching(order) => self.pending = Some((**order).clone()),
            BlockEvent::Verified(e) => self.evidence = Some((**e).clone()),
            BlockEvent::Posted(p) => self.posting = Some(p.clone()),
            BlockEvent::Relayed => self.relayed = true,
            BlockEvent::Expired => self.expired = true,
        }
    }
}
#[derive(Serialize)]
pub struct Status {
    pub viewer: Id,
    pub root: Address,
    pub purpose: Option<Address>,
    pub verified_bytes: u64,
    pub cap: u64,
    pub allocated: u64,
    pub unallocated: u64,
    pub posted: u64,
    pub transfers: Vec<Row>,
}
#[derive(Serialize)]
pub struct Row {
    pub address: Address,
    pub request: String,
    pub payee: Option<Id>,
    pub acknowledgment_pending: bool,
    pub fee: u64,
    pub state: &'static str,
    pub posting: Option<Signed<Posting>>,
}
/// Export only the public order, dispatch and acknowledgment chain. The
/// membership, decryption key and block contents stay with the viewer.
pub fn evidence(dir: &Path) -> Result<Vec<Evidence>> {
    let s = Stream::<Spend>::new(dir.join("budget")).state()?;
    let budget = s.budget.context("unknown spending session")?;
    let mut records = Vec::new();
    for (address, claims) in s.claims {
        for claim in claims {
            if let Some(e) = claim.journal(dir, address).state()?.evidence {
                ensure!(
                    e.order.request.issuer.id == budget.viewer.id
                        && e.order.request.reference()? == claim.request
                        && e.ack.body.item.address == address,
                    "evidence differs from local allocation"
                );
                records.push(e);
            }
        }
    }
    Ok(records)
}

pub fn status(dir: &Path) -> Result<Status> {
    let s = Stream::<Spend>::new(dir.join("budget")).state()?;
    let b = s.budget.context("unknown spending session")?;
    let mut result = Status {
        viewer: b.viewer.id,
        root: b.root,
        purpose: b.purpose,
        verified_bytes: 0,
        cap: b.cap,
        allocated: s.total,
        unallocated: b.cap - s.total,
        posted: 0,
        transfers: Vec::new(),
    };
    for (address, claims) in s.claims {
        for claim in claims {
            let t = claim.journal(dir, address).state()?;
            if let Some(e) = &t.evidence {
                result.verified_bytes += u64::from(e.ack.body.item.bytes);
            }
            let state = if let Some(p) = &t.posting {
                result.posted += p.body.paid;
                "posted"
            } else if t.expired {
                "refunded"
            } else if t.evidence.is_some() {
                "verified"
            } else if t.pending.is_some() {
                "dispatch uncertain"
            } else {
                "allocated"
            };
            result.transfers.push(Row {
                address,
                request: claim.request.to_string(),
                acknowledgment_pending: t.evidence.is_some() && !t.relayed,
                payee: t.authorization.as_ref().map(|a| a.payee.id),
                fee: claim.fee,
                state,
                posting: t.posting,
            });
        }
    }
    Ok(result)
}
pub fn refund(lab: &Network, viewer: &Wallet, dir: &Path, address: Address) -> Result<()> {
    refund_attempt(lab, viewer, dir, address, None)
}
pub fn refund_attempt(
    lab: &Network,
    viewer: &Wallet,
    dir: &Path,
    address: Address,
    request: Option<Address>,
) -> Result<()> {
    let ledger = Stream::<Spend>::new(dir.join("budget"));
    let spend = ledger.state()?;
    let attempts = spend.claims.get(&address).context("unknown address")?;
    ensure!(
        attempts.len() == 1 || request.is_some(),
        "choose an order with --request"
    );
    let claim = attempts
        .iter()
        .find(|c| request.is_none_or(|r| r == c.request))
        .context("unknown order")?;
    let state = claim.journal(dir, address);
    state.decide(|s, _| {
        ensure!(
            s.evidence.is_none() && s.posting.is_none(),
            "verified delivery requires clearing"
        );
        let terms = s
            .authorization
            .as_ref()
            .or_else(|| s.pending.as_ref().map(|p| &p.funds.body))
            .context("no funded order")?;
        ensure!(terms.payer.id == viewer.id(), "wrong payer");
        Decision::Release(terms.order).call::<()>(lab, viewer)?;
        Ok(((!s.expired).then_some(BlockEvent::Expired), ()))
    })?;
    ledger.decide(|s, _| {
        Ok((
            (!s.released.contains(&claim.request)).then_some(SpendEvent::Released(claim.request)),
            (),
        ))
    })
}
type PricedQuote = (u64, Signed<Provider>, Quote);
type Work = Vec<(Address, Vec<PricedQuote>)>;
#[derive(Default, Serialize)]
pub struct Metrics {
    pub lookup_hops: AtomicUsize,
    pub quote_queries: AtomicUsize,
    pub failed_queries: AtomicUsize,
    pub dispatches: AtomicUsize,
    pub peak_concurrent_gets: AtomicUsize,
    pub peak_concurrent_providers: AtomicUsize,
}
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
pub struct Download<'a> {
    pub metrics: Metrics,
    active: std::sync::Mutex<BTreeMap<Id, usize>>,
    pub isolated_fallback: bool,
    lab: &'a Network,
    viewer: &'a Wallet,
    entry: &'a Signed<Provider>,
    dir: PathBuf,
    budget: Budget,
    log: Stream<Spend>,
    cache: Blocks,
    providers: Mutex<Vec<Signed<Provider>>>,
    pub replace_order: Option<Address>,
    pub clearing_peer: Vec<std::ffi::OsString>,
}
impl<'a> Download<'a> {
    pub fn open(
        lab: &'a Network,
        viewer: &'a Wallet,
        entry: &'a Signed<Provider>,
        dir: &Path,
        root: Address,
        cap: u64,
    ) -> Result<Self> {
        Self::open_session(lab, viewer, entry, dir, root, cap, None)
    }

    /// The local session allocates work. The custodian checks total obligations
    /// across every session of the same member and signed edition.
    pub fn for_screening(
        lab: &'a Network,
        viewer: &'a Wallet,
        entry: &'a Signed<Provider>,
        dir: &Path,
        root: Address,
        limit: Limit,
    ) -> Result<Self> {
        ensure!(limit.payer == viewer.id(), "wrong screening payer");
        let agreed: Signed<Limit> = Decision::Limit(limit).call(lab, viewer)?;
        agreed.verify(lab.attachment.role("payment")?)?;
        ensure!(agreed.body == limit, "unexpected screening limit");
        Self::open_session(
            lab,
            viewer,
            entry,
            dir,
            root,
            limit.cap,
            Some(limit.purpose),
        )
    }

    fn open_session(
        lab: &'a Network,
        viewer: &'a Wallet,
        entry: &'a Signed<Provider>,
        dir: &Path,
        root: Address,
        cap: u64,
        purpose: Option<Address>,
    ) -> Result<Self> {
        let log: Stream<Spend> = Stream::new(dir.join("budget"));
        let budget = log.decide(|s, _| {
            if let Some(b) = s.budget {
                ensure!(
                    b.root == root
                        && b.cap == cap
                        && b.purpose == purpose
                        && b.viewer.id == viewer.id()
                        && (purpose.is_some() || b.viewer == viewer.credential()),
                    "resume with the original root, viewer and fee ceiling"
                );
                return Ok((
                    None,
                    Budget {
                        viewer: viewer.credential(),
                        ..b
                    },
                ));
            }
            let b = Budget {
                id: Id::new()?,
                viewer: viewer.credential(),
                root,
                cap,
                purpose,
            };
            Ok((Some(SpendEvent::Opened(b)), b))
        })?;
        Ok(Self {
            lab,
            viewer,
            entry,
            dir: dir.to_owned(),
            budget,
            log,
            cache: Blocks::at(&dir.join("blocks")),
            providers: Mutex::default(),
            replace_order: None,
            clearing_peer: vec![],
            metrics: Metrics::default(),
            active: Default::default(),
            isolated_fallback: false,
        })
    }
    fn ready(&self, a: Address) -> Result<bool> {
        let spend = self.log.state()?;
        let Some(claim) = spend.claims.get(&a).and_then(|v| v.last()) else {
            return Ok(false);
        };
        let state = claim.journal(&self.dir, a);
        let t = state.state()?;
        if t.evidence.is_some() || t.posting.is_some() {
            self.cache.get(a)?;
            file_verified(
                self.lab,
                self.viewer,
                &state,
                &t,
                self.budget.purpose.map(|_| self.clearing_peer.as_slice()),
            )?;
            return Ok(true);
        }
        ensure!(
            t.pending.is_none()
                || spend.released.contains(&claim.request)
                || self.replace_order == Some(claim.request),
            "uncertain dispatch of {a}; {} credits remain allocated. Inspect spending before authorizing --replace-order {}",
            claim.fee,
            claim.request
        );
        Ok(false)
    }
    pub fn fetch(&self, a: Address) -> Result<Vec<u8>> {
        if !self.ready(a)? {
            self.prepare(&[a])?;
        }
        self.cache.get(a)
    }
    fn lookup(&self, key: tracker::Key) -> Result<Vec<Signed<Provider>>> {
        let lookup = tracker::lookup(self.lab, self.viewer, self.entry, key, now()?)?;
        self.metrics
            .lookup_hops
            .fetch_add(lookup.trace.len(), Relaxed);
        Ok(lookup
            .candidates
            .into_iter()
            .map(|l| l.body.provider)
            .collect())
    }
    fn quotes(
        &self,
        peers: &[Signed<Provider>],
        addresses: &[Address],
        offers: &mut BTreeMap<Address, Vec<PricedQuote>>,
    ) -> Result<()> {
        for p in peers {
            self.metrics.quote_queries.fetch_add(1, Relaxed);
            let result = with_provider(self.lab, self.viewer, p, |c| {
                c.call::<_, Vec<Quote>>(
                    Pattern::Query,
                    &Request::Quotes {
                        root: self.budget.root,
                        addresses: addresses.to_vec(),
                    },
                )
            });
            if result.is_err() {
                self.metrics.failed_queries.fetch_add(1, Relaxed);
            }
            for q in result.unwrap_or_default() {
                if addresses.contains(&q.item.address)
                    && q.permit.body.root == self.budget.root
                    && q.permit.body.viewer == self.budget.viewer
                    && q.permit.body.until > now()?
                    && let Ok(fee) = q.price(p)
                {
                    offers
                        .entry(q.item.address)
                        .or_default()
                        .push((fee, p.clone(), q));
                }
            }
        }
        Ok(())
    }
    pub fn prepare(&self, addresses: &[Address]) -> Result<()> {
        let mut wanted = BTreeSet::new();
        for a in addresses {
            if !self.ready(*a)? {
                wanted.insert(*a);
            }
        }
        if wanted.is_empty() {
            return Ok(());
        }
        let mut offers = BTreeMap::new();
        let mut peers = self.providers.lock().expect("tracker cache").clone();
        let key = tracker::Key::Root(self.budget.root);
        let cached = !peers.is_empty();
        if !cached {
            peers = self.lookup(key)?;
        }
        let batch = wanted.iter().copied().collect::<Vec<_>>();
        let failures = self.metrics.failed_queries.load(Relaxed);
        self.quotes(&peers, &batch, &mut offers)?;
        if cached
            && (offers.len() != wanted.len()
                || self.metrics.failed_queries.load(Relaxed) != failures)
        {
            let fresh = self.lookup(key).or_else(|error| {
                // A surviving lease holder can also introduce us to its tracker neighbors.
                for peer in &peers {
                    if let Ok(found) = tracker::lookup(self.lab, self.viewer, peer, key, now()?) {
                        self.metrics
                            .lookup_hops
                            .fetch_add(found.trace.len(), Relaxed);
                        return Ok(found
                            .candidates
                            .into_iter()
                            .map(|l| l.body.provider)
                            .collect());
                    }
                }
                Err(error)
            })?;
            let new = fresh
                .iter()
                .filter(|p| !peers.contains(p))
                .cloned()
                .collect::<Vec<_>>();
            self.quotes(&new, &batch, &mut offers)?;
            peers = fresh;
        }
        *self.providers.lock().expect("tracker cache") = peers;
        if self.isolated_fallback {
            for a in &wanted {
                if !offers.contains_key(a) {
                    let peers = self.lookup(tracker::Key::Block(*a))?;
                    self.quotes(&peers, &[*a], &mut offers)?;
                }
            }
        }
        let spend = self.log.state()?;
        // Reuse a circuit for at most four fresh orders won by the same host.
        // Each order is still funded, verified and acknowledged independently.
        let batching = std::env::var_os("KERUX_BATCH").is_some_and(|v| v == "1");
        let mut groups: BTreeMap<(Option<Id>, usize), Work> = BTreeMap::new();
        for (i, a) in wanted.into_iter().enumerate() {
            let mut options = offers.remove(&a).unwrap_or_default();
            options.sort_by_key(|(fee, p, _)| (*fee, p.issuer.id));
            let host = options
                .first()
                .filter(|_| batching && !spend.claims.contains_key(&a))
                .map(|(_, p, _)| p.issuer.id);
            let key = (host, if host.is_some() { i / 4 } else { i });
            groups.entry(key).or_default().push((a, options));
        }
        std::thread::scope(|scope| {
            let spend = &spend;
            let jobs = groups
                .into_values()
                .map(|mut work| {
                    scope.spawn(move || {
                        if work.len() > 1 {
                            let host = work[0].1[0].1.clone();
                            let mut opened = false;
                            let result = with_provider(self.lab, self.viewer, &host, |channel| {
                                opened = true;
                                for (a, offers) in &work {
                                    let order = self.viewer.sign(Order {
                                        session: self.budget.id,
                                        quote: offers[0].2.clone(),
                                    })?;
                                    self.buy(&host, order, None, channel)
                                        .with_context(|| format!("order for {a}"))?;
                                }
                                Ok(())
                            });
                            if opened {
                                return result;
                            }
                            // Failed introduction. No local allocation or reservation was made.
                            for (_, options) in &mut work {
                                options.remove(0);
                            }
                        }
                        for (a, options) in work {
                            self.choose(a, options, spend)?;
                        }
                        Ok(())
                    })
                })
                .collect::<Vec<_>>();
            let mut first = Ok(());
            for job in jobs {
                let r = job
                    .join()
                    .map_err(|_| anyhow::anyhow!("delivery worker stopped"))?;
                first = first.and(r);
            }
            first
        })
    }
    fn choose(&self, a: Address, options: Vec<PricedQuote>, spend: &Spend) -> Result<()> {
        let last = spend.claims.get(&a).and_then(|v| v.last()).copied();
        let replace = last.filter(|c| {
            spend.released.contains(&c.request) || self.replace_order == Some(c.request)
        });
        let pinned = last.filter(|_| replace.is_none()).map(|c| c.request);
        let prior = replace
            .map(|c| c.request)
            .or_else(|| last.and_then(|c| c.prior));
        let mut errors = Vec::new();
        for (_, p, q) in options {
            let order = self.viewer.sign(Order {
                session: prior.map(Id::for_obligation).unwrap_or(self.budget.id),
                quote: q,
            })?;
            if let Some(r) = pinned
                && r != order.reference()?
            {
                continue;
            }
            match with_provider(self.lab, self.viewer, &p, |channel| {
                self.buy(&p, order, prior, channel)
            }) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    if self.log.state()?.claims.contains_key(&a) {
                        return Err(e.context(format!("order for {a}")));
                    }
                    errors.push(e.to_string());
                }
            }
        }
        anyhow::bail!("no authorized delivery for {a}: {}", errors.join(", "))
    }
    fn buy(
        &self,
        p: &Signed<Provider>,
        order: Signed<Order>,
        prior: Option<Address>,
        channel: &mut Link<'_>,
    ) -> Result<()> {
        let a = order.body.quote.item.address;
        let terms = terms(self.lab, p, &order)?;
        let fee = terms.limit;
        let reference = order.reference()?;
        let log = Claim {
            request: reference,
            fee,
            prior,
        }
        .journal(&self.dir, a);
        self.log.decide(|s, _| {
            let last = s.claims.get(&a).and_then(|v| v.last());
            if last.is_some_and(|c| c.request == reference && c.fee == fee && c.prior == prior) {
                return Ok((None, ()));
            }
            ensure!(
                last.map(|c| c.request) == prior,
                "a previous order owns this address allocation"
            );
            if let Some(old) = last {
                let previous = old.journal(&self.dir, a).state()?;
                ensure!(
                    s.released.contains(&old.request)
                        || (self.replace_order == Some(old.request)
                            && previous.pending.is_some()
                            && previous.evidence.is_none()),
                    "replacement requires a specific uncertain dispatch or confirmed refund"
                );
            }
            ensure!(
                fee <= self.budget.cap - s.total,
                "viewer fee ceiling reached"
            );
            Ok((
                Some(SpendEvent::Allocated {
                    address: a,
                    request: reference,
                    fee,
                }),
                (),
            ))
        })?;
        log.decide(|s, _| {
            ensure!(!s.expired, "allocation already refunded");
            if let Some(t) = &s.authorization {
                ensure!(*t == terms, "delivery terms conflict");
                return Ok((None, ()));
            }
            Ok((Some(BlockEvent::Authorized(Box::new(terms.clone()))), ()))
        })?;
        let funds = if let Some(purpose) = self.budget.purpose {
            let result: Signed<payment::Funding> =
                Decision::Allocate(purpose, Box::new(terms.clone())).call(self.lab, self.viewer)?;
            result.verify(terms.custodian)?;
            ensure!(result.body == terms, "funding terms conflict");
            result
        } else {
            settlement::reserve(self.lab, self.viewer, &terms)?
        };
        let funded = FundedOrder {
            request: order,
            funds,
        };
        log.decide(|s, _| {
            ensure!(s.pending.is_none(), "order already dispatched");
            Ok((Some(BlockEvent::Dispatching(Box::new(funded.clone()))), ()))
        })?;
        self.metrics.dispatches.fetch_add(1, Relaxed);
        {
            let mut active = self.active.lock().expect("in-flight counter");
            *active.entry(p.issuer.id).or_default() += 1;
            self.metrics
                .peak_concurrent_gets
                .fetch_max(active.values().sum(), Relaxed);
            self.metrics
                .peak_concurrent_providers
                .fetch_max(active.len(), Relaxed);
        }
        let result = channel.call(Pattern::Command, &Request::Fetch(Box::new(funded.clone())));
        {
            let mut active = self.active.lock().expect("in-flight counter");
            let n = active.get_mut(&p.issuer.id).expect("active provider");
            *n -= 1;
            if *n == 0 {
                active.remove(&p.issuer.id);
            }
        }
        let parcel: Parcel = result?;
        funded.check_dispatch(p, &parcel.dispatch)?;
        let item = parcel.dispatch.body.item;
        ensure!(
            parcel.bytes.len() == item.bytes as usize,
            "wrong delivered length"
        );
        self.cache.put(item.address, &parcel.bytes)?;
        let ack = self.viewer.sign(Ack {
            dispatch: parcel.dispatch.reference()?,
            item,
        })?;
        let relay = Request::Acknowledge(ack.clone());
        let evidence = Evidence {
            provider: p.clone(),
            order: funded,
            dispatch: parcel.dispatch,
            ack,
        };
        log.decide(|_, _| Ok((Some(BlockEvent::Verified(Box::new(evidence))), ())))?;
        if channel.call::<_, ()>(Pattern::Command, &relay).is_ok() {
            log.decide(|s, _| Ok(((!s.relayed).then_some(BlockEvent::Relayed), ())))?;
        }
        self.ready(a)?;
        Ok(())
    }
}

fn file_verified(
    lab: &Network,
    viewer: &Wallet,
    state: &Stream<Transfer>,
    t: &Transfer,
    peer: Option<&[std::ffi::OsString]>,
) -> Result<()> {
    let Some(e) = &t.evidence else { return Ok(()) };
    // Sending a receipt to the host and filing it for payment are independent.
    // A disconnected host cannot prevent us from paying for verified bytes.
    if !t.relayed
        && with_provider(lab, viewer, &e.provider, |channel| {
            channel.call::<_, ()>(Pattern::Command, &Request::Acknowledge(e.ack.clone()))
        })
        .is_ok()
    {
        state.decide(|s, _| Ok(((!s.relayed).then_some(BlockEvent::Relayed), ())))?;
    }
    if t.posting.is_none() {
        let posting = match peer {
            Some(peer) => e.file(lab, viewer, peer)?,
            None => e.clear(lab)?,
        };
        state.decide(|s, _| {
            Ok((
                s.posting.is_none().then_some(BlockEvent::Posted(posting)),
                (),
            ))
        })?;
    }
    Ok(())
}

/// Only replay previously verified receipts. No order, reserve or fetch path.
pub fn reconcile(
    lab: &Network,
    viewer: &Wallet,
    dir: &Path,
    peer: &[std::ffi::OsString],
) -> Result<()> {
    let spend = Stream::<Spend>::new(dir.join("budget")).state()?;
    let budget = spend.budget.context("unknown spending session")?;
    ensure!(
        budget.viewer.id == viewer.id() && budget.purpose.is_some(),
        "wrong screening or payer"
    );
    for (address, claims) in spend.claims {
        for claim in claims {
            let state = claim.journal(dir, address);
            file_verified(lab, viewer, &state, &state.state()?, Some(peer))?;
        }
    }
    Ok(())
}
