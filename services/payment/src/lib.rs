//! The custodian controls a balance in its own units. Reservation, release,
//! posting and request deduplication are decisions in one provider stream.
pub mod budget;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use {
    circuit::{Caller, Pattern},
    crypto::{Address, Credential, Id, Signed, Statement, Wallet},
    orders::OrderId,
    store::{Aggregate, Stream},
};

pub use arbitration::Ruling;
pub use funding::*;
#[derive(Serialize, Deserialize)]
pub enum PaymentEvent {
    LimitAuthorized(Signed<budget::Limit>),
    LimitedReservation {
        purpose: Address,
        funds: Box<Signed<Funding>>,
    },
    ClearinghouseAdmitted(Credential),
    CreditsIssued {
        operation: Id,
        owner: Id,
        amount: u64,
    },
    FundsReserved(Box<Signed<Funding>>),
    InstallmentsReserved(Vec<Signed<Funding>>),
    HoldPlaced {
        operation: Id,
        actor: Credential,
        order: OrderId,
        dispute: Id,
    },
    HoldJoined {
        operation: Id,
        actor: Credential,
        order: OrderId,
        dispute: Id,
    },
    HoldResolved {
        order: OrderId,
        ruling: Signed<Ruling>,
    },
    UnusedFundsReturned(OrderId),
    FundsPosted(Signed<Posting>),
    AwardPosted {
        posting: Signed<Posting>,
        ruling: Signed<Ruling>,
    },
}

