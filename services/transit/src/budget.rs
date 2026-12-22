//! One journal per workshop delegation, including reservations still awaiting
//! final readings. A restart, route change or second buyer cannot reset it.
use super::*;
use crypto::Wallet;
use protocol::authorization::Revoke;
use std::{collections::BTreeMap, path::Path};
use store::{Aggregate, Stream};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delegation {
    pub scope: Id,
    pub buyers: Vec<Credential>,
    pub providers: Vec<Credential>,
    pub max_nanocents: u64,
    pub from: u64,
    pub until: u64,
}
impl Statement for Delegation {
    const SCHEMA: &'static str = "tn/transit-budget/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub offer: Signed<Offer>,
    pub purchase: Signed<Acceptance>,
}

/// The carrier requires the workshop's countersignature on the exact order.
/// A buyer's signature on its own cannot create a funded allocation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Commitment {
    pub order: Order,
    pub at: u64,
}
impl Statement for Commitment {
    const SCHEMA: &'static str = "tn/transit-commitment/1";
}

#[derive(Clone, Serialize, Deserialize)]
enum Event {
    Open(Signed<Delegation>),
    Reserve(Box<Signed<Commitment>>),
    Withdraw(Id, Signed<Revoke>),
    Close(Id, Signed<FinalUsage>),
}

#[derive(Default)]
struct Journal {
    last_reservation: u64,
    grant: Option<Signed<Delegation>>,
    orders: BTreeMap<Id, Signed<Commitment>>,
    withdrawals: BTreeMap<Id, Signed<Revoke>>,
    settled: BTreeMap<Id, Signed<FinalUsage>>,
}

