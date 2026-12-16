//! Explicit paid purchases. Keep the order and verified claim until settlement.
use super::*;
pub use funding::{Limit, Lines, Usage};
pub use inventory::paid::*;

pub struct Account<'a, S> {
    pub network: &'a Authority,
    pub payer: &'a S,
    pub pins: Accounts,
    pub purpose: Address,
}

impl<S: Signer> Account<'_, S> {
    /// Sign only after checking the selected seller and wanted block.
    pub fn approve(
        &self,
        seller: Credential,
        block: Block,
        quote: Signed<DeliveryQuote>,
        session: Id,
        ceiling: u64,
    ) -> Result<Signed<Order>> {
        quote.verify(seller)?;
        let terms = &quote.body.terms;
        ensure!(
            quote.body.block == block
                && terms.expires > now()?
                && terms.payout == seller
                && (1..=ceiling).contains(&terms.price)
                && matches!(block.bytes, 4096 | 262144),
            "unapproved block purchase"
        );
        let order = self.payer.sign(Order {
            session,
            ceiling,
            quote: Quote(quote),
        })?;
        order.verify(self.payer.credential())?;
        Ok(order)
    }

    /// The same purpose and cap must be supplied on every retry.
    pub fn reserve(&self, order: Signed<Order>, cap: u64) -> Result<Funded> {
        let seller = order.body.quote.0.issuer;
        order.verify(self.payer.credential())?;
        let terms = self.pins.terms(&order)?;
        let mut channel = self.authorize(cap)?;
        ensure!(order.body.quote.expires() > now()?, "expired order");
        let funds = channel.call(
            Pattern::Command,
            &AccountRequest::Allocate(self.purpose, Box::new(terms)),
        )?;
        let funded = Funded {
            request: order,
            funds,
        };
        funded.check(self.pins, self.payer.credential(), seller)?;
        Ok(funded)
    }

    /// Reopening a budget after a lost reply cannot change its cap.
    pub fn authorize(&self, cap: u64) -> Result<client::RoutedChannel> {
        let mut channel = self
            .network
            .channel(self.payer, self.pins.custodian, "payment/1")?;
        let limit = Limit {
            payer: self.payer.id(),
            purpose: self.purpose,
            cap,
        };
        let signed: Signed<Limit> =
            channel.call(Pattern::Command, &AccountRequest::Limit(limit))?;
        signed.verify(self.pins.custodian)?;
        ensure!(signed.body == limit, "wrong spending limit");
        Ok(channel)
    }

    pub fn statement(&self) -> Result<(Signed<Usage>, Signed<Lines>)> {
        let (usage, lines): (Signed<Usage>, Signed<Lines>) = self
            .network
            .channel(self.payer, self.pins.custodian, "payment/1")?
            .call(Pattern::Query, &AccountRequest::Statement(self.purpose))?;
        usage.verify(self.pins.custodian)?;
        lines.verify(self.pins.custodian)?;
        ensure!(
            usage.body.limit.payer == self.payer.id()
                && usage.body.limit.purpose == self.purpose
                && lines.body.usage == usage.reference()?,
            "wrong spending statement"
        );
        Ok((usage, lines))
    }

    pub fn release(&self, request: &Signed<Order>) -> Result<()> {
        request.verify(self.payer.credential())?;
        let order = self.pins.terms(request)?.order;
        self.network
            .channel(self.payer, self.pins.custodian, "payment/1")?
            .call(Pattern::Command, &AccountRequest::Release(order))
    }
}
impl<F: FnMut(Pattern, Request) -> Result<Reply>> ArchiveClient<F> {
    /// Verify the complete block before asking for a separate receipt signature.
    pub fn receive(
        &mut self,
        pins: Accounts,
        payer: &impl Signer,
        funded: Funded,
    ) -> Result<(Vec<u8>, Claim)> {
        ensure!(payer.id() == self.actor, "wrong payer");
        let order = funded.check(pins, payer.credential(), self.provider)?;
        let quote = &funded.request.body.quote;
        ensure!(quote.expires() > (self.clock)()?, "expired order");
        let (bytes, dispatch) =
            self.read_parts(order, &quote.0, |offset| Request::FundedFetch {
                funded: Box::new(funded.clone()),
                offset,
            })?;
        funded.verify_dispatch(pins, &dispatch)?;
        let ack = payer.sign(Ack {
            dispatch: dispatch.reference()?,
            item: quote.item(),
        })?;
        let claim = Claim {
            funded,
            dispatch,
            ack,
        };
        claim.instruction(pins)?;
        Ok((bytes, claim))
    }

    pub fn settle(&mut self, pins: Accounts, claim: &Claim) -> Result<Settlement> {
        ensure!(
            claim.funded.request.issuer.id == self.actor && claim.dispatch.issuer == self.provider,
            "wrong settlement parties"
        );
        claim.instruction(pins)?;
        let Reply::Settled(result) = self.call(Request::Settle(Box::new(claim.clone())))? else {
            anyhow::bail!("missing posting")
        };
        result.check(pins, claim)?;
        Ok(*result)
    }
}
