//! Each recipient orders its own decisions against the withdrawal. The
//! publisher can retry a lost reply without contacting any other recipient.
use super::{Offer, Request, deposit_path};
use crate::{retention::Term, service};
use anyhow::{Context, Result, ensure};
use circuit::Pattern;
use crypto::{Address, Credential, Id, Signed, Wallet};
use protocol::authorization::{RevocationReceipt, Revoke};
use runtime::Network;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, path::Path};
use store::{Aggregate, Stream};

const PROFILE: &str = "kerux/membership/1";

#[derive(Serialize, Deserialize, Clone)]
pub struct Withdrawal {
    pub offer: Signed<Offer>,
    pub claim: Signed<Revoke>,
}

impl Withdrawal {
    pub(crate) fn verify(&self, actor: Credential) -> Result<Address> {
        self.offer.verify(self.offer.issuer)?;
        self.claim.verify(actor)?;
        let reference = self.offer.reference()?;
        ensure!(
            actor.id == self.offer.issuer.id
                && self.offer.body.delegate.is_some()
                && self.claim.body.grant == reference,
            "expected publisher withdrawal for this delegation"
        );
        Ok(reference)
    }
}

#[derive(Default)]
struct Withdrawn(bool);

impl Aggregate for Withdrawn {
    type Event = Signed<Revoke>;
    fn apply(&mut self, _: &Self::Event) {
        self.0 = true;
    }
}

// One stream per signed offer keeps a lookup independent of other offers.
fn registry(lab: &Network, service: &Wallet, reference: Address) -> Stream<Withdrawn> {
    Stream::new(
        lab.providers
            .join(service.id().to_string())
            .join("membership-withdrawals")
            .join(reference.to_string()),
    )
}

// The local snapshot is the cutoff for confirmation and share queries.
// A household checks under its own custody lock when replacing a permit.
pub(super) fn check(lab: &Network, service: &Wallet, offer: &Signed<Offer>) -> Result<()> {
    ensure!(
        !registry(lab, service, offer.reference()?).state()?.0,
        "membership delegation revoked"
    );
    Ok(())
}

pub(super) fn accept(
    lab: &Network,
    service: &Wallet,
    actor: Credential,
    withdrawal: Withdrawal,
    recipient: Recipient,
) -> Result<Signed<RevocationReceipt>> {
    let reference = withdrawal.verify(actor)?;
    let offer = &withdrawal.offer;
    match recipient {
        Recipient::Delegate => ensure!(
            offer.body.delegate == Some(service.credential()),
            "wrong delegate"
        ),
        Recipient::KeyService => ensure!(
            offer.body.key_service == service.credential()
                && deposit_path(lab, offer)?.try_exists()?,
            "unknown key deposit"
        ),
    }
    registry(lab, service, reference)
        .decide(|s, _| Ok(((!s.0).then_some(withdrawal.claim), ())))?;
    RevocationReceipt::sign(service, PROFILE, reference)
}

#[derive(Serialize, Deserialize, Copy, Clone)]
pub(crate) enum Recipient {
    Delegate,
    KeyService,
}

impl Recipient {
    pub(super) fn role(self) -> &'static str {
        match self {
            Self::Delegate => "delegate",
            Self::KeyService => "collection",
        }
    }
}

#[derive(Serialize)]
pub struct Report {
    pub offer: Address,
    pub acknowledged: Vec<Id>,
    pub pending: Vec<(Id, String)>,
}

impl Report {
    fn deliver(
        &mut self,
        directory: &Path,
        service: Credential,
        send: impl FnOnce() -> Result<Signed<RevocationReceipt>>,
    ) {
        let path = directory.join(format!("{}.json", service.id));
        let attempt = || -> Result<()> {
            if path.try_exists()? {
                return RevocationReceipt::verify(
                    &store::load(&path)?,
                    service,
                    PROFILE,
                    self.offer,
                )
                .with_context(|| format!("invalid saved receipt at {}", path.display()));
            }
            let receipt = send()?;
            RevocationReceipt::verify(&receipt, service, PROFILE, self.offer)?;
            store::save(&path, &receipt)
        };
        match attempt() {
            Ok(()) => self.acknowledged.push(service.id),
            Err(error) => self.pending.push((service.id, format!("{error:#}"))),
        }
    }
}

/// Derive all households from the signed custody receipts. An incomplete or
/// substituted list must fail before the first notice is sent.
pub fn revoke_delegation(
    lab: &Network,
    publisher: &Wallet,
    offer: Signed<Offer>,
    terms: &[Term],
    directory: &Path,
) -> Result<Report> {
    let reference = offer.reference()?;
    let withdrawal = Withdrawal {
        offer,
        claim: publisher.sign(Revoke { grant: reference })?,
    };
    withdrawal.verify(publisher.credential())?;
    let signed = &withdrawal.offer;
    let delegate = signed.body.delegate.context("no delegation")?;
    let key = signed.body.key_service;
    ensure!(terms.len() == 3, "expected three funded custody terms");
    ensure!(
        delegate.id != key.id,
        "expected distinct delegation recipients"
    );
    let mut ids = BTreeSet::from([delegate.id, key.id]);
    let mut receipts = Vec::new();
    for term in terms {
        term.validate()?;
        term.agreement.verify(signed.issuer)?;
        ensure!(
            term.agreement.body.root == signed.body.root && ids.insert(term.offer.issuer.id),
            "unrelated or duplicate custody provider"
        );
        receipts.push(term.receipt.reference()?);
    }
    receipts.sort();
    ensure!(
        receipts == signed.body.receipts,
        "incomplete or unrelated custody receipts"
    );

    std::fs::create_dir_all(directory)?;
    store::save(&directory.join("withdrawal.json"), &withdrawal)?;
    let mut report = Report {
        offer: reference,
        acknowledged: vec![],
        pending: vec![],
    };
    for (recipient, service) in [
        (Recipient::Delegate, delegate),
        (Recipient::KeyService, key),
    ] {
        report.deliver(directory, service, || {
            ensure!(
                lab.attachment.role(recipient.role())? == service,
                "wrong service attachment"
            );
            Request::RevokeDelegation(recipient, Box::new(withdrawal.clone())).call(lab, publisher)
        });
    }
    for term in terms {
        report.deliver(directory, term.offer.issuer, || {
            service::with_provider(lab, publisher, &term.offer, |link| {
                link.call(
                    Pattern::Command,
                    &service::Request::RevokeDelegation(Box::new(withdrawal.clone())),
                )
            })
        });
    }
    Ok(report)
}
