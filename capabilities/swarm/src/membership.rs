//! A publisher sells edition access once. The key desk can activate an accepted
//! offer from its posting after the publisher has departed.
mod revocation;
use anyhow::{Context, Result, ensure};
pub use revocation::{Report, Withdrawal, revoke_delegation};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use {
    crate::decisions::Decision,
    crate::settlement,
    cas::{self, Child},
    circuit::Pattern,
    crypto::{Address, Credential, Id, Signed, Statement, Wallet},
    keydesk::Membership,
    payment::{Funding, Posting, Unit},
    service_host::Network,
    store::load,
    types::now,
};

#[derive(Clone, Serialize, Deserialize)]
pub struct Offer {
    pub edition: Address,
    pub root: Address,
    pub logical_bytes: u64,
    pub key_service: Credential,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delegate: Option<Credential>,
    pub custodian: Credential,
    pub clearer: Credential,
    pub credits: u64,
    pub through: u64,
    pub receipts: Vec<Address>,
}
impl Statement for Offer {
    const SCHEMA: &'static str = "kerux/access-offer/1";
}

fn deposit_path(lab: &Network, offer: &Signed<Offer>) -> Result<PathBuf> {
    Ok(lab
        .providers
        .join(offer.body.key_service.id.to_string())
        .join("indexed-shares")
        .join(offer.reference()?.to_string()))
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Acceptance {
    pub offer: Address,
}
impl Statement for Acceptance {
    const SCHEMA: &'static str = "kerux/membership-purchase/1";
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Purchase {
    pub offer: Signed<Offer>,
    pub accepted: Signed<Acceptance>,
    pub funds: Signed<Funding>,
    pub posting: Signed<Posting>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Activation {
    pub grant: Membership,
    pub accepted: Address,
    pub posting: Address,
}
impl Statement for Activation {
    const SCHEMA: &'static str = "kerux/membership-activation/1";
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Pass {
    pub purchase: Purchase,
    pub activation: Signed<Activation>,
}

fn funding(lab: &Network, offer: &Signed<Offer>, viewer: Credential) -> Result<Funding> {
    offer.verify(offer.issuer)?;
    let o = &offer.body;
    ensure!(
        lab.attachment.roles.values().any(|p| *p == offer.issuer)
            && o.custodian == lab.attachment.role("payment")?
            && o.clearer == lab.attachment.role("clearer")?
            && o.key_service == lab.attachment.role("collection")?
            && o.credits > 0,
        "unrecognized membership terms"
    );
    // Retry identity follows the member and exact signed offer.
    let obligation = Address::of(&serde_json::to_vec(&(
        "kerux/access/1",
        offer.reference()?,
        viewer.id,
    ))?);
    settlement::funding(lab, obligation, viewer, offer.issuer, o.credits, o.through)
}

impl Purchase {
    fn validate(&self, lab: &Network, member: Id) -> Result<Activation> {
        let viewer = self.accepted.issuer;
        self.accepted.verify(viewer)?;
        ensure!(
            viewer.id == member && self.accepted.body.offer == self.offer.reference()?,
            "wrong membership acceptance"
        );
        let terms = funding(lab, &self.offer, viewer)?;
        self.funds.verify(terms.custodian)?;
        self.posting.verify(terms.custodian)?;
        let p = &self.posting.body;
        ensure!(
            self.funds.body == terms
                && p.order == terms.order
                && p.unit == Unit::CooperativeCredit
                && p.payee == terms.payee.id
                && p.paid == terms.limit
                && p.released == 0,
            "membership payment mismatch"
        );
        let o = &self.offer.body;
        Ok(Activation {
            grant: Membership {
                service: o.key_service,
                member,
                release: o.root,
                through: o.through,
            },
            accepted: self.accepted.reference()?,
            posting: self.posting.reference()?,
        })
    }
}

pub fn buy(lab: &Network, viewer: &Wallet, offer: Signed<Offer>, maximum: u64) -> Result<Pass> {
    let terms = funding(lab, &offer, viewer.credential())?;
    ensure!(
        offer.body.credits <= maximum && now()? <= offer.body.through,
        "expired or over-ceiling membership"
    );
    let accepted = viewer.sign(Acceptance {
        offer: offer.reference()?,
    })?;
    let funds = settlement::reserve(lab, viewer, &terms)?;
    let posting = Request::Purchase(offer.clone(), accepted.clone(), Box::new(funds.clone()))
        .call(lab, viewer)?;
    let purchase = Purchase {
        offer,
        accepted,
        funds,
        posting,
    };
    let activation = Request::Activate(Box::new(purchase.clone())).call(lab, viewer)?;
    let pass = Pass {
        purchase,
        activation,
    };
    pass.verify(lab, viewer.id())?;
    Ok(pass)
}

impl Pass {
    pub fn verify(&self, lab: &Network, member: Id) -> Result<()> {
        let grant = self.purchase.validate(lab, member)?;
        self.activation.verify(grant.grant.service)?;
        ensure!(
            self.activation.body.grant == grant.grant
                && self.activation.body.accepted == grant.accepted
                && self.activation.body.posting == grant.posting,
            "activation differs from purchase"
        );
        Ok(())
    }

    pub fn issue(&self, lab: &Network, viewer: &Wallet) -> Result<Child> {
        self.verify(lab, viewer.id())?;
        let confirmation = self.confirm(lab, viewer)?;
        let child: Child = Request::Issue(Box::new(self.clone()), confirmation)
            .call(lab, viewer)
            .context("indexed share issuance unavailable")?;
        let offer = &self.purchase.offer.body;
        ensure!(
            child.share.root == offer.root && child.logical_bytes == offer.logical_bytes,
            "wrong membership share"
        );
        Ok(child)
    }
}

#[derive(Serialize)]
pub struct Bill {
    pub edition: Address,
    pub membership: Signed<Posting>,
    pub delivery: Signed<payment::budget::Usage>,
    pub lines: Signed<payment::budget::Lines>,
}

impl Pass {
    pub fn bill(&self, lab: &Network, viewer: &Wallet) -> Result<Bill> {
        let purpose = self.purchase.offer.body.edition;
        use payment::budget::{Lines, Usage};
        let (usage, lines): (Signed<Usage>, Signed<Lines>) =
            Decision::Statement(purpose).call(lab, viewer)?;
        usage.verify(lab.attachment.role("payment")?)?;
        lines.verify(usage.issuer)?;
        ensure!(
            lines.body.usage == usage.reference()?,
            "itemized statement differs from usage"
        );
        ensure!(
            usage.body.limit.payer == viewer.id() && usage.body.limit.purpose == purpose,
            "unrelated delivery statement"
        );
        self.verify(lab, viewer.id())?;
        Ok(Bill {
            edition: purpose,
            membership: self.purchase.posting.clone(),
            delivery: usage,
            lines,
        })
    }
}

/// The delegate can only confirm a paid, still-active membership for its
/// original member under a currently admitted credential.
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Confirmation {
    pub activation: Address,
    pub viewer: Credential,
    pub through: u64,
}
impl Statement for Confirmation {
    const SCHEMA: &'static str = "kerux/continuing-membership/1";
}
impl Pass {
    fn confirmation(&self, lab: &Network, actor: Credential) -> Result<Confirmation> {
        self.verify(lab, actor.id)?;
        let through = self.activation.body.grant.through;
        ensure!(now()? <= through, "membership expired");
        Ok(Confirmation {
            activation: self.activation.reference()?,
            viewer: actor,
            through,
        })
    }
    pub(crate) fn verify_confirmation(
        &self,
        lab: &Network,
        actor: Credential,
        proof: Option<&Signed<Confirmation>>,
    ) -> Result<()> {
        let expected = self.confirmation(lab, actor)?;
        if self.purchase.accepted.issuer != actor || proof.is_some() {
            let delegate = self
                .purchase
                .offer
                .body
                .delegate
                .context("publisher withheld delegation")?;
            let proof = proof.context("missing continuing membership confirmation")?;
            proof.verify(delegate)?;
            ensure!(
                proof.body == expected,
                "wrong continuing membership confirmation"
            );
        }
        Ok(())
    }
    pub fn confirm(&self, lab: &Network, viewer: &Wallet) -> Result<Option<Signed<Confirmation>>> {
        let actor = viewer.credential();
        if actor == self.purchase.accepted.issuer {
            self.confirmation(lab, actor)?;
            return Ok(None);
        }
        let delegate = self
            .purchase
            .offer
            .body
            .delegate
            .context("publisher withheld delegation")?;
        ensure!(
            lab.attachment.role("delegate")? == delegate,
            "unrecognized delegate"
        );
        let confirmation = Request::Confirm(Box::new(self.clone())).call(lab, viewer)?;
        self.verify_confirmation(lab, actor, Some(&confirmation))?;
        Ok(Some(confirmation))
    }
}

#[derive(Serialize, Deserialize)]
pub(crate) enum Request {
    RevokeDelegation(revocation::Recipient, Box<Withdrawal>),
    Deposit(Signed<Offer>, Child),
    Purchase(Signed<Offer>, Signed<Acceptance>, Box<Signed<Funding>>),
    Activate(Box<Purchase>),
    Confirm(Box<Pass>),
    Issue(Box<Pass>, Option<Signed<Confirmation>>),
}
impl Request {
    fn call<T: serde::de::DeserializeOwned>(self, lab: &Network, actor: &Wallet) -> Result<T> {
        Decision::Membership(Box::new(self)).call(lab, actor)
    }
    pub(crate) fn target(&self) -> (&'static str, Pattern) {
        match self {
            Self::RevokeDelegation(recipient, _) => (recipient.role(), Pattern::Command),
            Self::Purchase(..) => ("clearer", Pattern::Command),
            Self::Activate(..) | Self::Deposit(..) => ("collection", Pattern::Command),
            Self::Issue(..) => ("collection", Pattern::Query),
            Self::Confirm(..) => ("delegate", Pattern::Query),
        }
    }
    pub(crate) fn handle(
        self,
        lab: &Network,
        service: &Wallet,
        actor: Credential,
    ) -> Result<serde_json::Value> {
        use serde_json::{Value, to_value};
        Ok(match self {
            Self::RevokeDelegation(recipient, withdrawal) => to_value(revocation::accept(
                lab,
                service,
                actor,
                *withdrawal,
                recipient,
            )?)?,
            Self::Deposit(offer, child) => {
                offer.verify(actor)?;
                ensure!(
                    offer.body.key_service == service.credential()
                        && child.share.root == offer.body.root
                        && child.logical_bytes == offer.body.logical_bytes,
                    "invalid indexed deposit"
                );
                let path = deposit_path(lab, &offer)?;
                std::fs::create_dir_all(path.parent().context("missing deposit directory")?)?;
                store::save(&path, &child)?;
                Value::Null
            }
            Self::Purchase(o, a, f) => {
                a.verify(actor)?;
                ensure!(
                    a.body.offer == o.reference()? && f.body == funding(lab, &o, actor)?,
                    "unrelated membership funding"
                );
                to_value(settlement::post(lab, service, &f, o.body.credits)?)?
            }
            Self::Activate(p) => {
                let grant = p.validate(lab, actor.id)?;
                ensure!(now()? <= grant.grant.through, "membership expired");
                ensure!(
                    deposit_path(lab, &p.offer)?.try_exists()?,
                    "missing key deposit"
                );
                to_value(service.sign(grant)?)?
            }
            Self::Confirm(pass) => {
                ensure!(
                    pass.purchase.offer.body.delegate == Some(service.credential()),
                    "not delegated this edition"
                );
                let confirmation = pass.confirmation(lab, actor)?;
                revocation::check(lab, service, &pass.purchase.offer)?;
                to_value(service.sign(confirmation)?)?
            }
            Self::Issue(pass, confirmation) => {
                pass.verify_confirmation(lab, actor, confirmation.as_ref())?;
                if confirmation.is_some() {
                    revocation::check(lab, service, &pass.purchase.offer)?;
                }
                to_value(load::<Child>(&deposit_path(lab, &pass.purchase.offer)?)?)?
            }
        })
    }
}

pub fn deposit(
    network: &Network,
    publisher: &Wallet,
    offer: Signed<Offer>,
    child: Child,
) -> Result<()> {
    Request::Deposit(offer, child).call(network, publisher)
}
