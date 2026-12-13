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
