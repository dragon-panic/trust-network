//! Offers, delegations and accepted orders. The runner owns the order of grant,
//! acceptance and revocation events. Eligible work is the input KiB inspected.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};
use {
    circuit::{Caller, Pattern},
    crypto::{Address, Signed, Wallet},
    objects::{MAX_FILE, Share, unpack_bounded},
    store::{Aggregate, Stream},
};

pub use orders::*;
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
