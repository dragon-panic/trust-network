//! Seed protection changes the stock journal. Deliveries and settlement
//! contend only with the same customer and operation.
use super::*;
use crypto::Credential;
use inventory::graph as g;

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Accepted {
    funded: g::Funded,
    receipt: Signed<g::Receipt>,
    blocks: Vec<Block>,
}

impl Accepted {
    pub(super) fn request(&self) -> &g::Request {
        &self.funded.approval.body.0.body.request
    }
    pub(super) fn through(&self) -> u64 {
        match self.request().selection {
            g::Selection::Seed { through } => through,
            _ => 0,
        }
    }
    pub(super) fn block(&self, hash: Address) -> Option<Block> {
        self.blocks
            .binary_search_by_key(&hash, |b| b.hash)
            .ok()
            .map(|i| self.blocks[i])
    }
    fn retry(&self, funded: &g::Funded) -> Result<Reply> {
        ensure!(&self.funded == funded, "graph order conflict");
        Ok(Reply::GraphAcceptedV1(self.receipt.clone()))
    }
}

#[derive(Serialize, Deserialize)]
enum Update {
    Accepted(Box<Accepted>),
    Posted(Box<(g::Claim, Settlement)>),
}
#[derive(Default)]
struct History {
    accepted: Option<Accepted>,
    posted: Option<(g::Claim, Settlement)>,
}
impl Aggregate for History {
    type Event = Update;
    fn apply(&mut self, event: &Update) {
        match event {
            Update::Accepted(a) => self.accepted = Some(*a.clone()),
            Update::Posted(p) => self.posted = Some(*p.clone()),
        }
    }
}

impl State {
    pub(super) fn seed_end(&self, hash: Address) -> u64 {
        self.seeds
            .values()
            .filter(|a| a.block(hash).is_some())
            .map(Accepted::through)
            .max()
            .unwrap_or(0)
    }
    pub(super) fn committed(&self, actor: Id, now: u64) -> Result<u64> {
        let reserved = self
            .seeds
            .values()
            .filter(|a| a.request().buyer.id == actor && a.through() > now)
            .try_fold(0u64, |n, a| {
                n.checked_add(a.funded.approval.body.0.body.inventory.bytes)
            })
            .context("capacity overflow")?;
        self.agreements
            .values()
            .filter(|a| a.live(now) && a.quote.body.retention.customer == actor)
            .try_fold(reserved, |n, a| {
                n.checked_add(a.quote.body.retention.bytes()?)
                    .context("capacity overflow")
            })
    }
    pub(super) fn seed_blocks(&self, now: u64) -> impl Iterator<Item = Block> + '_ {
        self.seeds
            .values()
            .filter(move |a| a.through() > now)
            .flat_map(|a| a.blocks.iter().copied())
    }
}

