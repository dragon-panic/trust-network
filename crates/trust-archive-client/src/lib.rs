//! Direct purchasing by hash. The default buyer accepts only zero-price terms.
mod free;
mod graph_orders;
pub use free::FreeOrders;
pub mod paid;
use anyhow::{Context, Result, ensure};
use client::{
    Authority,
    activity::{Category, Direction, Operation, Outcome, Recipient, Scope},
};
use crypto::{Address, Credential, Id, Signed, Signer};
pub use inventory::graph;
pub use inventory::market::*;
use protocol::{Pattern, profiles::ARCHIVE};
use std::collections::BTreeMap;
use types::now;

pub struct ArchiveClient<F> {
    actor: Id,
    provider: Credential,
    exchange: F,
    orders: Option<FreeOrders>,
    clock: Box<dyn Fn() -> Result<u64> + Send + Sync>,
}

pub fn open<S: Signer>(
    network: &Authority,
    actor: &S,
    provider: Credential,
) -> Result<ArchiveClient<impl FnMut(Pattern, Request) -> Result<Reply> + use<S>>> {
    let mut channel = network.channel(actor, provider, ARCHIVE)?;
    let trace = network.trace().clone();
    Ok(ArchiveClient::new(
        actor.id(),
        provider,
        move |pattern, request| {
            // These are individual authenticated replies. Only the caller of
            // buy sees a complete, hash-checked block after the last part.
            let (operation, category) = match &request {
                Request::DeliveryQuote(_) => (Operation::Quote, Category::Identifier),
                Request::Fetch { .. } => (Operation::Fetch, Category::Statement),
                _ => return channel.call(pattern, &request),
            };
            let attempt = trace.attempt(operation, Recipient::Archive(provider.id), Scope::Session);
            let result = channel
                .call_with_dispatch(pattern, &request, || attempt.sent(Direction::Out, category));
            match (&result, operation) {
                (Ok(Reply::DeliveryQuote(_)), Operation::Quote) => {
                    attempt.access(Direction::In, Category::Statement);
                    attempt.finish(Outcome::Acknowledged);
                }
                (Ok(Reply::Part { .. }), Operation::Fetch) => {
                    attempt.access(Direction::In, Category::Block);
                    attempt.finish(Outcome::Acknowledged);
                }
                (Err(e), _) if e.is::<transport::Refusal>() => attempt.finish(Outcome::Refused),
                _ => attempt.finish(Outcome::Unknown),
            }
            result
        },
    ))
}

pub fn channel<R: std::io::Read, W: std::io::Write>(
    actor: Id,
    provider: Credential,
    channel: &mut transport::Channel<R, W>,
) -> ArchiveClient<impl FnMut(Pattern, Request) -> Result<Reply> + '_> {
    ArchiveClient::new(actor, provider, move |pattern, request| {
        channel.call(pattern, &request)
    })
}

impl<F: FnMut(Pattern, Request) -> Result<Reply>> ArchiveClient<F> {
    pub fn new(actor: Id, provider: Credential, exchange: F) -> Self {
        Self {
            actor,
            provider,
            exchange,
            orders: None,
            clock: Box::new(now),
        }
    }
    pub fn with_clock(mut self, clock: impl Fn() -> Result<u64> + Send + Sync + 'static) -> Self {
        self.clock = Box::new(clock);
        self
    }
    fn call(&mut self, request: Request) -> Result<Reply> {
        let pattern = match &request {
            Request::GraphQuoteV1(_)
            | Request::StorageQuote(_)
            | Request::ManifestV1(_)
            | Request::CoverageV1(_)
            | Request::RangeV1(_)
            | Request::Have(_)
            | Request::StockQuote(_)
            | Request::DeliveryQuote(_)
            | Request::Status(_) => Pattern::Query,
            _ => Pattern::Command,
        };
        (self.exchange)(pattern, request)
    }

    pub fn track(&mut self, hint: &protocol::directory::TrackerHint) -> Result<()> {
        ensure!(
            matches!(self.call(Request::TrackV1(Box::new(hint.clone())))?,
            Reply::TrackingV1(id) if id == hint.primary),
            "unconfirmed tracker context"
        );
        Ok(())
    }

