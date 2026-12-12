//! An identity function acts on a standing instruction from a production.
//! The delegate accepts a runner's offer only on receipt of the matching signed
//! edition. The runner enforces the shared grant budget at the point of order.
use crate::{
    collection::Edition,
    crypto::{Credential, Signed, Wallet},
    orders::{Acceptance, Grant, Terms},
};
use anyhow::{Result, ensure};

pub struct StandingInspection<'a> {
    pub owner: Credential,
    pub runner: Credential,
    pub delegate: &'a Wallet,
    pub grant: &'a Signed<Grant>,
}
impl StandingInspection<'_> {
    pub fn on_release(
        &self,
        edition: &Signed<Edition>,
        offer: &Signed<Terms>,
        now: u64,
    ) -> Result<Signed<Acceptance>> {
        self.grant.verify(self.owner)?;
        edition.verify(self.owner)?;
        offer.verify(self.runner)?;
        offer.body.validate()?;
        ensure!(
            offer.body.owner == self.owner
                && edition.body.collection == offer.body.collection
                && edition.body.root == offer.body.input
                && self.grant.body.input.is_none()
                && now <= offer.body.retry_until,
            "release outside standing instruction"
        );
        self.grant
            .body
            .covers(self.runner.id, self.delegate.credential(), &offer.body, now)?;
        self.delegate.sign(Acceptance {
            offer: offer.reference()?,
        })
    }
}