impl Market<'_> {
    fn graph_history(&self, buyer: Id, operation: Id) -> Stream<History> {
        Stream::new(
            self.dir
                .join("graph-orders")
                .join(format!("{buyer}-{operation}")),
        )
    }
    fn graph_price(&self, request: &g::Request, inventory: &g::Inventory, now: u64) -> Result<u64> {
        request.live(now)?;
        let sale = self.sale.as_ref().context("graph orders disabled")?;
        let price = match request.selection {
            g::Selection::Seed { through } => {
                ensure!(through - now <= sale.max_term, "seed term exceeds policy");
                sale.seed_price
            }
            _ => sale
                .price
                .checked_mul(u64::from(inventory.leaves))
                .context("graph price overflow")?,
        };
        ensure!(
            price > 0 && price <= request.ceiling,
            "unavailable graph price"
        );
        Ok(price)
    }

    fn graph_stock(&self, state: &State, request: &g::Request, now: u64) -> Result<g::Verified> {
        request
            .verify(|hash| self.check(state.available(hash, now).context("missing graph stock")?))
    }

    pub(super) fn graph_quote(
        &self,
        buyer: Credential,
        request: g::Request,
        now: u64,
    ) -> Result<Reply> {
        ensure!(
            request.buyer == buyer && self.sale.is_some(),
            "unavailable graph quote"
        );
        request.live(now)?;
        let verified = self.graph_stock(self.stock()?.as_ref(), &request, now)?;
        let price = self.graph_price(&request, &verified.inventory, now)?;
        let quote = g::Quote {
            request,
            inventory: verified.inventory,
            price,
        };
        Ok(Reply::GraphQuoteV1(Box::new(self.host.sign(quote)?)))
    }

    pub(super) fn graph_accept(
        &self,
        buyer: Credential,
        funded: g::Funded,
        now: u64,
    ) -> Result<Reply> {
        let sale = self.sale.as_ref().context("graph orders disabled")?;
        let quote = funded.check(sale.pins, buyer, self.host.credential())?;
        let request = &quote.request;
        let key = (buyer.id, request.operation);
        let accept = |state: &State| -> Result<Accepted> {
            ensure!(
                quote.price == self.graph_price(request, &quote.inventory, now)?,
                "changed graph price"
            );
            let verified = self.graph_stock(state, request, now)?;
            ensure!(verified.inventory == quote.inventory, "changed inventory");
            let receipt = self.host.sign(g::Receipt {
                reservation: funded.funds.reference()?,
                accepted: now,
            })?;
            Ok(Accepted {
                funded: funded.clone(),
                receipt,
                blocks: verified
                    .blocks
                    .into_iter()
                    .map(|(hash, bytes)| Block { hash, bytes })
                    .collect(),
            })
        };
        if matches!(request.selection, g::Selection::Seed { .. }) {
            return self.events.decide(|state, _| {
                if let Some(a) = state.seeds.get(&key) {
                    return Ok((None, a.retry(&funded)?));
                }
                ensure!(
                    quote.inventory.bytes
                        <= self
                            .customer_limit
                            .saturating_sub(state.committed(buyer.id, now)?),
                    "retention capacity exceeded"
                );
                let accepted = accept(state)?;
                let reply = accepted.retry(&funded)?;
                Ok((Some(Event::Seeded(Box::new(accepted))), reply))
            });
        }
        self.graph_history(key.0, key.1).decide(|history, _| {
            if let Some(a) = &history.accepted {
                return Ok((None, a.retry(&funded)?));
            }
            let accepted = accept(self.stock()?.as_ref())?;
            let reply = accepted.retry(&funded)?;
            Ok((Some(Update::Accepted(Box::new(accepted))), reply))
        })
    }

    pub(super) fn graph_part(
        &self,
        buyer: Credential,
        operation: Id,
        hash: Address,
        offset: u32,
        now: u64,
    ) -> Result<Reply> {
        let order = self
            .graph_history(buyer.id, operation)
            .state()?
            .accepted
            .context("unknown graph delivery")?;
        ensure!(
            order.request().buyer == buyer && now < order.request().deadline,
            "expired or unrelated graph delivery"
        );
        let block = order.block(hash).context("outside graph order")?;
        let n = block.part(offset)?;
        ensure!(
            self.stock()?.available(hash, now) == Some(block),
            "no longer available"
        );
        let data = self.check(block)?;
        if let Some(policy) = self.sourcing {
            policy.allow_upload(n, now)?;
        }
        Ok(Reply::GraphPartV1 {
            block,
            offset,
            bytes: data[offset as usize..][..n].to_vec(),
        })
    }

    pub(super) fn graph_settle(&self, buyer: Credential, claim: g::Claim) -> Result<Reply> {
        let sale = self.sale.as_ref().context("graph orders disabled")?;
        ensure!(
            claim.ack.issuer == buyer && claim.receipt.issuer == self.host.credential(),
            "wrong graph parties"
        );
        claim.instruction(sale.pins)?;
        let request = &claim.funded.approval.body.0.body.request;
        let stream = self.graph_history(buyer.id, request.operation);
        let history = stream.state()?;
        let posted = |s: &History| -> Result<Option<Reply>> {
            if let Some((c, p)) = &s.posted {
                ensure!(*c == claim, "conflicting graph claim");
                return Ok(Some(Reply::Settled(Box::new(p.clone()))));
            }
            Ok(None)
        };
        if let Some(p) = posted(&history)? {
            return Ok(p);
        }
        let stock = self.stock()?;
        let accepted = history
            .accepted
            .as_ref()
            .or_else(|| stock.seeds.get(&(buyer.id, request.operation)))
            .context("unknown graph operation")?;
        ensure!(
            accepted.funded == claim.funded && accepted.receipt == claim.receipt,
            "unrelated graph acceptance"
        );
        let result = (sale.graph_file)(&claim)?;
        claim.check(sale.pins, &result)?;
        stream.decide(|s, _| {
            if let Some(p) = posted(s)? {
                return Ok((None, p));
            }
            Ok((
                Some(Update::Posted(Box::new((claim.clone(), result.clone())))),
                Reply::Settled(Box::new(result)),
            ))
        })
    }
}