    pub fn track_root(&mut self, root: Address) -> Result<()> {
        ensure!(
            matches!(self.call(Request::TrackRootV1(root))?,Reply::TrackingRootV1(h) if h==root),
            "unconfirmed manifest disclosure"
        );
        Ok(())
    }

    pub fn describe_resource(&mut self, segment: &Segment) -> Result<()> {
        let expected = segment.reference()?;
        ensure!(
            matches!(self.call(Request::DescribeResourceV1(segment.clone()))?,Reply::Described(id) if id==expected),
            "unconfirmed resource segment"
        );
        Ok(())
    }
    pub fn describe(&mut self, group: &Group) -> Result<()> {
        group.check()?;
        ensure!(
            matches!(self.call(Request::Describe(group.clone()))?,
            Reply::Described(id) if id == group.id),
            "unconfirmed group"
        );
        Ok(())
    }

    pub fn manifest_quote(&mut self, hash: Address) -> Result<Signed<DeliveryQuote>> {
        let quote = self.delivery_quote(hash, Request::ManifestV1(hash))?;
        free::check_manifest(&quote.body)?;
        Ok(quote)
    }

    pub fn coverage(
        &mut self,
        path: &VerifiedNode,
        offer: Address,
    ) -> Result<Option<ManifestStock>> {
        match self.call(Request::CoverageV1(path.path().clone()))? {
            Reply::Absent => Ok(None),
            Reply::CoverageV1(stock) => {
                stock.check(path, offer)?;
                Ok(Some(stock))
            }
            _ => anyhow::bail!("expected manifest stock"),
        }
    }

    pub fn range_stock(
        &mut self,
        range: &VerifiedRange,
        offer: Address,
    ) -> Result<Option<RangeStock>> {
        match self.call(Request::RangeV1(range.range()))? {
            Reply::Absent => Ok(None),
            Reply::RangeV1(stock) => {
                stock.check(range, offer)?;
                Ok(Some(stock))
            }
            _ => anyhow::bail!("expected range stock"),
        }
    }

    pub fn have(&mut self, hash: Address) -> Result<Option<Block>> {
        match self.call(Request::Have(hash))? {
            Reply::Absent => Ok(None),
            Reply::Present(block) if block.hash == hash => {
                block.check()?;
                Ok(Some(block))
            }
            _ => anyhow::bail!("invalid presence response"),
        }
    }

    pub fn quote(&mut self, hash: Address) -> Result<Signed<DeliveryQuote>> {
        self.delivery_quote(hash, Request::DeliveryQuote(hash))
    }

    /// A stock quote binds the seller to local-only dispatch even on retry.
    pub fn stock_quote(&mut self, hash: Address) -> Result<Signed<DeliveryQuote>> {
        let quote = self.delivery_quote(hash, Request::StockQuote(hash))?;
        ensure!(quote.body.supply == Supply::Stock, "expected a stock quote");
        Ok(quote)
    }

    fn delivery_quote(&mut self, hash: Address, request: Request) -> Result<Signed<DeliveryQuote>> {
        let Reply::DeliveryQuote(quote) = self.call(request)? else {
            anyhow::bail!("expected a delivery quote")
        };
        quote.verify(self.provider)?;
        quote.body.block.check()?;
        ensure!(
            quote.body.block.hash == hash && quote.body.terms.expires > (self.clock)()?,
            "unrelated or expired delivery quote"
        );
        Ok(quote)
    }

    /// Reuse the order and quote for a retry. Only release a fully verified block.
    pub fn fetch(
        &mut self,
        order: Id,
        quote: &Signed<DeliveryQuote>,
    ) -> Result<(Vec<u8>, Signed<Dispatch>)> {
        quote.verify(self.provider)?;
        let block = quote.body.block;
        block.check()?;
        ensure!(
            quote.body.terms.price == 0 && quote.body.terms.expires > (self.clock)()?,
            "unapproved delivery terms"
        );
        self.read_parts(order, quote, |offset| Request::Fetch {
            order,
            quote: quote.clone(),
            offset,
        })
    }

