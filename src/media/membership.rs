//! A publisher sells edition access once. The key desk can activate an accepted
//! offer from its posting after the publisher has departed.
use super::indexed::Draft;
use crate::{
    cas::{self, Blocks, Child},
    circuit::Pattern,
    crypto::{Address, Credential, Id, Signed, Statement, Wallet},
    lab::Lab,
    operators::decisions::Decision,
    payment::{Funding, Posting, Unit},
    reader::load,
    screening::access::Membership,
    sharing::now,
    swarm::{retention::Term, settlement},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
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

fn custody(
    draft: &Draft,
    blocks: &Blocks,
    terms: &[Term],
    time: u64,
) -> Result<(Vec<Address>, u64)> {
    let film = &draft.edition.body;
    film.validate()?;
    ensure!(
        draft.child.share.root == film.root && draft.child.logical_bytes == film.logical_bytes,
        "staged share differs from edition"
    );
    // Derive the inventory from the authenticated index, including continuations.
    // An edited staging list cannot make a missing block look redundant.
    let mut all = BTreeSet::new();
    let mut data = BTreeSet::new();
    cas::read_child_batched(
        &draft.child,
        0..film.logical_bytes,
        |a| {
            all.insert(a);
            blocks.get(a)
        },
        |batch| {
            data.extend(batch.iter().copied());
            Ok(())
        },
        std::io::sink(),
    )?;
    let mut hosts = BTreeSet::new();
    let mut receipts = Vec::new();
    let mut through = u64::MAX;
    let mut copies = std::collections::BTreeMap::<Address, usize>::new();
    ensure!(terms.len() == 3, "expected three funded custody terms");
    for term in terms {
        term.validate()?;
        term.agreement.verify(draft.edition.issuer)?;
        let a = &term.agreement.body;
        ensure!(
            hosts.insert(term.offer.issuer.id),
            "repeated custody provider"
        );
        ensure!(
            a.root == film.root && a.start <= time && time < a.end,
            "wrong or inactive custody"
        );
        for item in &a.inventory {
            ensure!(
                all.contains(&item.address) && item.bytes == 262144,
                "unrelated custody item"
            );
            *copies.entry(item.address).or_default() += 1;
        }
        // Custody uses an exclusive end. A membership uses an inclusive deadline.
        through = through.min(a.end - 1);
        receipts.push(term.receipt.reference()?);
    }
    for address in all {
        let needed = if data.contains(&address) { 2 } else { 3 };
        ensure!(
            copies.get(&address).copied().unwrap_or(0) >= needed,
            "insufficient custody for {address}, need {needed} providers"
        );
    }
    receipts.sort();
    Ok((receipts, through))
}

fn deposit_path(lab: &Lab, offer: &Signed<Offer>) -> Result<PathBuf> {
    Ok(lab
        .providers
        .join(offer.body.key_service.id.to_string())
        .join("indexed-shares")
        .join(offer.reference()?.to_string()))
}

pub fn release(
    lab: &Lab,
    publisher: &Wallet,
    staging: &Path,
    terms: &[Term],
    credits: u64,
    delegate: Option<Credential>,
) -> Result<Signed<Offer>> {
    ensure!(credits > 0, "membership price must be positive");
    let draft: Draft = load(&staging.join("draft.json"))?;
    draft.edition.verify(publisher.credential())?;
    let (receipts, through) = custody(&draft, &Blocks::at(&staging.join("blocks")), terms, now()?)?;
    let offer = publisher.sign(Offer {
        edition: draft.edition.reference()?,
        root: draft.edition.body.root,
        logical_bytes: draft.edition.body.logical_bytes,
        key_service: lab.attachment.role("collection")?,
        delegate,
        clearer: lab.attachment.role("clearer")?,
        custodian: lab.attachment.role("payment")?,
        credits,
        through,
        receipts,
    })?;
    Request::Deposit(offer.clone(), draft.child).call::<()>(lab, publisher)?;
    Ok(offer)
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

fn funding(lab: &Lab, offer: &Signed<Offer>, viewer: Credential) -> Result<Funding> {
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
    fn validate(&self, lab: &Lab, member: Id) -> Result<Activation> {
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

pub fn buy(lab: &Lab, viewer: &Wallet, offer: Signed<Offer>, maximum: u64) -> Result<Pass> {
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
    pub fn verify(&self, lab: &Lab, member: Id) -> Result<()> {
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

    pub fn issue(&self, lab: &Lab, viewer: &Wallet) -> Result<Child> {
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
    pub delivery: Signed<crate::payment::budget::Usage>,
    pub lines: Signed<crate::payment::budget::Lines>,
}

impl Pass {
    pub fn bill(&self, lab: &Lab, viewer: &Wallet) -> Result<Bill> {
        let purpose = self.purchase.offer.body.edition;
        use crate::payment::budget::{Lines, Usage};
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
    fn confirmation(&self, lab: &Lab, actor: Credential) -> Result<Confirmation> {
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
        lab: &Lab,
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
    pub fn confirm(&self, lab: &Lab, viewer: &Wallet) -> Result<Option<Signed<Confirmation>>> {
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
    Deposit(Signed<Offer>, Child),
    Purchase(Signed<Offer>, Signed<Acceptance>, Box<Signed<Funding>>),
    Activate(Box<Purchase>),
    Confirm(Box<Pass>),
    Issue(Box<Pass>, Option<Signed<Confirmation>>),
}
impl Request {
    fn call<T: serde::de::DeserializeOwned>(self, lab: &Lab, actor: &Wallet) -> Result<T> {
        Decision::Membership(Box::new(self)).call(lab, actor)
    }
    pub(crate) fn target(&self) -> (&'static str, Pattern) {
        match self {
            Self::Purchase(..) => ("clearer", Pattern::Command),
            Self::Activate(..) | Self::Deposit(..) => ("collection", Pattern::Command),
            Self::Issue(..) => ("collection", Pattern::Query),
            Self::Confirm(..) => ("delegate", Pattern::Query),
        }
    }
    pub(crate) fn handle(
        self,
        lab: &Lab,
        service: &Wallet,
        actor: Credential,
    ) -> Result<serde_json::Value> {
        use serde_json::{Value, to_value};
        Ok(match self {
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
                super::save(&path, &child)?;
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
                to_value(service.sign(pass.confirmation(lab, actor)?)?)?
            }
            Self::Issue(pass, confirmation) => {
                pass.verify_confirmation(lab, actor, confirmation.as_ref())?;
                to_value(load::<Child>(&deposit_path(lab, &pass.purchase.offer)?)?)?
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cas::Mode;
    use crate::media::indexed::{Edition, Format, Span};
    use crate::swarm::{
        self, Provider, Stored,
        custody::{Agreement, UploadReceipt},
    };
    use std::io::Read;

    #[test]
    fn independent_data_and_index_redundancy() -> Result<()> {
        let owner = Wallet::new()?;
        let dir = std::env::temp_dir().join(format!("kerux-custody-{}", Id::new()?));
        let store = Blocks::at(&dir);
        let bytes = 188 * 1500;
        let mut addresses = Vec::new();
        let (share, stats) = cas::pack(
            std::io::repeat(0).take(bytes),
            bytes,
            &[],
            Mode::Large,
            |a, b| {
                addresses.push(a);
                store.put(a, b)
            },
        )?;
        assert_eq!((stats.data_blocks, stats.index_blocks), (2, 1));
        let root = share.root;
        let edition = owner.sign(Edition {
            format: Format::KeruxCasV1,
            title: "Test".to_owned(),
            root,
            logical_bytes: bytes,
            segments: vec![Span {
                offset: 0,
                bytes,
                duration_us: 1,
            }],
        })?;
        let draft = Draft {
            input: root,
            edition,
            child: Child {
                share,
                logical_bytes: bytes,
            },
            // Empty advisory lists force the readiness decision to use the encrypted index.
            data: vec![],
            index: vec![],
        };
        let term = |indices: &[usize]| -> Result<Term> {
            let host = Wallet::new()?;
            let offer = host.sign(Provider {
                endpoint: dir.clone(),
                payout: host.credential(),
                capacity: 1 << 20,
                period_seconds: 100,
                installment: 12,
                credits_per_kib: 1,
            })?;
            let mut items = indices
                .iter()
                .map(|i| Stored {
                    address: addresses[*i],
                    bytes: 262144,
                })
                .collect::<Vec<_>>();
            items.sort_by_key(|i| i.address);
            let (inventory, stored_bytes) = swarm::custody::inventory(&items)?;
            let agreement = owner.sign(Agreement {
                id: Id::new()?,
                offer: offer.reference()?,
                root,
                start: 1,
                end: 101,
                inventory: items,
            })?;
            let receipt = host.sign(UploadReceipt {
                agreement: agreement.reference()?,
                inventory,
                stored_bytes,
                block_count: indices.len() as u64,
                prepayment: Some(root),
            })?;
            Ok(Term {
                offer,
                agreement,
                receipt,
            })
        };
        let mut terms = [term(&[0, 2])?, term(&[1, 2])?, term(&[0, 1, 2])?];
        assert_eq!(custody(&draft, &store, &terms, 50)?.1, 100);
        terms[2] = term(&[0, 1])?;
        assert!(
            custody(&draft, &store, &terms, 50)
                .unwrap_err()
                .to_string()
                .contains("need 3")
        );
        terms[2] = term(&[0, 2])?;
        assert!(
            custody(&draft, &store, &terms, 50)
                .unwrap_err()
                .to_string()
                .contains("need 2")
        );
        std::fs::remove_dir_all(dir)?;
        Ok(())
    }
}
