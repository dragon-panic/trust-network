//! Explicit, stock-only Archive access for a member's indexed screening.
//! The local operator supplies a circuit. A playback worker needs no wallet,
//! contact list or spending authority.
use super::{Playback, Screening, Source};
use crate::media::{Selection, membership::Pass};
use anyhow::{Context, Result, ensure};
use cas::Blocks;
use crypto::{Address, Credential, Id, Signed};
use market::{ArchiveClient, DeliveryQuote, Reply, Request, Supply};
use protocol::Pattern;
use service_host::Network;
use std::{cell::RefCell, io::Write, path::PathBuf};

pub struct Access<'a> {
    pub pins: &'a Network,
    pub viewer: Credential,
    pub pass: &'a Pass,
    pub provider: Credential,
}

struct Stock<F> {
    cache: Blocks,
    provider: Credential,
    orders: PathBuf,
    through: u64,
    buyer: RefCell<ArchiveClient<F>>,
}

impl<F: FnMut(Pattern, Request) -> Result<Reply>> Source for Stock<F> {
    fn fetch(&self, hash: Address) -> Result<Vec<u8>> {
        ensure!(types::now()? <= self.through, "expired membership");
        if self.cache.contains(hash)? {
            return self.cache.get(hash);
        }
        let mut buyer = self.buyer.borrow_mut();
        let folder = self.orders.join(hash.to_string());
        std::fs::create_dir_all(&folder)?;
        let intent = folder.join("order");
        let (order, quote): (Id, Signed<DeliveryQuote>) = if intent.try_exists()? {
            store::load(&intent)?
        } else {
            let quote = buyer.stock_quote(hash)?;
            ensure!(
                quote.body.terms.price == 0,
                "paid Archive delivery disabled"
            );
            let request = (Id::new()?, quote);
            store::save(&intent, &request)?;
            request
        };
        quote.verify(self.provider)?;
        ensure!(
            quote.body.block.hash == hash && quote.body.supply == Supply::Stock,
            "different Archive order"
        );
        ensure!(
            types::now()? < quote.body.terms.expires,
            "expired Archive order with unknown outcome"
        );
        let (bytes, dispatch) = buyer
            .fetch(order, &quote)
            .context("unknown Archive outcome, retry the saved order")?;
        store::save(&folder.join("dispatch"), &dispatch)?;
        ensure!(types::now()? <= self.through, "expired membership");
        self.cache.put(hash, &bytes)?;
        Ok(bytes)
    }
}

impl Screening<'_> {
    pub fn play_network(
        &self,
        access: Access<'_>,
        exchange: impl FnMut(Pattern, Request) -> Result<Reply>,
        selection: &Selection,
        pipe: impl Write,
    ) -> Result<Playback> {
        access.pass.verify(access.pins, self.member)?;
        let purchase = &access.pass.purchase;
        let offer = &purchase.offer;
        ensure!(
            purchase.accepted.issuer == access.viewer
                && self.publisher == offer.issuer
                && self.edition.reference()? == offer.body.edition
                && self.edition.body.root == offer.body.root
                && self.edition.body.logical_bytes == offer.body.logical_bytes,
            "unrelated screening pass"
        );
        ensure!(types::now()? <= offer.body.through, "expired membership");
        let source = Stock {
            cache: Blocks::at(&self.session.join("blocks")),
            provider: access.provider,
            orders: self
                .session
                .join("orders")
                .join(self.member.to_string())
                .join(access.provider.id.to_string()),
            through: offer.body.through,
            buyer: RefCell::new(ArchiveClient::new(self.member, access.provider, exchange)),
        };
        self.play(&source, selection, pipe)
    }
}
