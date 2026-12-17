//! Keep the request, signed approval, funded order and verified claim in
//! durable host storage before the next network operation at each step.
use super::*;
use inventory::graph as g;
use paid::{Account, Accounts, Settlement};

impl<S: Signer> Account<'_, S> {
    pub fn approve_graph(
        &self,
        seller: Credential,
        wanted: &g::Request,
        quote: Signed<g::Quote>,
    ) -> Result<Signed<g::Approval>> {
        quote.verify(seller)?;
        quote.body.check()?;
        wanted.live(now()?)?;
        ensure!(
            quote.body.request == *wanted
                && wanted.buyer == self.payer.credential()
                && seller.id != self.payer.id(),
            "unapproved graph quote"
        );
        let approved = self.payer.sign(g::Approval(quote))?;
        g::terms(self.pins, &approved)?;
        Ok(approved)
    }

    pub fn reserve_graph(&self, approval: Signed<g::Approval>, cap: u64) -> Result<g::Funded> {
        let terms = g::terms(self.pins, &approval)?;
        ensure!(terms.payer == self.payer.credential(), "unrelated payer");
        approval.body.0.body.request.live(now()?)?;
        let seller = terms.payee;
        let funds = self.authorize(cap)?.call(
            Pattern::Command,
            &paid::AccountRequest::Allocate(self.purpose, Box::new(terms)),
        )?;
        let funded = g::Funded { approval, funds };
        funded.check(self.pins, self.payer.credential(), seller)?;
        Ok(funded)
    }

    pub fn release_graph(&self, approval: &Signed<g::Approval>) -> Result<()> {
        approval.verify(self.payer.credential())?;
        let order = g::terms(self.pins, approval)?.order;
        self.network
            .channel(self.payer, self.pins.custodian, "payment/1")?
            .call(Pattern::Command, &paid::AccountRequest::Release(order))
    }
}

impl<F: FnMut(Pattern, Request) -> Result<Reply>> ArchiveClient<F> {
    pub fn graph_quote(&mut self, request: &g::Request) -> Result<Signed<g::Quote>> {
        ensure!(request.buyer.id == self.actor, "wrong graph buyer");
        request.live((self.clock)()?)?;
        let Reply::GraphQuoteV1(quote) = self.call(Request::GraphQuoteV1(request.clone()))? else {
            anyhow::bail!("missing graph quote")
        };
        quote.verify(self.provider)?;
        quote.body.check()?;
        ensure!(quote.body.request == *request, "different graph request");
        request.live((self.clock)()?)?;
        Ok(*quote)
    }

    /// Replay the exact reservation to recover a lost acceptance, including
    /// after expiry. The acceptance says what was promised at that instant.
    pub fn graph_accept(
        &mut self,
        pins: Accounts,
        funded: &g::Funded,
    ) -> Result<Signed<g::Receipt>> {
        let buyer = funded.approval.issuer;
        ensure!(buyer.id == self.actor, "wrong graph buyer");
        let quote = funded.check(pins, buyer, self.provider)?;
        let Reply::GraphAcceptedV1(receipt) =
            self.call(Request::GraphAcceptV1(Box::new(funded.clone())))?
        else {
            anyhow::bail!("missing graph receipt")
        };
        receipt.verify(self.provider)?;
        ensure!(
            receipt.body.reservation == funded.funds.reference()?
                && receipt.body.accepted < quote.request.deadline
                && receipt.body.accepted <= (self.clock)()?,
            "unrelated graph acceptance"
        );
        Ok(receipt)
    }

    fn graph_block(&mut self, operation: Id, hash: Address) -> Result<Vec<u8>> {
        let mut data = vec![];
        let mut size = None;
        loop {
            let expected = data.len() as u32;
            let Reply::GraphPartV1 {
                block,
                offset,
                bytes,
            } = self.call(Request::GraphPartV1 {
                operation,
                hash,
                offset: expected,
            })?
            else {
                anyhow::bail!("missing graph part")
            };
            ensure!(
                block.hash == hash
                    && *size.get_or_insert(block.bytes) == block.bytes
                    && offset == expected
                    && bytes.len() == block.part(offset)?,
                "wrong graph part"
            );
            data.extend(bytes);
            if data.len() == block.bytes as usize {
                ensure!(Address::of(&data) == hash, "damaged graph object {hash}");
                return Ok(data);
            }
        }
    }

    /// For a seed the cache supplies the publisher's original encrypted
    /// inventory. For a delivery retain verified blocks here across retries.
    pub fn verify_graph(
        &mut self,
        pins: Accounts,
        payer: &impl Signer,
        funded: &g::Funded,
        receipt: &Signed<g::Receipt>,
        cache: &dyn Cache,
    ) -> Result<g::Claim> {
        let quote = funded.check(pins, payer.credential(), self.provider)?;
        let request = &quote.request;
        receipt.verify(self.provider)?;
        ensure!(
            payer.id() == self.actor
                && receipt.body.reservation == funded.funds.reference()?
                && receipt.body.accepted < request.deadline
                && receipt.body.accepted <= (self.clock)()?,
            "wrong graph receipt"
        );
        let verified = request.verify(|hash| {
            if let Some(bytes) = cache.get(hash)?
                && Address::of(&bytes) == hash
            {
                return Ok(bytes);
            }
            ensure!(
                !matches!(request.selection, g::Selection::Seed { .. }),
                "missing original object {hash}"
            );
            let bytes = self.graph_block(request.operation, hash)?;
            cache.put(hash, &bytes)?;
            Ok(bytes)
        })?;
        ensure!(
            verified.inventory == quote.inventory,
            "unmatched graph inventory"
        );
        let ack = payer.sign(g::Ack(receipt.reference()?))?;
        let claim = g::Claim {
            funded: funded.clone(),
            receipt: receipt.clone(),
            ack,
        };
        claim.instruction(pins)?;
        Ok(claim)
    }

    pub fn settle_graph(&mut self, pins: Accounts, claim: &g::Claim) -> Result<Settlement> {
        claim.instruction(pins)?;
        ensure!(
            claim.ack.issuer.id == self.actor && claim.receipt.issuer == self.provider,
            "wrong settlement parties"
        );
        let Reply::Settled(result) = self.call(Request::GraphSettleV1(Box::new(claim.clone())))?
        else {
            anyhow::bail!("missing graph posting")
        };
        claim.check(pins, &result)?;
        Ok(*result)
    }
}
