//! Closed-loop spending limits. A payer can authorize a ceiling for a purpose
//! (e.g. a signed edition reference) independently of individual provider offers.
use super::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Limit {
    pub payer: Id,
    pub purpose: Address,
    pub cap: u64,
}
impl Statement for Limit {
    const SCHEMA: &'static str = "payment/spending-limit/1";
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Usage {
    pub limit: Limit,
    pub posted: u64,
    /// Includes the portion on dispute hold.
    pub reserved: u64,
    pub held: u64,
    pub unused: u64,
    /// Cumulative returns over the lifetime of the limit.
    pub refunded: u128,
}
impl Statement for Usage {
    const SCHEMA: &'static str = "payment/limit-usage/1";
}

impl Accounts {
    pub(super) fn usage(&self, payer: Id, purpose: Address) -> Result<Usage> {
        let limit = self
            .limits
            .get(&(payer, purpose))
            .context("no spending limit")?
            .body;
        let mut usage = Usage {
            limit,
            posted: 0,
            reserved: 0,
            held: 0,
            unused: limit.cap,
            refunded: 0,
        };
        for (order, assigned) in &self.assignments {
            if order.production != payer || *assigned != purpose {
                continue;
            }
            let reservation = &self.reserves[order].body;
            if let Some(p) = self.posted.get(order) {
                usage.posted += p.body.paid;
                usage.refunded += u128::from(p.body.released);
            } else if self.returned.contains(order) {
                usage.refunded += u128::from(reservation.limit);
            } else {
                usage.reserved += reservation.limit;
                if self.held.contains_key(order) {
                    usage.held += reservation.limit;
                }
            }
        }
        usage.unused = limit
            .cap
            .checked_sub(usage.posted)
            .and_then(|v| v.checked_sub(usage.reserved))
            .context("spending history exceeds limit")?;
        Ok(usage)
    }
}

impl Payment<'_> {
    pub fn authorize_limit(&self, caller: &Caller, limit: Limit) -> Result<Signed<Limit>> {
        let actor = caller.for_service(self.signer.credential(), Pattern::Command)?;
        ensure!(
            limit.payer == actor.id,
            "only the payer can accept a spending limit"
        );
        self.stream.decide(|state, _| {
            if let Some(prior) = state.limits.get(&(actor.id, limit.purpose)) {
                ensure!(
                    prior.body == limit,
                    "resume under the existing spending limit"
                );
                return Ok((None, prior.clone()));
            }
            let receipt = self.signer.sign(limit)?;
            Ok((
                Some(PaymentEvent::LimitAuthorized(receipt.clone())),
                receipt,
            ))
        })
    }

    pub fn reserve_under_limit(
        &self,
        caller: &Caller,
        purpose: Address,
        terms: Funding,
        now: u64,
    ) -> Result<Signed<Funding>> {
        self.reserve_group(caller, vec![terms], now, Some(purpose))?
            .pop()
            .context("missing limited reservation")
    }

    pub fn usage(&self, caller: &Caller, purpose: Address) -> Result<Signed<Usage>> {
        let payer = caller.for_service(self.signer.credential(), Pattern::Query)?;
        self.signer
            .sign(self.stream.state()?.usage(payer.id, purpose)?)
    }
}

/// Itemized at the same stream revision as the totals. Incoming delivery
/// earnings are separate from the allocations against the member's cap.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lines {
    pub usage: Address,
    pub orders: Vec<Line>,
    pub earnings: Vec<Signed<Posting>>,
}
impl Statement for Lines {
    const SCHEMA: &'static str = "payment/limit-lines/1";
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line {
    pub reservation: Signed<Funding>,
    pub posting: Option<Signed<Posting>>,
    pub returned: bool,
    pub held: bool,
}

impl Payment<'_> {
    pub fn statement(
        &self,
        caller: &Caller,
        purpose: Address,
    ) -> Result<(Signed<Usage>, Signed<Lines>)> {
        let payer = caller
            .for_service(self.signer.credential(), Pattern::Query)?
            .id;
        let accounts = self.stream.state()?;
        let usage = self.signer.sign(accounts.usage(payer, purpose)?)?;
        let mut lines = Lines {
            usage: usage.reference()?,
            orders: vec![],
            earnings: vec![],
        };
        for (order, assigned) in &accounts.assignments {
            if *assigned != purpose {
                continue;
            }
            if order.production == payer {
                lines.orders.push(Line {
                    reservation: accounts.reserves[order].clone(),
                    posting: accounts.posted.get(order).cloned(),
                    returned: accounts.returned.contains(order),
                    held: accounts.held.contains_key(order),
                });
            }
            if let Some(posting) = accounts.posted.get(order)
                && posting.body.payee == payer
            {
                lines.earnings.push(posting.clone());
            }
        }
        let lines = self.signer.sign(lines)?;
        Ok((usage, lines))
    }
}

/// Counterparties can verify their debits and credits independently. A trial
/// auditor may request this same statement only when the custodian names it.
#[derive(Serialize, Deserialize)]
pub struct Account {
    pub owner: Id,
    pub issued: u64,
    pub available: u64,
    pub lines: Vec<Line>,
}
impl Statement for Account {
    const SCHEMA: &'static str = "payment/participant-statement/1";
}
impl Payment<'_> {
    pub(crate) fn participant(&self, owner: Id) -> Result<Signed<Account>> {
        let state = self.stream.state()?;
        let mut lines = Vec::new();
        for (order, funds) in &state.reserves {
            if owner == funds.body.payer.id || owner == funds.body.payee.id {
                lines.push(Line {
                    reservation: funds.clone(),
                    posting: state.posted.get(order).cloned(),
                    returned: state.returned.contains(order),
                    held: state.held.contains_key(order),
                });
            }
        }
        self.signer.sign(Account {
            owner,
            issued: state.issued.get(&owner).copied().unwrap_or_default(),
            available: state.available.get(&owner).copied().unwrap_or_default(),
            lines,
        })
    }
}
