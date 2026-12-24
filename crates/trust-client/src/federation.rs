//! Local operator calls for an explicit, one-way exchange of signed files.
//! Callers supply trusted peer credentials independently of the exchange.
use crate::{
    Authority,
    local_operator::{Request, request},
};
use anyhow::{Result, ensure};
use crypto::{Credential, Signed};
pub use protocol::federation::*;

pub fn offer(network: &Authority, terms: Terms) -> Result<Signed<Agreement>> {
    let agreement = request(network, Request::OfferFederation(terms.clone()))?;
    Agreement::verify(&agreement, network.issuer, terms.recipient)?;
    ensure!(terms == agreement.body.terms, "unexpected terms");
    Ok(agreement)
}

pub fn consider(
    network: &Authority,
    peer: Credential,
    agreement: Signed<Agreement>,
    stop: bool,
) -> Result<Decision> {
    Agreement::verify(&agreement, peer, network.issuer)?;
    let receipt = request(
        network,
        Request::ConsiderFederation {
            peer,
            agreement: Box::new(agreement.clone()),
            stop,
        },
    )?;
    let decision = Decision { agreement, receipt };
    decision.verify(peer, network.issuer)?;
    ensure!(
        decision.receipt.body.relied == (!stop && !decision.agreement.body.withdraw),
        "unexpected reliance"
    );
    Ok(decision)
}

/// Explicitly disclose two subject lookups to the respective authorities.
/// The result is evidence of consent with no enrollment or admission effect.
pub fn verify_link(
    first: &Authority,
    second: &Authority,
    forward: &Signed<IdentityLink>,
    reverse: &Signed<IdentityLink>,
    purpose: crypto::Address,
    at: u64,
) -> Result<()> {
    ensure!(
        first.issuer != second.issuer && forward.issuer.id != reverse.issuer.id,
        "expected distinct identities"
    );
    for (from, to, claim, other) in [
        (first, second, forward, reverse),
        (second, first, reverse, forward),
    ] {
        let b = &claim.body;
        ensure!(
            b.network == from.issuer
                && b.peer == to.issuer
                && b.counterpart == other.issuer
                && b.purpose == purpose
                && b.through == other.body.through
                && at <= b.through,
            "unrelated or expired identity link"
        );
        claim.verify(claim.issuer)?;
    }
    forward.verify(first.resolve(forward.issuer.id)?.credential)?;
    reverse.verify(second.resolve(reverse.issuer.id)?.credential)
}