    fn read_parts(
        &mut self,
        order: Id,
        quote: &Signed<DeliveryQuote>,
        request: impl Fn(u32) -> Request,
    ) -> Result<(Vec<u8>, Signed<Dispatch>)> {
        let block = quote.body.block;
        let reference = quote.reference()?;
        let mut data = Vec::with_capacity(block.bytes as usize);
        let mut evidence = None;
        loop {
            let expected = data.len() as u32;
            let Reply::Part {
                dispatch,
                offset,
                bytes,
            } = self.call(request(expected))?
            else {
                anyhow::bail!("missing delivery part")
            };
            dispatch.verify(self.provider)?;
            let d = &dispatch.body;
            ensure!(
                d.buyer == self.actor
                    && d.order == order
                    && d.quote == reference
                    && d.block == block
                    && d.served < quote.body.terms.expires
                    && d.served <= (self.clock)()?
                    && evidence.as_ref().is_none_or(|last| last == &dispatch),
                "unrelated dispatch"
            );
            ensure!(
                offset == expected && bytes.len() == block.part(offset)?,
                "incorrect delivery part"
            );
            data.extend(bytes);
            if data.len() == block.bytes as usize {
                ensure!(
                    Address::of(&data) == block.hash,
                    "corrupt block {}",
                    block.hash
                );
                return Ok((data, dispatch));
            }
            evidence = Some(dispatch);
        }
    }

    pub fn storage_quote(&mut self, desired: &Retention) -> Result<Signed<StorageQuote>> {
        desired.bytes()?;
        ensure!(
            desired.customer == self.actor && desired.through > (self.clock)()?,
            "invalid retention request"
        );
        let Reply::StorageQuote(quote) = self.call(Request::StorageQuote(desired.clone()))? else {
            anyhow::bail!("expected retention quote")
        };
        quote.verify(self.provider)?;
        ensure!(
            quote.body.retention == *desired && quote.body.terms.expires > (self.clock)()?,
            "changed or expired retention terms"
        );
        Ok(quote)
    }

    /// Use the same deposit ID and sorted inventory to recover after a lost reply.
    /// Each receipt covers at most BATCH blocks and binds its exact subset.
    pub fn retain(
        &mut self,
        deposit: Id,
        blocks: &[Block],
        through: u64,
        mut read: impl FnMut(Address) -> Result<Vec<u8>>,
    ) -> Result<Vec<Signed<Receipt>>> {
        ensure!(
            !blocks.is_empty() && blocks.windows(2).all(|p| p[0].hash < p[1].hash),
            "expected distinct sorted blocks"
        );
        for b in blocks {
            b.check()?;
        }
        let mut receipts = Vec::new();
        for (index, batch) in blocks.chunks(BATCH).enumerate() {
            let agreement = if index == 0 {
                deposit
            } else {
                Id::for_obligation(Address::of(&serde_json::to_vec(&(
                    "archive/batch/1",
                    deposit,
                    index,
                ))?))
            };
            let wanted = Retention {
                agreement,
                customer: self.actor,
                through,
                blocks: batch.to_vec(),
            };
            let progress = self.call(Request::Status(agreement))?;
            let quote = match progress {
                Reply::Inventory(receipt) => {
                    Receipt::check(&receipt, self.provider, &wanted)?;
                    receipts.push(receipt);
                    continue;
                }
                Reply::StorageQuote(q) => q,
                Reply::Absent => self.storage_quote(&wanted)?,
                _ => anyhow::bail!("invalid agreement status"),
            };
            quote.verify(self.provider)?;
            ensure!(
                quote.body.retention == wanted && quote.body.terms.price == 0,
                "unapproved retention terms"
            );
            let reference = quote.reference()?;
            let Reply::Staging { missing } = self.call(Request::Accept(quote))? else {
                anyhow::bail!("expected staging inventory")
            };
            ensure!(
                missing.len() <= batch.len() && missing.windows(2).all(|p| p[0] < p[1]),
                "invalid missing set"
            );
            for hash in missing {
                let block = wanted.block(hash)?;
                let bytes = read(hash)?;
                ensure!(Block::of(&bytes)? == block, "incorrect upload bytes");
                for (part, chunk) in bytes.chunks(PART).enumerate() {
                    ensure!(
                        matches!(
                            self.call(Request::Put {
                                agreement,
                                hash,
                                offset: (part * PART) as u32,
                                bytes: chunk.to_vec()
                            })?,
                            Reply::Stored
                        ),
                        "upload rejected"
                    );
                }
            }
            let Reply::Inventory(receipt) = self.call(Request::Finish(agreement))? else {
                anyhow::bail!("retention not confirmed")
            };
            Receipt::check(&receipt, self.provider, &wanted)?;
            ensure!(receipt.body.quote == reference, "wrong retention quote");
            receipts.push(receipt);
        }
        Ok(receipts)
    }

