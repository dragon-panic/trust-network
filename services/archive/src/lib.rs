//! Content-addressed storage and delivery. A provider sees block sizes,
//! hash addresses, authenticated customers and commercial terms.
pub mod market;
pub use inventory::{Inventory, market::*};
pub use market::Market;

use anyhow::{Result, ensure};
use crypto::{Id, Wallet};
use std::{collections::BTreeMap, path::Path};
use store::{Aggregate, Stream};

#[derive(Default)]
struct Limits(BTreeMap<Id, u64>);
impl Aggregate for Limits {
    type Event = (Id, u64);
    fn apply(&mut self, &(id, bytes): &Self::Event) {
        self.0.insert(id, bytes);
    }
}

/// A co-hosted operator can assign retention capacity per customer.
/// All admitted buyers see the same delivery terms.
pub struct Archive<'a> {
    limits: Stream<Limits>,
    host: &'a Wallet,
    root: &'a Path,
}
impl<'a> Archive<'a> {
    pub fn at(root: &'a Path, host: &'a Wallet) -> Self {
        Self {
            limits: Stream::new(root.join(host.id().to_string()).join("capacity")),
            root,
            host,
        }
    }
    pub fn provision(&self, customer: Id, bytes: u64) -> Result<()> {
        self.limits.decide(|_, _| Ok((Some((customer, bytes)), ())))
    }
    pub fn market(&self) -> Market<'_> {
        Market::at(self.root, self.host, u64::MAX)
    }
    pub fn handle(&self, caller: &circuit::Caller, request: Request, now: u64) -> Result<Reply> {
        let market = self.market();
        match &request {
            Request::StorageQuote(r)
            | Request::Accept(crypto::Signed {
                body: StorageQuote { retention: r, .. },
                ..
            }) => {
                let limit = self
                    .limits
                    .state()?
                    .0
                    .get(&r.customer)
                    .copied()
                    .unwrap_or(0);
                ensure!(limit > 0, "no retention capacity");
                market.with_limit(limit).handle(caller, request, now)
            }
            _ => market.handle(caller, request, now),
        }
    }
}
