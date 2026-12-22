//! The same service decisions run inside a local lab circuit or a routed stream.
//! Only the named service receives its wallet and access to its own journal.
use anyhow::{Context, Result, ensure};
use crypto::{Id, Signed, Wallet};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, to_value};
use service_host::Network;
use transport::endpoint::Stream;
use {
    crate::membership,
    crate::{delivery::Evidence, settlement::Prepayment},
    circuit::{Caller, Pattern},
    crypto::Address,
    orders::OrderId,
    payment::{Funding, Instruction, Payment, Ruling, budget::Limit},
    types::now,
};

#[derive(Serialize, Deserialize)]
pub(crate) enum Decision {
    Reserve(Box<Funding>),
    Prepay(Vec<Funding>),
    Funding(Vec<Funding>),
    Limit(Limit),
    Allocate(Address, Box<Funding>),
    Statement(Address),
    Account(Id),
    Release(OrderId),
    Hold(Box<Funding>),
    Post(Box<(Signed<Instruction>, Option<Signed<Ruling>>)>),
    ClearDelivery(Box<Evidence>),
    Membership(Box<membership::Request>),
}
#[derive(Serialize, Deserialize)]
enum Wire {
    SwarmV1(Decision),
}

fn profile(role: &str) -> Result<&'static str> {
    match role {
        "collection" | "delegate" => Ok(protocol::profiles::MEMBERSHIP),
        _ => service_host::role_profile(role),
    }
}
impl Decision {
    fn target(&self) -> (&'static str, Pattern) {
        match self {
            Self::Membership(request) => request.target(),
            Self::ClearDelivery(_) => ("clearer", Pattern::Command),
            Self::Statement(_) | Self::Account(_) | Self::Funding(_) => ("payment", Pattern::Query),
            _ => ("payment", Pattern::Command),
        }
    }
    pub(crate) fn call<T: DeserializeOwned>(
        self,
        lab: &Network,
        actor: &impl crypto::Signer,
    ) -> Result<T> {
        self.via(lab, actor, &[])
    }
    pub(crate) fn via<T: DeserializeOwned>(
        self,
        lab: &Network,
        actor: &impl crypto::Signer,
        peer: &[std::ffi::OsString],
    ) -> Result<T> {
        let (role, pattern) = self.target();
        let msg = Wire::SwarmV1(self);
        if !peer.is_empty() {
            return transport::with_channel(
                peer,
                lab.authority()?.issuer.id,
                actor,
                lab.attachment.role(role)?,
                profile(role)?,
                |c| c.call(pattern, &msg),
            );
        }
        if lab.access.is_some() {
            return lab
                .channel(actor, lab.attachment.role(role)?, profile(role)?)
                .with_context(|| format!("{role} unavailable"))?
                .call(pattern, &msg);
        }
        let answer = lab.call(
            actor,
            role,
            pattern,
            &msg,
            |service, c, Wire::SwarmV1(d)| d.handle(lab, service, c),
        )?;
        Ok(serde_json::from_value(answer)?)
    }
    fn handle(self, lab: &Network, service: &Wallet, c: &Caller) -> Result<Value> {
        let (role, pattern) = self.target();
        ensure!(
            lab.attachment.role(role)? == service.credential(),
            "decision addressed to another service"
        );
        let actor = c.for_service(service.credential(), pattern)?;
        let payment = || Payment::at(&lab.providers, service);
        let time = now()?;
        Ok(match self {
            Self::Reserve(t) => to_value(payment().reserve(c, *t, time)?)?,
            Self::Prepay(terms) => to_value(payment().reserve_many(c, terms, time)?)?,
            Self::Limit(limit) => to_value(payment().authorize_limit(c, limit)?)?,
            Self::Allocate(purpose, terms) => {
                to_value(payment().reserve_under_limit(c, purpose, *terms, time)?)?
            }
            Self::Account(owner) => {
                ensure!(
                    actor.id == owner || lab.attachment.roles.get("auditor") == Some(&actor),
                    "participant or named auditor required"
                );
                to_value(payment().participant(owner)?)?
            }
            Self::Statement(purpose) => to_value(payment().statement(c, purpose)?)?,
            Self::Release(order) => {
                payment().refund_expired(c, order, time)?;
                Value::Null
            }
            Self::Hold(t) => {
                let p = payment();
                let status = p.reservation(t.order)?;
                ensure!(
                    status.funding.body == *t && (time <= t.through || status.dispute.is_some()),
                    "installment claim expired or unmatched"
                );
                to_value(p.hold(c, t.order)?)?
            }
            Self::Funding(terms) => {
                let p = payment();
                let installments = terms
                    .into_iter()
                    .map(|t| {
                        let f = p.reservation(t.order)?.funding;
                        ensure!(
                            actor == f.body.clearer && f.body == t,
                            "invalid funding inquiry"
                        );
                        Ok(f)
                    })
                    .collect::<Result<Vec<_>>>()?;
                to_value(Prepayment { installments })?
            }
            Self::Post(pair) => {
                let (instruction, award) = *pair;
                let p = payment();
                to_value(if let Some(ruling) = award {
                    p.post_award(c, instruction, ruling, time)?
                } else {
                    p.post(c, instruction, time)?
                })?
            }
            Self::ClearDelivery(e) => {
                ensure!(actor.id == e.order.request.issuer.id, "wrong viewer");
                to_value(e.clear_as(lab, service)?)?
            }
            Self::Membership(request) => request.handle(lab, service, actor)?,
        })
    }
}
pub fn serve(lab: &Network, role: &str, stream: Stream) -> Result<()> {
    let (input, output) = stream.split();
    service_host::endpoint::serve(
        lab,
        input,
        output,
        &[(role, profile(role)?)],
        |_, service, c, Wire::SwarmV1(d)| d.handle(lab, service, c),
    )
}
