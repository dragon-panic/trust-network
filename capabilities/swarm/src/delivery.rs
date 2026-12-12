//! Metered ciphertext delivery. A grant, a funded viewer order and two signed
//! receipts bind the same provider, address, byte count and payout credential.
use super::{Provider, Stored, settlement};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use {
    crypto::{Address, Credential, Id, Signed, Statement, Wallet},
    payment::{Funding, Posting},
    runtime::Network,
};
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Permit {
    pub offer: Address,
    pub agreement: Address,
    pub root: Address,
    pub viewer: Credential,
    pub until: u64,
}
impl Statement for Permit {
    const SCHEMA: &'static str = "swarm/delivery-grant/1";
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quote {
    pub permit: Signed<Permit>,
    pub item: Stored,
}
impl Quote {
    pub fn price(&self, profile: &Signed<Provider>) -> Result<u64> {
        self.permit.verify(profile.issuer)?;
        ensure!(
            self.permit.body.offer == profile.reference()?
                && matches!(self.item.bytes, 4096 | 262144),
            "invalid provider quote"
        );
        (u64::from(self.item.bytes) / 1024)
            .checked_mul(profile.body.credits_per_kib)
            .context("delivery fee overflow")
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub session: Id,
    pub quote: Quote,
}
impl Statement for Order {
    const SCHEMA: &'static str = "swarm/block-order/1";
}
pub fn terms(lab: &Network, profile: &Signed<Provider>, order: &Signed<Order>) -> Result<Funding> {
    profile.verify(profile.issuer)?;
    let q = &order.body.quote;
    order.verify(q.permit.body.viewer)?;
    settlement::funding(
        lab,
        order.reference()?,
        order.issuer,
        profile.body.payout,
        q.price(profile)?,
        q.permit
            .body
            .until
            .checked_add(settlement::CLAIM_WINDOW)
            .context("claim window overflow")?,
    )
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FundedOrder {
    pub request: Signed<Order>,
    pub funds: Signed<Funding>,
}
impl FundedOrder {
    pub fn validate(&self, lab: &Network, profile: &Signed<Provider>) -> Result<()> {
        self.funds.verify(lab.attachment.role("payment")?)?;
        ensure!(
            self.funds.body == terms(lab, profile, &self.request)?,
            "funding does not match delivery order"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dispatch {
    pub request: Address,
    pub reservation: Address,
    pub item: Stored,
    pub served: u64,
}
impl Statement for Dispatch {
    const SCHEMA: &'static str = "swarm/block-dispatched/1";
}
impl FundedOrder {
    pub fn check_dispatch(
        &self,
        profile: &Signed<Provider>,
        dispatch: &Signed<Dispatch>,
    ) -> Result<()> {
        dispatch.verify(profile.issuer)?;
        let d = &dispatch.body;
        ensure!(
            d.request == self.request.reference()?
                && d.reservation == self.funds.reference()?
                && d.item == self.request.body.quote.item
                && d.served < self.request.body.quote.permit.body.until,
            "dispatch differs from funded order"
        );
        Ok(())
    }
}
#[derive(Serialize, Deserialize)]
pub struct Parcel {
    pub dispatch: Signed<Dispatch>,
    pub bytes: Vec<u8>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ack {
    pub dispatch: Address,
    pub item: Stored,
}
impl Statement for Ack {
    const SCHEMA: &'static str = "swarm/block-verified/1";
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    pub provider: Signed<Provider>,
    pub order: FundedOrder,
    pub dispatch: Signed<Dispatch>,
    pub ack: Signed<Ack>,
}
impl Evidence {
    pub fn clear(&self, lab: &Network) -> Result<Signed<Posting>> {
        self.clear_as(lab, &lab.wallet("clearer")?)
    }
    pub(crate) fn file(
        &self,
        lab: &Network,
        viewer: &Wallet,
        peer: &[std::ffi::OsString],
    ) -> Result<Signed<Posting>> {
        if lab.access.is_some() {
            let posting: Signed<Posting> =
                crate::decisions::Decision::ClearDelivery(Box::new(self.clone()))
                    .via(lab, viewer, peer)?;
            return self.check_posting(posting);
        }
        let default;
        let peer = if peer.is_empty() {
            default = [
                std::env::current_exe()?
                    .with_file_name("trust-share")
                    .into_os_string(),
                "serve".into(),
                lab.path.clone().into_os_string(),
            ];
            &default[..]
        } else {
            peer
        };
        let f = &self.order.funds;
        let posting: Signed<Posting> = transport::with_channel(
            peer,
            lab.attachment.role("network")?.id,
            viewer,
            f.body.clearer,
            |channel| {
                channel.call(
                    circuit::Pattern::Command,
                    &Filing::ClearDelivery(Box::new(self.clone())),
                )
            },
        )?;
        self.check_posting(posting)
    }
    fn check_posting(&self, posting: Signed<Posting>) -> Result<Signed<Posting>> {
        let f = &self.order.funds;
        posting.verify(f.body.custodian)?;
        ensure!(
            posting.body.order == f.body.order
                && posting.body.payee == f.body.payee.id
                && posting.body.unit == f.body.unit
                && posting.body.paid == f.body.limit
                && posting.body.released == 0,
            "unexpected delivery posting"
        );
        Ok(posting)
    }
    pub fn clear_as(&self, lab: &Network, clearer: &Wallet) -> Result<Signed<Posting>> {
        self.order.validate(lab, &self.provider)?;
        self.order.check_dispatch(&self.provider, &self.dispatch)?;
        self.ack.verify(self.order.request.issuer)?;
        ensure!(
            self.ack.body.dispatch == self.dispatch.reference()?
                && self.ack.body.item == self.dispatch.body.item,
            "unmatched viewer receipt"
        );
        settlement::post(lab, clearer, &self.order.funds, self.order.funds.body.limit)
    }
}

#[derive(Serialize, Deserialize)]
pub struct Renewal {
    pub pass: crate::membership::Pass,
    pub confirmation: Signed<crate::membership::Confirmation>,
}

pub fn renew(
    lab: &Network,
    viewer: &Wallet,
    pass: crate::membership::Pass,
    provider: &Signed<Provider>,
) -> Result<Signed<Permit>> {
    let confirmation = pass.confirm(lab, viewer)?.context("no credential change")?;
    let root = pass.purchase.offer.body.root;
    let permit: Signed<Permit> = super::service::with_provider(lab, viewer, provider, |link| {
        link.call(
            circuit::Pattern::Command,
            &super::service::Request::Renew(Box::new(Renewal { pass, confirmation })),
        )
    })?;
    permit.verify(provider.issuer)?;
    ensure!(
        permit.body.offer == provider.reference()?
            && permit.body.root == root
            && permit.body.viewer == viewer.credential()
            && permit.body.until > types::now()?,
        "unrelated replacement permit"
    );
    Ok(permit)
}

/// The swarm client sends only the `ClearDelivery` variant of the file service request.
#[derive(Serialize)]
enum Filing {
    ClearDelivery(Box<Evidence>),
}