impl Aggregate for Journal {
    type Event = Event;
    fn apply(&mut self, event: &Event) {
        match event {
            Event::Open(grant) => self.grant = Some(grant.clone()),
            Event::Reserve(order) => {
                self.last_reservation = order.body.at;
                self.orders
                    .insert(order.body.order.purchase.body.request, *order.clone());
            }
            Event::Withdraw(request, command) => {
                self.withdrawals.insert(*request, command.clone());
            }
            Event::Close(request, receipt) => {
                self.settled.insert(*request, receipt.clone());
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Balance {
    pub settled_nanocents: u64,
    pub available_nanocents: u64,
    pub pending: Vec<Hold>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hold {
    pub request: Id,
    pub provider: Credential,
    pub reserved_nanocents: u64,
    pub withdrawal_pending: bool,
}

impl Journal {
    fn balance(&self, grant: &Signed<Delegation>) -> Result<Balance> {
        ensure!(
            self.grant.as_ref() == Some(grant),
            "different spending authority"
        );
        let mut balance = Balance {
            available_nanocents: grant.body.max_nanocents,
            ..Balance::default()
        };
        for (id, committed) in &self.orders {
            let order = &committed.body.order;
            let terms = &order.offer.body;
            let amount = if let Some(usage) = self.settled.get(id) {
                let cost = terms.charge(usage.body.bytes)?;
                balance.settled_nanocents = balance
                    .settled_nanocents
                    .checked_add(cost)
                    .context("settlement overflow")?;
                cost
            } else {
                let hold = terms.charge(order.purchase.body.bytes)?;
                balance.pending.push(Hold {
                    request: *id,
                    provider: order.offer.issuer,
                    reserved_nanocents: hold,
                    withdrawal_pending: self.withdrawals.contains_key(id),
                });
                hold
            };
            balance.available_nanocents = balance
                .available_nanocents
                .checked_sub(amount)
                .context("inconsistent transit history")?;
        }
        Ok(balance)
    }
}

/// A delegate must reserve centrally before sending an acceptance. Offline
/// delegates can use only a reservation already assigned to their credential.
pub struct Budget {
    grant: Signed<Delegation>,
    journal: Stream<Journal>,
}

impl Budget {
    pub fn open(root: &Path, treasurer: Credential, grant: Signed<Delegation>) -> Result<Self> {
        grant.verify(treasurer)?;
        let g = &grant.body;
        ensure!(
            !g.buyers.is_empty() && !g.providers.is_empty() && g.from < g.until,
            "invalid delegation"
        );
        let journal = Stream::<Journal>::new(
            root.join("transit")
                .join(treasurer.id.to_string())
                .join(g.scope.to_string()),
        );
        journal.decide(|state, _| {
            if let Some(existing) = &state.grant {
                ensure!(existing == &grant, "conflicting delegation");
                return Ok((None, ()));
            }
            Ok((Some(Event::Open(grant.clone())), ()))
        })?;
        Ok(Self { grant, journal })
    }

    pub fn balance(&self) -> Result<Balance> {
        self.journal.state()?.balance(&self.grant)
    }

    pub fn reserve(&self, signer: &Wallet, order: Order, now: u64) -> Result<Signed<Commitment>> {
        ensure!(
            signer.credential() == self.grant.issuer,
            "wrong spending authority"
        );
        let g = &self.grant.body;
        ensure!(
            g.providers.contains(&order.offer.issuer) && g.buyers.contains(&order.purchase.issuer),
            "unapproved carrier or buyer"
        );
        order.offer.verify(order.offer.issuer)?;
        order.purchase.verify(order.purchase.issuer)?;
        let terms = &order.offer.body;
        terms.validate()?;
        let approval = &order.purchase.body;
        ensure!(
            approval.beneficiary == self.grant.issuer
                && approval.delegation == self.grant.reference()?
                && approval.offer == order.offer.reference()?
                && approval.bytes > 0
                && approval.until <= terms.until.min(g.until),
            "different purchase terms"
        );
        let reservation = terms.charge(approval.bytes)?;
        self.journal.decide(|state, _| {
            if let Some(existing) = state.orders.get(&approval.request) {
                ensure!(existing.body.order == order, "conflicting transit request");
                return Ok((None, existing.clone()));
            }
            ensure!(
                g.from.max(terms.from).max(state.last_reservation) <= now && now < approval.until,
                "inactive purchase"
            );
            ensure!(
                reservation <= state.balance(&self.grant)?.available_nanocents,
                super::path::Refusal::OverBudget
            );
            let committed = signer.sign(Commitment {
                order: order.clone(),
                at: now,
            })?;
            Ok((Some(Event::Reserve(Box::new(committed.clone()))), committed))
        })
    }

    pub fn reconcile(
        &self,
        request: Id,
    ) -> Result<(Signed<Commitment>, Option<Signed<FinalUsage>>)> {
        let state = self.journal.state()?;
        let order = state
            .orders
            .get(&request)
            .context("unknown transit request")?;
        Ok((order.clone(), state.settled.get(&request).cloned()))
    }

    /// Recover the same withdrawal on retry. The related hold remains in
    /// balance.pending until this provider returns its signed final usage.
    pub fn withdraw(&self, signer: &Wallet, request: Id) -> Result<Signed<Revoke>> {
        ensure!(
            signer.credential() == self.grant.issuer,
            "wrong withdrawal authority"
        );
        self.journal.decide(|state, _| {
            if let Some(command) = state.withdrawals.get(&request) {
                return Ok((None, command.clone()));
            }
            let order = state
                .orders
                .get(&request)
                .context("unknown transit request")?;
            ensure!(!state.settled.contains_key(&request), "closed allocation");
            let command = signer.sign(Revoke {
                grant: order.reference()?,
            })?;
            Ok((Some(Event::Withdraw(request, command.clone())), command))
        })
    }

    /// A missing receipt is never interchangeable with zero measured bytes.
    pub fn final_reading(&self, request: Id) -> Result<Signed<FinalUsage>> {
        self.reconcile(request)?
            .1
            .ok_or_else(|| super::path::Refusal::UnknownOutcome.into())
    }

    pub fn settle(&self, request: Id, usage: Signed<FinalUsage>) -> Result<u64> {
        self.journal.decide(|state, _| {
            let order = state
                .orders
                .get(&request)
                .context("unknown transit request")?;
            let start = order.body.at;
            let order = &order.body.order;
            usage.verify(order.offer.issuer)?;
            let purchase = &order.purchase;
            ensure!(
                usage.body.acceptance == purchase.reference()?
                    && usage.body.bytes <= purchase.body.bytes
                    && usage.body.at >= start,
                "different transit receipt"
            );
            let amount = order.offer.body.charge(usage.body.bytes)?;
            if let Some(existing) = state.settled.get(&request) {
                ensure!(*existing == usage, "conflicting final reading");
                return Ok((None, amount));
            }
            Ok((Some(Event::Close(request, usage)), amount))
        })
    }
}
