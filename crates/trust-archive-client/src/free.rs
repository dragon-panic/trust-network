//! One zero-price order per distinct purchase in a caller's read.
use super::*;
use std::sync::{Arc, Mutex};

type Quote = Signed<DeliveryQuote>;
type Prepare = dyn Fn(Id, &mut dyn FnMut() -> Result<Quote>) -> Result<Quote> + Send + Sync;

/// Reuse one operation ID and quote store across all attempts of a read.
/// Clones share the same instruction. A new read needs a fresh operation ID.
#[derive(Clone)]
pub struct FreeOrders {
    operation: Id,
    prepare: Arc<Prepare>,
}

impl FreeOrders {
    /// The callback must return the original signed quote for an existing order.
    /// For a new order, call the supplied proposal function and atomically save
    /// the first successful proposal before returning it. Never replace it.
    pub fn new(
        operation: Id,
        prepare: impl Fn(Id, &mut dyn FnMut() -> Result<Quote>) -> Result<Quote> + Send + Sync + 'static,
    ) -> Self {
        Self {
            operation,
            prepare: Arc::new(prepare),
        }
    }

    /// Keep quotes in memory for one read without recovery across process exit.
    pub fn temporary() -> Result<Self> {
        let quotes = Mutex::new(BTreeMap::<Id, Quote>::new());
        Ok(Self::new(Id::new()?, move |order, propose| {
            if let Some(quote) = quotes.lock().unwrap().get(&order) {
                return Ok(quote.clone());
            }
            // Let independent suppliers proceed while obtaining a quote.
            let quote = propose()?;
            Ok(quotes.lock().unwrap().entry(order).or_insert(quote).clone())
        }))
    }

    /// Resolve the current route on every attempt, including after restart.
    pub fn buy_advertised(
        &self,
        network: &Authority,
        buyer: &impl Signer,
        ad: &Availability,
    ) -> Result<Vec<u8>> {
        let provider = network.locate(ad.provider, ARCHIVE)?.credential;
        open(network, buyer, provider)?
            .with_orders(self.clone())
            .buy_stock(ad)
    }
}

pub(super) fn check_manifest(body: &DeliveryQuote) -> Result<()> {
    ensure!(
        body.supply == Supply::Stock
            && (8..=inventory::merkle::MAX_NODE_BYTES).contains(&(body.block.bytes as usize)),
        "expected local manifest"
    );
    Ok(())
}

impl<F: FnMut(Pattern, Request) -> Result<Reply>> ArchiveClient<F> {
    /// Attach the saved instruction before the first purchase or retry.
    pub fn with_orders(mut self, orders: FreeOrders) -> Self {
        self.orders = Some(orders);
        self
    }

    pub fn buy(&mut self, hash: Address) -> Result<Vec<u8>> {
        self.purchase(hash, "delivery", |client| client.quote(hash), |_| Ok(()))
    }

    pub fn buy_manifest(&mut self, hash: Address) -> Result<Vec<u8>> {
        let bytes = self.purchase(
            hash,
            "manifest",
            |client| client.delivery_quote(hash, Request::ManifestV1(hash)),
            check_manifest,
        )?;
        inventory::merkle::Node::decode(hash, &bytes)?;
        Ok(bytes)
    }

    /// Check an advertisement on an already authenticated supplier circuit.
    pub fn buy_stock(&mut self, ad: &Availability) -> Result<Vec<u8>> {
        ensure!(ad.provider == self.provider.id, "wrong advertised supplier");
        let block = self
            .have(ad.hash)?
            .context("advertised block unavailable")?;
        let current = self.stock_quote(ad.hash)?;
        let check = |body: &DeliveryQuote| {
            ensure!(
                body.supply == Supply::Stock
                    && body.block == block
                    && body.terms.offer == ad.offer
                    && body.terms.price == 0,
                "advertised terms changed"
            );
            Ok(())
        };
        check(&current.body)?;
        self.purchase(ad.hash, "advertised", |_| Ok(current.clone()), check)
    }

    fn purchase(
        &mut self,
        hash: Address,
        kind: &str,
        quote: impl Fn(&mut Self) -> Result<Quote>,
        check: impl Fn(&DeliveryQuote) -> Result<()>,
    ) -> Result<Vec<u8>> {
        if self.orders.is_none() {
            self.orders = Some(FreeOrders::temporary()?);
        }
        let orders = self.orders.as_ref().unwrap().clone();
        let order = Id::for_obligation(Address::of(&serde_json::to_vec(&(
            "archive/free/1",
            orders.operation,
            self.actor,
            self.provider.id,
            kind,
            hash,
        ))?));
        let selected = (orders.prepare)(order, &mut || {
            let proposal = quote(self)?;
            ensure!(proposal.body.terms.price == 0, "unapproved delivery terms");
            check(&proposal.body)?;
            Ok(proposal)
        })?;
        ensure!(selected.body.block.hash == hash, "unrelated saved quote");
        check(&selected.body)?;
        Ok(self.fetch(order, &selected)?.0)
    }
}