    pub fn deposit(
        &mut self,
        id: Id,
        blobs: &BTreeMap<Address, Vec<u8>>,
        through: u64,
    ) -> Result<Vec<Signed<Receipt>>> {
        let blocks = blobs
            .iter()
            .map(|(key, bytes)| {
                let block = Block::of(bytes)?;
                ensure!(block.hash == *key, "wrong deposit hash");
                Ok(block)
            })
            .collect::<Result<Vec<_>>>()?;
        self.retain(id, &blocks, through, |key| {
            blobs.get(&key).cloned().context("missing local block")
        })
    }
}

/// Directory responses are leads. A buyer still checks the selected provider's
/// registration, stock and current quote on its own authenticated circuit.
pub struct Candidates {
    pub offers: Vec<Availability>,
    pub complete: bool,
}

/// Each mask is scoped to the verified publisher, key and exclusive deadline.
pub struct GroupOffer {
    pub provider: Id,
    pub coverage: Coverage,
    pub expires: u64,
}

pub fn discover_group(
    directory: &mut client::directory::DirectoryClient<'_>,
    group: &Group,
    page_limit: usize,
) -> Result<(Vec<GroupOffer>, bool)> {
    group.check()?;
    ensure!((1..=16).contains(&page_limit), "invalid page limit");
    let mut offers = vec![];
    let mut complete = true;
    let mut after = None;
    for _ in 0..page_limit {
        let page = directory.lookup(group.id, after)?;
        complete &= page.complete;
        for signed in page.records {
            if signed.body.id == Id::for_obligation(group.id)
                && let Some(value) = signed.body.value
                && let Ok(coverage) = serde_json::from_slice::<Coverage>(&value)
                && coverage.check(group).is_ok()
            {
                offers.push(GroupOffer {
                    provider: signed.issuer.id,
                    coverage,
                    expires: signed.body.expires,
                });
            }
        }
        after = page.next;
        if after.is_none() {
            return Ok((offers, complete));
        }
    }
    Ok((offers, false))
}

pub fn discover(
    directory: &mut client::directory::DirectoryClient<'_>,
    hash: Address,
    page_limit: usize,
) -> Result<Candidates> {
    ensure!(
        (1..=16).contains(&page_limit),
        "expected one to sixteen directory pages"
    );
    let mut result = Candidates {
        offers: vec![],
        complete: true,
    };
    let key = availability_key(hash);
    let mut after = None;
    for _ in 0..page_limit {
        let page = directory.lookup(key, after)?;
        result.complete &= page.complete;
        for signed in page.records {
            if let Some(bytes) = signed.body.value
                && let Ok(ad) = serde_json::from_slice::<Availability>(&bytes)
                && ad.hash == hash
                && ad.provider == signed.issuer.id
                && signed.body.id == Id::for_obligation(key)
                && !result.offers.contains(&ad)
            {
                result.offers.push(ad);
            }
        }
        after = page.next;
        if after.is_none() {
            return Ok(result);
        }
    }
    result.complete = false;
    Ok(result)
}

