//! Offers, delegations and accepted orders. The runner owns the order of grant,
//! acceptance and revocation events. Eligible work is the input KiB inspected.
use crate::{
    archive::{MAX_FILE, Share, unpack_bounded},
    circuit::{Caller, Pattern},
    crypto::{Address, Credential, Id, Signed, Statement, Wallet},
    store::{Aggregate, Stream},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct OrderId {
    pub production: Id,
    pub reference: Id,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Price {
    Fixed(u64),
    PerKiB(u64),
}
impl Price {
    pub fn amount(self, units: u64) -> Result<u64> {
        match self {
            Self::Fixed(n) => Ok(n),
            Self::PerKiB(rate) => rate.checked_mul(units).context("fee overflow"),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Terms {
    pub order: OrderId,
    pub collection: Id,
    pub input: Address,
    pub function: String,
    pub owner: Credential,
    pub collector: Credential,
    pub clearer: Credential,
    pub custodian: Credential,
    pub arbiter: Credential,
    pub price: Price,
    pub max_kib: u64,
    pub retry_until: u64,
    pub pickup_until: u64,
}
impl Statement for Terms {
    const SCHEMA: &'static str = "function/offer/1";
}
impl Terms {
    pub fn cap(&self) -> Result<u64> {
        self.price.amount(self.max_kib)
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.owner.id == self.order.production && self.function == "file-inspection/1",
            "unsupported order or function"
        );
        ensure!(
            self.retry_until <= self.pickup_until && self.max_kib > 0,
            "invalid offer limits"
        );
        self.cap()?;
        Ok(())
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub runner: Id,
    pub delegate: Credential,
    pub collection: Id,
    pub input: Option<Address>,
    pub max_fee: u64,
    pub total_budget: u64,
    pub through: u64,
}
impl Statement for Grant {
    const SCHEMA: &'static str = "function/purchase-grant/1";
}
impl Grant {
    pub(crate) fn covers(
        &self,
        runner: Id,
        delegate: Credential,
        terms: &Terms,
        at: u64,
    ) -> Result<()> {
        ensure!(
            self.runner == runner
                && self.delegate == delegate
                && self.collection == terms.collection
                && self.input.is_none_or(|input| input == terms.input)
                && self.max_fee >= terms.cap()?
                && at <= self.through,
            "purchase outside delegated scope"
        );
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Acceptance {
    pub offer: Address,
}
impl Statement for Acceptance {
    const SCHEMA: &'static str = "function/acceptance/1";
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Accepted {
    pub order: OrderId,
    pub offer: Address,
    pub acceptance: Address,
    pub grant: Address,
    pub entry: u64,
    pub recorded_at: u64,
}
impl Statement for Accepted {
    const SCHEMA: &'static str = "function/order-record/1";
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revocation {
    pub grant: Address,
    pub entry: u64,
}
impl Statement for Revocation {
    const SCHEMA: &'static str = "function/revocation/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderRecord {
    pub offer: Signed<Terms>,
    pub grant: Signed<Grant>,
    pub acceptance: Signed<Acceptance>,
    pub recorded: Signed<Accepted>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoricalAuthority {
    Established,
    Undetermined,
}

pub fn historical_authority(
    offer: &Signed<Terms>,
    grant: &Signed<Grant>,
    acceptance: &Signed<Acceptance>,
    record: Option<&Signed<Accepted>>,
    runner: Credential,
    owner: Credential,
) -> Result<HistoricalAuthority> {
    offer.verify(runner)?;
    offer.body.validate()?;
    ensure!(offer.body.owner == owner, "wrong production authority");
    grant.verify(owner)?;
    acceptance.verify(grant.body.delegate)?;
    ensure!(
        acceptance.body.offer == offer.reference()?,
        "acceptance identifies different terms"
    );
    let Some(record) = record else {
        return Ok(HistoricalAuthority::Undetermined);
    };
    record.verify(runner)?;
    let r = &record.body;
    ensure!(
        r.entry > 0
            && r.order == offer.body.order
            && r.offer == offer.reference()?
            && r.acceptance == acceptance.reference()?
            && r.grant == grant.reference()?,
        "order evidence mismatch"
    );
    ensure!(
        r.recorded_at <= offer.body.retry_until,
        "order accepted outside term"
    );
    grant
        .body
        .covers(runner.id, acceptance.issuer, &offer.body, r.recorded_at)?;
    Ok(HistoricalAuthority::Established)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inspection {
    pub bytes: u64,
    pub digest: Address,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Completion {
    pub order: OrderId,
    pub terms: Address,
    pub input: Address,
    pub output: Inspection,
    pub eligible_kib: u64,
}
impl Statement for Completion {
    const SCHEMA: &'static str = "function/completion/1";
}

#[derive(Serialize, Deserialize)]
pub enum FunctionEvent {
    GrantRecorded {
        reference: Address,
        grant: Signed<Grant>,
    },
    GrantRevoked(Signed<Revocation>),
    OrderAccepted {
        record: Box<OrderRecord>,
        committed: u64,
    },
    JobCompleted(Signed<Completion>),
}
struct RecordedGrant {
    grant: Signed<Grant>,
    cutoff: Option<Signed<Revocation>>,
    spent: u64,
}
#[derive(Default)]
struct OrderBook {
    grants: BTreeMap<Address, RecordedGrant>,
    orders: BTreeMap<OrderId, OrderRecord>,
    results: BTreeMap<OrderId, Signed<Completion>>,
}
impl Aggregate for OrderBook {
    type Event = FunctionEvent;
    fn apply(&mut self, event: &FunctionEvent) {
        match event {
            FunctionEvent::GrantRecorded { reference, grant } => {
                self.grants.insert(
                    *reference,
                    RecordedGrant {
                        grant: grant.clone(),
                        cutoff: None,
                        spent: 0,
                    },
                );
            }
            FunctionEvent::GrantRevoked(record) => {
                if let Some(grant) = self.grants.get_mut(&record.body.grant) {
                    grant.cutoff = Some(record.clone());
                }
            }
            FunctionEvent::OrderAccepted { record, committed } => {
                if let Some(grant) = self.grants.get_mut(&record.recorded.body.grant) {
                    grant.spent += committed;
                }
                self.orders
                    .insert(record.offer.body.order, record.as_ref().clone());
            }
            FunctionEvent::JobCompleted(result) => {
                self.results.insert(result.body.order, result.clone());
            }
        }
    }
}

pub struct Function<'a> {
    signer: &'a Wallet,
    stream: Stream<OrderBook>,
}
impl<'a> Function<'a> {
    pub fn at(root: &Path, signer: &'a Wallet) -> Self {
        Self {
            signer,
            stream: Stream::new(root.join(signer.id().to_string()).join("function")),
        }
    }
    pub fn offer(&self, terms: Terms) -> Result<Signed<Terms>> {
        terms.validate()?;
        self.signer.sign(terms)
    }
    pub fn grant(&self, caller: &Caller, grant: Signed<Grant>) -> Result<Address> {
        grant.verify(caller.for_service(self.signer.credential(), Pattern::Command)?)?;
        ensure!(grant.body.runner == self.signer.id(), "wrong runner");
        let reference = grant.reference()?;
        self.stream.decide(|s, _| {
            let event = (!s.grants.contains_key(&reference))
                .then_some(FunctionEvent::GrantRecorded { reference, grant });
            Ok((event, reference))
        })
    }
    pub fn revoke(&self, caller: &Caller, reference: Address) -> Result<Signed<Revocation>> {
        let owner = caller.for_service(self.signer.credential(), Pattern::Command)?;
        self.stream.decide(|state, revision| {
            let grant = state.grants.get(&reference).context("grant unknown")?;
            ensure!(grant.grant.issuer.id == owner.id, "grant issuer required");
            if let Some(prior) = &grant.cutoff {
                return Ok((None, prior.clone()));
            }
            let record = self.signer.sign(Revocation {
                grant: reference,
                entry: revision + 1,
            })?;
            Ok((Some(FunctionEvent::GrantRevoked(record.clone())), record))
        })
    }
    pub fn accept(
        &self,
        caller: &Caller,
        offer: Signed<Terms>,
        acceptance: Signed<Acceptance>,
        reference: Address,
        now: u64,
    ) -> Result<OrderRecord> {
        let delegate = caller.for_service(self.signer.credential(), Pattern::Command)?;
        offer.verify(self.signer.credential())?;
        offer.body.validate()?;
        acceptance.verify(delegate)?;
        let offer_ref = offer.reference()?;
        ensure!(
            acceptance.body.offer == offer_ref && now <= offer.body.retry_until,
            "wrong offer or retry term expired"
        );
        self.stream.decide(|s, revision| {
            let recorded_grant = s.grants.get(&reference).context("grant unknown")?;
            let grant = &recorded_grant.grant;
            ensure!(
                recorded_grant.cutoff.is_none() && grant.issuer == offer.body.owner,
                "grant revoked or wrong issuer"
            );
            grant
                .body
                .covers(self.signer.id(), delegate, &offer.body, now)?;
            if let Some(old) = s.orders.get(&offer.body.order) {
                ensure!(
                    old.offer == offer && old.acceptance == acceptance && old.grant == *grant,
                    "order reference conflict"
                );
                return Ok((None, old.clone()));
            }
            let committed = offer.body.cap()?;
            ensure!(
                committed <= grant.body.total_budget.saturating_sub(recorded_grant.spent),
                "delegated budget exhausted"
            );
            let recorded = self.signer.sign(Accepted {
                order: offer.body.order,
                offer: offer_ref,
                acceptance: acceptance.reference()?,
                grant: reference,
                entry: revision + 1,
                recorded_at: now,
            })?;
            let record = OrderRecord {
                offer,
                grant: grant.clone(),
                acceptance,
                recorded,
            };
            Ok((
                Some(FunctionEvent::OrderAccepted {
                    record: Box::new(record.clone()),
                    committed,
                }),
                record,
            ))
        })
    }

    /// Worker-side action. IO runs outside the acceptance lock. A retried
    /// completion races only to install the first result for the pinned order.
    pub fn execute(
        &self,
        order: OrderId,
        share: &Share,
        fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    ) -> Result<Signed<Completion>> {
        let state = self.stream.state()?;
        let record = state.orders.get(&order).context("unknown order")?;
        ensure!(share.root == record.offer.body.input, "wrong input edition");
        if let Some(old) = state.results.get(&order) {
            return Ok(old.clone());
        }
        let budget = record
            .offer
            .body
            .max_kib
            .saturating_mul(1024)
            .min(MAX_FILE as u64) as usize;
        let input = unpack_bounded(share, budget, fetch)?;
        let eligible_kib = (input.len() as u64).div_ceil(1024);
        ensure!(
            eligible_kib <= record.offer.body.max_kib,
            "job resource limit exceeded"
        );
        let result = self.signer.sign(Completion {
            order,
            terms: record.offer.reference()?,
            input: share.root,
            output: Inspection {
                bytes: input.len() as u64,
                digest: Address::of(&input),
            },
            eligible_kib,
        })?;
        self.stream.decide(|s, _| {
            if let Some(old) = s.results.get(&order) {
                return Ok((None, old.clone()));
            }
            Ok((Some(FunctionEvent::JobCompleted(result.clone())), result))
        })
    }
    pub fn collect(&self, caller: &Caller, order: OrderId, now: u64) -> Result<Signed<Completion>> {
        let reader = caller.for_service(self.signer.credential(), Pattern::Query)?;
        let state = self.stream.state()?;
        let record = state.orders.get(&order).context("unknown order")?;
        ensure!(
            reader == record.offer.body.collector && now <= record.offer.body.pickup_until,
            "no effective pickup authority"
        );
        state.results.get(&order).cloned().context("result pending")
    }
    pub fn count(&self) -> Result<usize> {
        self.stream.project(0, |n, e| {
            if matches!(e, FunctionEvent::OrderAccepted { .. }) {
                *n += 1
            }
        })
    }
}
