//! Provider storage, independent of any stream, collection or audience.
use anyhow::{Context, Result, ensure};
use circuit::{Caller, Pattern};
use crypto::{Address, Id, Signed, Wallet};
use inventory::market::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
use store::{Aggregate, Stream, install_or_compare};

#[derive(Serialize, Deserialize)]
enum Event {
    Accepted {
        quote: Signed<StorageQuote>,
        until: u64,
    },
    Retained(Signed<Receipt>),
    Cached {
        block: Block,
        through: u64,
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
    agreements: BTreeMap<Key, Agreement>,
}
impl Aggregate for State {
    type Event = Event;
    fn apply(&mut self, event: &Event) {
        match event {
            Event::Cached { block, through } => {
                self.cache.insert(block.hash, (*block, *through));
            }
            Event::Evicted(hash) => {
                self.cache.remove(hash);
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
                self.cache
                    .get(&hash)
                    .filter(|(_, end)| *end > now)
                    .map(|(b, _)| *b)
            })
    }
    fn held(&self, now: u64) -> Result<BTreeMap<Address, u32>> {
        let mut held = BTreeMap::new();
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
#[derive(Default)]
struct Delivery(Option<Signed<Dispatch>>);
impl Aggregate for Delivery {
    type Event = Signed<Dispatch>;
    fn apply(&mut self, event: &Self::Event) {
        self.0 = Some(event.clone());
    }
}
pub struct Market<'a> {
    host: &'a Wallet,
    capacity: u64,
    customer_limit: u64,
    events: Stream<State>,
    dir: PathBuf,
}
impl<'a> Market<'a> {
    pub fn at(root: &Path, host: &'a Wallet, capacity: u64) -> Self {
        let dir = root.join(host.id().to_string()).join("market");
        Self {
            host,
            capacity,
            customer_limit: u64::MAX,
            events: Stream::new(dir.join("events")),
            dir,
        }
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
            if let Some(d) = Stream::<Delivery>::new(row?.path()).state()?.0 {
                total = total
                    .checked_add(u64::from(d.body.block.bytes))
                    .context("dispatch total overflow")?;
            }
        }
        Ok(total)
    }
    pub fn listing(&self, hash: Address, now: u64) -> Result<Availability> {
        self.local_block(hash, now)?;
        Ok(Availability {
            provider: self.host.id(),
            hash,
            offer: self.terms(now)?.offer,
        })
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
        let data = fs::read(self.blob(block.hash))
            .with_context(|| format!("missing block {}", block.hash))?;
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
    /// Operator inventory is optional and carries no storage promise.
    pub fn cache(&self, hash: Address, bytes: &[u8], through: u64, now: u64) -> Result<()> {
        let block = Block::of(bytes)?;
        ensure!(
            block.hash == hash && through > now,
            "invalid cache selection"
        );
        self.events.decide(|s, _| {
            let mut physical = s.held(now)?;
            physical.insert(hash, block.bytes);
            ensure!(
                physical.values().map(|&n| u64::from(n)).sum::<u64>() <= self.capacity,
                "cache full, evict a holding first"
            );
            self.collect(s, now)?;
            install_or_compare(&self.blob(hash), bytes)?;
            let needed = s.cache.get(&hash).is_none_or(|(_, end)| *end < through);
            Ok((needed.then_some(Event::Cached { block, through }), ()))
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
                let committed = s
                    .agreements
                    .values()
                    .filter(|a| a.live(now) && a.quote.body.retention.customer == actor)
                    .try_fold(0u64, |n, a| {
                        n.checked_add(a.quote.body.retention.bytes()?)
                            .context("capacity overflow")
                    })?;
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
        self.events.decide(|s, _| {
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
                return Ok((None, Reply::Stored));
            }
            ensure!(a.receipt.is_none(), "committed block missing");
            let stage = self.stage(key).join(hash.to_string());
            fs::create_dir_all(&stage)?;
            install_or_compare(&stage.join(offset.to_string()), &bytes)?;
            let mut data = Vec::new();
            for start in (0..block.bytes).step_by(PART) {
                let path = stage.join(start.to_string());
                if !path.try_exists()? {
                    return Ok((None, Reply::Stored));
                }
                data.extend(fs::read(path)?);
            }
            if Block::of(&data)? != block {
                fs::remove_dir_all(stage)?;
                anyhow::bail!("incorrect uploaded hash")
            }
            install_or_compare(&self.blob(hash), &data)?;
            fs::remove_dir_all(stage)?;
            Ok((None, Reply::Stored))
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
            terms.price == 0 && terms.expires > now && terms.offer == self.terms(now)?.offer,
            "invalid delivery terms"
        );
        let len = block.part(offset)?;
        ensure!(
            self.events.state()?.available(block.hash, now) == Some(block),
            "block unavailable"
        );
        let data = self.check(block)?;
        let bytes = data[offset as usize..][..len].to_vec();
        let order_dir = self.dir.join("orders").join(format!("{actor}-{order}"));
        Stream::<Delivery>::new(order_dir).decide(|s, _| {
            let previous = s.0.as_ref();
            let reference = quote.reference()?;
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
                    served: now,
                })?
            };
            Ok((
                previous.is_none().then(|| dispatch.clone()),
                Reply::Part {
                    dispatch,
                    offset,
                    bytes,
                },
            ))
        })
    }
    pub fn handle(&self, caller: &Caller, request: Request, now: u64) -> Result<Reply> {
        ensure!(
            caller.profile() == protocol::profiles::ARCHIVE,
            "wrong market profile"
        );
        let pattern = match &request {
            Request::StorageQuote(_)
            | Request::DeliveryQuote(_)
            | Request::Have(_)
            | Request::Status(_) => Pattern::Query,
            _ => Pattern::Command,
        };
        let actor = caller.for_service(self.host.credential(), pattern)?.id;
        self.execute(actor, request, now)
    }
    fn execute(&self, actor: Id, request: Request, now: u64) -> Result<Reply> {
        match request {
            Request::StorageQuote(retention) => {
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
            Request::Status(id) => Ok(match self.events.state()?.agreements.get(&(actor, id)) {
                Some(a) if a.receipt.is_some() => Reply::Inventory(a.receipt.clone().unwrap()),
                Some(a) if a.live(now) => Reply::StorageQuote(a.quote.clone()),
                _ => Reply::Absent,
            }),
            Request::Have(hash) => Ok(match self.events.state()?.available(hash, now) {
                Some(b) => {
                    self.check(b)?;
                    Reply::Present(b)
                }
                None => Reply::Absent,
            }),
            Request::DeliveryQuote(hash) => {
                let block = self
                    .events
                    .state()?
                    .available(hash, now)
                    .context("block unavailable")?;
                self.check(block)?;
                Ok(Reply::DeliveryQuote(self.host.sign(DeliveryQuote {
                    block,
                    terms: self.terms(now)?,
                })?))
            }
            Request::Fetch {
                order,
                quote,
                offset,
            } => self.fetch(actor, order, quote, offset, now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Home(PathBuf);
    impl Home {
        fn new() -> Result<Self> {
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