#[derive(Default, Serialize, Deserialize)]
struct Accounts {
    #[serde(with = "store::pairs")]
    issuances: BTreeMap<Id, (Id, u64)>,
    #[serde(with = "store::pairs")]
    issued: BTreeMap<Id, u64>,
    #[serde(with = "store::pairs")]
    limits: BTreeMap<(Id, Address), Signed<budget::Limit>>,
    #[serde(with = "store::pairs")]
    assignments: BTreeMap<OrderId, Address>,
    clearers: BTreeSet<(Id, [u8; 32])>,
    #[serde(with = "store::pairs")]
    available: BTreeMap<Id, u64>,
    #[serde(with = "store::pairs")]
    reserves: BTreeMap<OrderId, Signed<Funding>>,
    #[serde(with = "store::pairs")]
    hold_requests: BTreeMap<Id, (Credential, OrderId, Id)>,
    #[serde(with = "store::pairs")]
    held: BTreeMap<OrderId, Id>,
    #[serde(with = "store::pairs")]
    rulings: BTreeMap<Id, Signed<Ruling>>,
    returned: BTreeSet<OrderId>,
    #[serde(with = "store::pairs")]
    posted: BTreeMap<OrderId, Signed<Posting>>,
}
impl Accounts {
    fn reserve(&mut self, r: &Signed<Funding>) {
        *self.available.entry(r.body.payer.id).or_default() -= r.body.limit;
        self.reserves.insert(r.body.order, r.clone());
    }
    fn refund(&mut self, order: OrderId) {
        self.returned.insert(order);
        *self.available.entry(order.production).or_default() += self.reserves[&order].body.limit;
    }
    fn open(&self, order: OrderId) -> bool {
        self.reserves.contains_key(&order)
            && !self.returned.contains(&order)
            && !self.posted.contains_key(&order)
    }
}
impl Aggregate for Accounts {
    const PROJECT: bool = true;
    fn projection_name() -> &'static str {
        "trust_internet::payment::Accounts"
    }

    fn encode(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec(self)?)
    }
    fn restore(bytes: &[u8]) -> Result<Self> {
        Ok(serde_json::from_slice(bytes)?)
    }
    type Event = PaymentEvent;
    fn apply(&mut self, event: &PaymentEvent) {
        match event {
            PaymentEvent::ClearinghouseAdmitted(p) => {
                self.clearers.insert((p.id, p.key));
            }
            PaymentEvent::CreditsIssued {
                operation,
                owner,
                amount,
            } => {
                self.issuances.insert(*operation, (*owner, *amount));
                *self.issued.entry(*owner).or_default() += amount;
                *self.available.entry(*owner).or_default() += amount;
            }
            PaymentEvent::LimitAuthorized(s) => {
                self.limits
                    .insert((s.body.payer, s.body.purpose), s.clone());
            }
            PaymentEvent::LimitedReservation { purpose, funds } => {
                self.assignments.insert(funds.body.order, *purpose);
                self.reserve(funds);
            }
            PaymentEvent::FundsReserved(r) => self.reserve(r),
            PaymentEvent::InstallmentsReserved(rs) => rs.iter().for_each(|r| self.reserve(r)),
            PaymentEvent::HoldPlaced {
                operation,
                actor,
                order,
                dispute,
            } => {
                self.hold_requests
                    .insert(*operation, (*actor, *order, *dispute));
                self.held.insert(*order, *dispute);
            }
            PaymentEvent::HoldJoined {
                operation,
                actor,
                order,
                dispute,
            } => {
                self.hold_requests
                    .insert(*operation, (*actor, *order, *dispute));
            }
            PaymentEvent::HoldResolved { order, ruling } => {
                self.held.remove(order);
                self.rulings.insert(ruling.body.dispute, ruling.clone());
                if !ruling.body.allow_posting {
                    self.refund(*order);
                }
            }
            PaymentEvent::UnusedFundsReturned(order) => self.refund(*order),
            PaymentEvent::AwardPosted { posting: r, .. } | PaymentEvent::FundsPosted(r) => {
                if let PaymentEvent::AwardPosted { ruling, .. } = event {
                    self.held.remove(&r.body.order);
                    self.rulings.insert(ruling.body.dispute, ruling.clone());
                }
                *self.available.entry(r.body.payee).or_default() += r.body.paid;
                *self.available.entry(r.body.order.production).or_default() += r.body.released;
                self.posted.insert(r.body.order, r.clone());
            }
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Balance {
    pub available: u64,
    pub reserved: u64,
    pub postings: u64,
}
#[derive(Debug, Serialize, Deserialize)]
pub struct ReservationStatus {
    pub funding: Signed<Funding>,
    pub dispute: Option<Id>,
    pub refunded: bool,
    pub posting: Option<Signed<Posting>>,
}
pub struct Payment<'a> {
    signer: &'a Wallet,
    stream: Stream<Accounts>,
}
impl<'a> Payment<'a> {
    pub fn at(root: &Path, signer: &'a Wallet) -> Self {
        Self {
            signer,
            stream: Stream::new(root.join(signer.id().to_string()).join("payment")),
        }
    }
    pub fn rebuild(&self) -> Result<Address> {
        self.stream.rebuild()
    }
    pub fn admit(&self, clearer: Credential) -> Result<()> {
        self.stream.decide(|s, _| {
            Ok((
                (!s.clearers.contains(&(clearer.id, clearer.key)))
                    .then_some(PaymentEvent::ClearinghouseAdmitted(clearer)),
                (),
            ))
        })
    }
    /// An opening allocation is a single instruction per account in this ledger.
    pub fn issue_opening(&self, owner: Id, amount: u64) -> Result<()> {
        let key = serde_json::to_vec(&("payment/opening/1", owner))?;
        self.issue(Id::for_obligation(Address::of(&key)), owner, amount)
    }
    /// Keep the operation ID across retries. Choose a fresh one for a top-up.
    pub fn issue(&self, operation: Id, owner: Id, amount: u64) -> Result<()> {
        self.stream.decide(|s, _| {
            if let Some(prior) = s.issuances.get(&operation) {
                ensure!(*prior == (owner, amount), "conflicting credit issuance");
                return Ok((None, ()));
            }
            // All issued credits remain inside this closed demonstration ledger.
            let circulating = s.available.values().copied().sum::<u64>();
            let locked = s
                .reserves
                .iter()
                .filter(|(id, _)| s.open(**id))
                .map(|(_, r)| r.body.limit)
                .sum::<u64>();
            circulating
                .checked_add(locked)
                .and_then(|n| n.checked_add(amount))
                .context("credit supply overflow")?;
            Ok((
                Some(PaymentEvent::CreditsIssued {
                    operation,
                    owner,
                    amount,
                }),
                (),
            ))
        })
    }
    pub fn reserve(&self, caller: &Caller, terms: Funding, now: u64) -> Result<Signed<Funding>> {
        self.reserve_many(caller, vec![terms], now)?
            .pop()
            .context("missing reservation")
    }
    /// Make the entire installment schedule affordable under one account lock.
    /// An existing, exactly matching reservation contributes zero new liability.
    pub fn reserve_many(
        &self,
        caller: &Caller,
        terms: Vec<Funding>,
        now: u64,
    ) -> Result<Vec<Signed<Funding>>> {
        self.reserve_group(caller, terms, now, None)
    }
    fn reserve_group(
        &self,
        caller: &Caller,
        terms: Vec<Funding>,
        now: u64,
        purpose: Option<Address>,
    ) -> Result<Vec<Signed<Funding>>> {
        let payer = caller.for_service(self.signer.credential(), Pattern::Command)?;
        ensure!(
            (1..=128).contains(&terms.len()),
            "invalid reservation batch size"
        );
        let mut seen = BTreeSet::new();
        for t in &terms {
            ensure!(
                payer == t.payer
                    && payer.id == t.order.production
                    && t.custodian == self.signer.credential(),
                "wrong funding authority or custodian"
            );
            ensure!(
                t.unit == Unit::CooperativeCredit,
                "unsupported account unit"
            );
            ensure!(seen.insert(t.order), "duplicate funding order");
        }
        self.stream.decide(|s, _| {
            // Allocation, the payer's available credits and all outstanding holds
            // are examined under the same lock as the reservation append.
            let remaining = purpose
                .map(|p| s.usage(payer.id, p).map(|u| u.unused))
                .transpose()?;
            let mut debit = 0u64;
            let mut fresh = Vec::new();
            let mut receipts = Vec::new();
            for t in terms {
                if let Some(prior) = s.reserves.get(&t.order) {
                    ensure!(
                        prior.body == t && s.assignments.get(&t.order).copied() == purpose,
                        "reservation terms conflict"
                    );
                    ensure!(
                        purpose.is_none() || !s.returned.contains(&t.order),
                        "reservation already refunded"
                    );
                    receipts.push(prior.clone());
                    continue;
                }
                ensure!(now <= t.through, "funding terms expired");
                ensure!(
                    s.clearers.contains(&(t.clearer.id, t.clearer.key)),
                    "unrecognized clearinghouse"
                );
                debit = debit
                    .checked_add(t.limit)
                    .context("funding total overflow")?;
                ensure!(
                    s.available.get(&payer.id).copied().unwrap_or_default() >= debit,
                    "insufficient available credits"
                );
                ensure!(
                    remaining.is_none_or(|cap| debit <= cap),
                    "delivery spending limit reached"
                );
                let r = self.signer.sign(t)?;
                fresh.push(r.clone());
                receipts.push(r);
            }
            let event = match fresh.len() {
                0 => None,
                1 => fresh.pop().map(|r| match purpose {
                    Some(purpose) => PaymentEvent::LimitedReservation {
                        purpose,
                        funds: Box::new(r),
                    },
                    None => PaymentEvent::FundsReserved(Box::new(r)),
                }),
                _ => {
                    ensure!(
                        purpose.is_none(),
                        "limited reservations require individual orders"
                    );
                    Some(PaymentEvent::InstallmentsReserved(fresh))
                }
            };
            Ok((event, receipts))
        })
    }
    /// Recover the original dispute even after resolution or posting.
    pub fn hold(&self, caller: &Caller, operation: Id, terms: &Funding, now: u64) -> Result<Id> {
        let actor = caller.for_service(self.signer.credential(), Pattern::Command)?;
        let order = terms.order;
        self.stream.decide(|s, _| {
            let funds = s.reserves.get(&order).context("unknown reservation")?;
            ensure!(
                actor == funds.body.payer || actor == funds.body.clearer,
                "no dispute authority"
            );
            ensure!(funds.body == *terms, "conflicting hold terms");
            if let Some(&(who, previous, dispute)) = s.hold_requests.get(&operation) {
                ensure!(
                    who == actor && previous == order,
                    "conflicting hold request"
                );
                return Ok((None, dispute));
            }
            ensure!(s.open(order), "reservation closed");
            if let Some(&dispute) = s.held.get(&order) {
                return Ok((
                    Some(PaymentEvent::HoldJoined {
                        operation,
                        actor,
                        order,
                        dispute,
                    }),
                    dispute,
                ));
            }
            ensure!(now <= terms.through, "installment claim expired");
            let dispute = Id::new()?;
            Ok((
                Some(PaymentEvent::HoldPlaced {
                    operation,
                    actor,
                    order,
                    dispute,
                }),
                dispute,
            ))
        })
    }
    pub fn resolve(&self, caller: &Caller, order: OrderId, ruling: Signed<Ruling>) -> Result<()> {
        caller.for_service(self.signer.credential(), Pattern::Command)?;
        self.stream.decide(|s, _| {
            let funds = s.reserves.get(&order).context("unknown reservation")?;
            ruling.verify(funds.body.arbiter)?;
            ensure!(
                ruling.body.reservation == funds.reference()?,
                "wrong reservation for ruling"
            );
            if let Some(prior) = s.rulings.get(&ruling.body.dispute) {
                ensure!(prior == &ruling, "conflicting dispute disposition");
                return Ok((None, ()));
            }
            ensure!(
                s.held.get(&order) == Some(&ruling.body.dispute),
                "no matching held reservation"
            );
            Ok((Some(PaymentEvent::HoldResolved { order, ruling }), ()))
        })
    }
    pub fn refund_expired(&self, caller: &Caller, order: OrderId, now: u64) -> Result<()> {
        let actor = caller.for_service(self.signer.credential(), Pattern::Command)?;
        self.stream.decide(|s, _| {
            let fund = s.reserves.get(&order).context("unknown reservation")?;
            ensure!(
                actor.id == order.production && now > fund.body.through,
                "release terms unmet"
            );
            if s.returned.contains(&order) {
                return Ok((None, ()));
            }
            ensure!(
                s.open(order) && !s.held.contains_key(&order),
                "reservation closed or held"
            );
            Ok((Some(PaymentEvent::UnusedFundsReturned(order)), ()))
        })
    }
    pub fn post(
        &self,
        caller: &Caller,
        instruction: Signed<Instruction>,
        now: u64,
    ) -> Result<Signed<Posting>> {
        self.post_instruction(caller, instruction, None, now)
    }
    /// An explicit award settles the named dispute under the same account lock
    /// as the posting, including when arbitration outlives the claim window.
    pub fn post_award(
        &self,
        caller: &Caller,
        instruction: Signed<Instruction>,
        ruling: Signed<Ruling>,
        now: u64,
    ) -> Result<Signed<Posting>> {
        self.post_instruction(caller, instruction, Some(ruling), now)
    }
    fn post_instruction(
        &self,
        caller: &Caller,
        instruction: Signed<Instruction>,
        ruling: Option<Signed<Ruling>>,
        now: u64,
    ) -> Result<Signed<Posting>> {
        caller.for_service(self.signer.credential(), Pattern::Command)?;
        self.stream.decide(|s, _| {
            let act = &instruction.body;
            let funds = s.reserves.get(&act.order).context("unknown reservation")?;
            instruction.verify(funds.body.clearer)?;
            if let Some(r) = &ruling {
                r.verify(funds.body.arbiter)?;
                ensure!(
                    r.body.allow_posting && r.body.reservation == funds.reference()?,
                    "wrong arbitration award"
                );
                ensure!(
                    s.held.get(&act.order) == Some(&r.body.dispute)
                        || s.rulings.get(&r.body.dispute) == Some(r),
                    "no matching award"
                );
            }
            let reference = instruction.reference()?;
            if let Some(prior) = s.posted.get(&act.order) {
                ensure!(
                    prior.body.instruction == reference,
                    "conflicting obligation disposition"
                );
                return Ok((None, prior.clone()));
            }
            ensure!(
                s.open(act.order)
                    && (ruling.is_some()
                        || (!s.held.contains_key(&act.order) && now <= funds.body.through)),
                "reservation closed, held or expired"
            );
            ensure!(
                act.reservation == funds.reference()?
                    && act.payee == funds.body.payee.id
                    && act.unit == funds.body.unit
                    && act.amount <= funds.body.limit,
                "instruction exceeds funding terms"
            );
            let receipt = self.signer.sign(Posting {
                instruction: reference,
                order: act.order,
                payee: act.payee,
                unit: act.unit,
                paid: act.amount,
                released: funds.body.limit - act.amount,
            })?;
            let event = match ruling {
                Some(ruling) => PaymentEvent::AwardPosted {
                    posting: receipt.clone(),
                    ruling,
                },
                None => PaymentEvent::FundsPosted(receipt.clone()),
            };
            Ok((Some(event), receipt))
        })
    }
    pub fn reservation(&self, order: OrderId) -> Result<ReservationStatus> {
        let mut state = self.stream.state()?;
        Ok(ReservationStatus {
            funding: state
                .reserves
                .remove(&order)
                .context("unknown reservation")?,
            dispute: state.held.get(&order).copied(),
            refunded: state.returned.contains(&order),
            posting: state.posted.remove(&order),
        })
    }
    pub fn balance(&self, owner: Id) -> Result<Balance> {
        #[derive(Default)]
        struct StatementView {
            balance: Balance,
            open: BTreeMap<OrderId, u64>,
        }
        impl StatementView {
            fn reserve(&mut self, funds: &Signed<Funding>) {
                self.open.insert(funds.body.order, funds.body.limit);
                self.balance.available -= funds.body.limit;
                self.balance.reserved += funds.body.limit;
            }
            fn release(&mut self, order: &OrderId) {
                if let Some(held) = self.open.remove(order) {
                    self.balance.reserved -= held;
                    self.balance.available += held;
                }
            }
        }
        let view = self
            .stream
            .project(StatementView::default(), |view, event| match event {
                PaymentEvent::CreditsIssued {
                    owner: credited,
                    amount,
                    ..
                } if *credited == owner => view.balance.available += amount,
                PaymentEvent::FundsReserved(funds)
                | PaymentEvent::LimitedReservation { funds, .. }
                    if funds.body.payer.id == owner =>
                {
                    view.reserve(funds)
                }
                PaymentEvent::InstallmentsReserved(rs) => rs
                    .iter()
                    .filter(|r| r.body.payer.id == owner)
                    .for_each(|r| view.reserve(r)),
                PaymentEvent::UnusedFundsReturned(order) => view.release(order),
                PaymentEvent::HoldResolved { order, ruling } if !ruling.body.allow_posting => {
                    view.release(order)
                }
                PaymentEvent::AwardPosted { posting, .. } | PaymentEvent::FundsPosted(posting) => {
                    if posting.body.order.production == owner {
                        view.release(&posting.body.order);
                        view.balance.available -= posting.body.paid;
                        view.balance.postings += 1;
                    }
                    if posting.body.payee == owner {
                        view.balance.available += posting.body.paid;
                    }
                }
                _ => {}
            })?;
        Ok(view.balance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::Barrier, thread};

    #[test]
    fn issuance_recovers_one_credit_per_instruction() -> Result<()> {
        let custodian = Wallet::new()?;
        let root = std::env::temp_dir().join(format!("payment-{}", custodian.id()));
        let owner = Id::new()?;
        let first = Id::new()?;
        let race = || -> Result<()> {
            let gate = Barrier::new(2);
            let issue = || {
                let payment = Payment::at(&root, &custodian);
                gate.wait();
                payment.issue(first, owner, 50)
            };
            thread::scope(|scope| {
                let other = scope.spawn(issue);
                issue()?;
                other.join().unwrap()
            })
        };

        race()?;
        let payment = Payment::at(&root, &custodian);
        assert_eq!(payment.balance(owner)?.available, 50);
        payment.issue(Id::new()?, owner, 50)?;
        let digest = payment.rebuild()?;
        race()?;
        assert!(payment.issue(first, owner, 51).is_err());
        assert!(payment.issue(first, Id::new()?, 50).is_err());
        assert_eq!(payment.rebuild()?, digest);
        assert_eq!(payment.stream.project(0, |n, _| *n += 1)?, 2);
        assert_eq!(payment.balance(owner)?.available, 100);
        assert_eq!(payment.participant(owner)?.body.issued, 100);

        // A refusal consumes no ID. At the supply limit only retries can succeed.
        assert!(payment.issue_opening(owner, u64::MAX).is_err());
        payment.issue_opening(owner, u64::MAX - 100)?;
        payment.issue_opening(owner, u64::MAX - 100)?;
        assert!(payment.issue_opening(owner, 1).is_err());
        payment.issue(first, owner, 50)?;
        assert_eq!(payment.balance(owner)?.available, u64::MAX);
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
}