/// Start a fresh purchase. For a retryable read use [FreeOrders::buy_advertised].
pub fn buy_advertised(
    network: &Authority,
    buyer: &impl Signer,
    ad: &Availability,
) -> Result<Vec<u8>> {
    FreeOrders::temporary()?.buy_advertised(network, buyer, ad)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto::Wallet;
    use protocol::Session;
    #[test]
    fn an_upstream_must_sign_for_stock_and_return_the_exact_bytes() -> Result<()> {
        let actor = Id::new()?;
        let seller = Wallet::new()?;
        let block = Block::of(b"apple")?;
        let quote = |supply| {
            seller.sign(DeliveryQuote {
                block,
                supply,
                terms: Terms {
                    offer: Address::of(b"sample"),
                    payout: seller.credential(),
                    price: 0,
                    expires: u64::MAX,
                },
            })
        };
        let mut client = ArchiveClient::new(actor, seller.credential(), |_, req| match req {
            Request::StockQuote(_) => Ok(Reply::DeliveryQuote(quote(Supply::OnDemand)?)),
            Request::Fetch {
                order,
                quote,
                offset,
            } => Ok(Reply::Part {
                dispatch: seller.sign(Dispatch {
                    buyer: actor,
                    order,
                    block,
                    quote: quote.reference()?,
                    served: 1,
                })?,
                offset,
                bytes: b"peach".to_vec(),
            }),
            _ => unreachable!(),
        });
        assert!(client.stock_quote(block.hash).is_err());
        let err = client
            .fetch(Id::new()?, &quote(Supply::Stock)?)
            .unwrap_err();
        assert!(err.to_string().contains("corrupt block"));
        Ok(())
    }

    #[test]
    fn bounded_encrypted_frames_and_exact_recovered_coverage() -> Result<()> {
        let actor = Id::new()?;
        let host = Wallet::new()?;
        let mut session = Session::server(Id::new()?, [255; 32]);
        let part = vec![255; PART];
        let block = Block::of(&vec![255; BLOCK_LIMIT])?;
        let deposit = Id::new()?;
        let request = Request::Put {
            agreement: deposit,
            hash: block.hash,
            offset: PART as u32,
            bytes: part.clone(),
        };
        let reply = Reply::Part {
            dispatch: host.sign(Dispatch {
                buyer: actor,
                order: deposit,
                quote: block.hash,
                block,
                served: u64::MAX,
            })?,
            offset: PART as u32,
            bytes: part,
        };
        let check = |frame: Vec<u8>| -> Result<()> {
            let mut wire = vec![];
            transport::send(&mut wire, &frame)?;
            assert!(wire.len() <= 1024 * 1024);
            Ok(())
        };
        check(session.request(Pattern::Command, &request)?)?;
        check(session.reply(u64::MAX, Pattern::Command, Ok::<_, String>(reply))?)?;
        let mut blocks = (0..4096u32)
            .map(|i| Block {
                hash: Address::of(&i.to_be_bytes()),
                bytes: BLOCK_LIMIT as u32,
            })
            .collect::<Vec<_>>();
        blocks.sort_by_key(|b| b.hash);
        let mut agreed = BTreeMap::<Id, Signed<StorageQuote>>::new();
        let mut done = BTreeMap::new();
        let mut lost = true;
        let mut client = ArchiveClient::new(actor, host.credential(), |pattern, request| {
            check(session.request(pattern, &request)?)?;
            let response = match request {
                Request::StorageQuote(retention) => {
                    Reply::StorageQuote(host.sign(StorageQuote {
                        retention,
                        terms: Terms {
                            offer: block.hash,
                            payout: host.credential(),
                            price: 0,
                            expires: u64::MAX,
                        },
                    })?)
                }
                Request::Status(id) => done
                    .get(&id)
                    .cloned()
                    .map(Reply::Inventory)
                    .unwrap_or(Reply::Absent),
                Request::Accept(q) => {
                    assert!(agreed.insert(q.body.retention.agreement, q).is_none());
                    Reply::Staging { missing: vec![] }
                }
                Request::Finish(id) => {
                    let q = &agreed[&id];
                    let inventory = q.body.retention.clone();
                    let receipt = host.sign(Receipt {
                        quote: q.reference()?,
                        bytes: inventory.bytes()?,
                        inventory,
                    })?;
                    done.insert(id, receipt.clone());
                    if std::mem::take(&mut lost) {
                        anyhow::bail!("lost finalization reply")
                    }
                    Reply::Inventory(receipt)
                }
                _ => unreachable!(),
            };
            check(session.reply(u64::MAX, pattern, Ok::<_, String>(&response))?)?;
            Ok(response)
        });
        assert!(
            client
                .retain(deposit, &blocks, u64::MAX, |_| unreachable!())
                .is_err()
        );
        let receipts = client.retain(deposit, &blocks, u64::MAX, |_| unreachable!())?;
        assert_eq!(receipts.len(), 8);
        assert!(
            receipts
                .iter()
                .flat_map(|r| &r.body.inventory.blocks)
                .eq(&blocks)
        );
        Ok(())
    }
}

mod pool;
pub use pool::{Cache, Pool};
