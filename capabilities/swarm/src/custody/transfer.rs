use super::*;
use {
    crate::delivery::{Dispatch, FundedOrder, Parcel, Permit, Quote},
    runtime::Network,
};
impl State {
    fn outstanding(&self, viewer: Id) -> u64 {
        self.awaiting
            .values()
            .filter(|(v, _)| v.id == viewer)
            .map(|(_, b)| u64::from(b.bytes))
            .sum()
    }
    fn room(&self, viewer: Id) -> u64 {
        self.limit.map_or(u64::MAX, |limit| {
            limit.saturating_sub(self.outstanding(viewer))
        })
    }
}
#[derive(Serialize)]
pub struct Exposure {
    limit_per_viewer: Option<u64>,
    outstanding_bytes: u64,
    outstanding_dispatches: usize,
    dispatches: usize,
}
impl Custody<'_> {
    pub fn exposure(&self, bytes: Option<u64>) -> Result<Exposure> {
        self.stream.decide(|s, _| {
            Ok((
                bytes
                    .filter(|b| Some(*b) != s.limit)
                    .map(Event::ExposureLimit),
                Exposure {
                    limit_per_viewer: bytes.or(s.limit),
                    outstanding_bytes: s
                        .awaiting
                        .values()
                        .map(|(_, item)| u64::from(item.bytes))
                        .sum(),
                    outstanding_dispatches: s.awaiting.len(),
                    dispatches: s.dispatched.len(),
                },
            ))
        })
    }
    pub(crate) fn acknowledge(
        &self,
        caller: &Caller,
        ack: Signed<crate::delivery::Ack>,
    ) -> Result<()> {
        let actor = caller.for_service(self.wallet.credential(), Pattern::Command)?;
        ensure!(actor.id == ack.issuer.id, "wrong viewer");
        ack.verify(ack.issuer)?;
        self.stream.decide(|s, _| {
            let Some((viewer, item)) = s.awaiting.get(&ack.body.dispatch) else {
                return Ok((None, ()));
            };
            ensure!(
                ack.issuer == *viewer && ack.body.item == *item,
                "receipt differs from dispatch"
            );
            Ok((Some(Event::Acknowledged(ack)), ()))
        })
    }

    /// An operator uses its local wallet to let a specific viewer retrieve this inventory.
    pub fn permit(
        &self,
        agreement: Address,
        viewer: Credential,
        now: u64,
    ) -> Result<Signed<Permit>> {
        self.stream.decide(|s, _| {
            let a = &s
                .agreements
                .get(&agreement)
                .context("unknown agreement")?
                .body;
            ensure!(
                s.receipts.contains_key(&agreement) && !s.ended.contains(&agreement) && now < a.end,
                "inactive custody"
            );
            if let Some(p) = s.grants.get(&(agreement, viewer.id)) {
                ensure!(p.body.viewer == viewer, "credential conflict");
                return Ok((None, p.clone()));
            }
            let p = self.wallet.sign(Permit {
                offer: self.profile.reference()?,
                agreement,
                root: a.root,
                viewer,
                until: a.end,
            })?;
            Ok((Some(Event::DeliveryPermitted(p.clone())), p))
        })
    }
    /// Local operator consent, scoped to the inventory and existing viewer.
    pub fn allow_renewal(&self, agreement: Address, viewer: Id) -> Result<()> {
        self.stream.decide(|s, _| {
            ensure!(
                s.grants.contains_key(&(agreement, viewer)),
                "no original delivery permission"
            );
            Ok((
                (!s.renewable.contains(&(agreement, viewer)))
                    .then_some(Event::Renewable(agreement, viewer)),
                (),
            ))
        })
    }
    pub(crate) fn revoke_delegation(
        &self,
        caller: &Caller,
        withdrawal: crate::membership::Withdrawal,
    ) -> Result<Signed<protocol::authorization::RevocationReceipt>> {
        let actor = caller.for_service(self.wallet.credential(), Pattern::Command)?;
        let reference = withdrawal.verify(actor)?;
        let offer = &withdrawal.offer;
        self.stream.decide(|s, _| {
            if s.revoked_delegations.contains(&reference) {
                return Ok((None, ()));
            }
            ensure!(
                s.receipts.iter().any(|(id, receipt)| {
                    s.agreements[id].issuer == offer.issuer
                        && s.agreements[id].body.root == offer.body.root
                        && receipt
                            .reference()
                            .is_ok_and(|r| offer.body.receipts.contains(&r))
                }),
                "no matching custody receipt"
            );
            Ok((Some(Event::DelegationRevoked(withdrawal.claim)), ()))
        })?;
        protocol::authorization::RevocationReceipt::sign(
            self.wallet,
            "kerux/membership/1",
            reference,
        )
    }

    pub(crate) fn renew(
        &self,
        lab: &Network,
        caller: &Caller,
        renewal: crate::delivery::Renewal,
        now: u64,
    ) -> Result<Signed<Permit>> {
        let viewer = caller.for_service(self.wallet.credential(), Pattern::Command)?;
        let pass = renewal.pass;
        pass.verify_confirmation(lab, viewer, Some(&renewal.confirmation))?;
        let offer = &pass.purchase.offer;
        self.stream.decide(|s, _| {
            ensure!(
                !s.revoked_delegations.contains(&offer.reference()?),
                "membership delegation revoked"
            );
            let (_, old) = s
                .grants
                .iter()
                .find(|(key, p)| {
                    key.1 == viewer.id
                        && s.renewable.contains(key)
                        && p.body.root == offer.body.root
                        && s.agreements[&key.0].issuer == offer.issuer
                        && !s.ended.contains(&key.0)
                        && now < p.body.until
                        && s.receipts.get(&key.0).is_some_and(|r| {
                            r.reference()
                                .is_ok_and(|id| offer.body.receipts.contains(&id))
                        })
                })
                .context("household has not authorized permit renewal")?;
            if old.body.viewer == viewer {
                return Ok((None, old.clone()));
            }
            let replacement = self.wallet.sign(Permit {
                viewer,
                ..old.body.clone()
            })?;
            Ok((
                Some(Event::DeliveryPermitted(replacement.clone())),
                replacement,
            ))
        })
    }
    pub(crate) fn quotes(
        &self,
        caller: &Caller,
        root: Address,
        addresses: &[Address],
        now: u64,
    ) -> Result<Vec<Quote>> {
        let actor = caller.for_service(self.wallet.credential(), Pattern::Query)?;
        ensure!(
            !addresses.is_empty() && addresses.len() <= 64,
            "invalid quote batch"
        );
        let s = self.stream.state()?;
        let mut result = BTreeMap::new();
        let room = s.room(actor.id);
        for ((agreement, _), p) in &s.grants {
            let a = &s.agreements[agreement].body;
            if p.body.viewer != actor
                || a.root != root
                || now < a.start
                || now >= a.end
                || s.ended.contains(agreement)
            {
                continue;
            }
            for address in addresses {
                if let Ok(i) = a.inventory.binary_search_by_key(address, |b| b.address)
                    && u64::from(a.inventory[i].bytes) <= room
                    && self.directory.join(address.to_string()).try_exists()?
                {
                    result.entry(*address).or_insert_with(|| Quote {
                        permit: p.clone(),
                        item: a.inventory[i],
                    });
                }
            }
        }
        Ok(result.into_values().collect())
    }
    pub(crate) fn dispatch(
        &self,
        lab: &Network,
        caller: &Caller,
        order: &FundedOrder,
        now: u64,
    ) -> Result<Parcel> {
        let viewer = caller.for_service(self.wallet.credential(), Pattern::Command)?;
        order.request.verify(viewer)?;
        order.validate(lab, self.profile)?;
        let q = &order.request.body.quote;
        let p = &q.permit.body;
        self.stream.decide(|s, _| {
            let a = &s
                .agreements
                .get(&p.agreement)
                .context("unknown custody")?
                .body;
            ensure!(
                s.grants.get(&(p.agreement, viewer.id)) == Some(&q.permit)
                    && a.start <= now
                    && now < p.until
                    && !s.ended.contains(&p.agreement),
                "delivery grant inactive"
            );
            let i = a
                .inventory
                .binary_search_by_key(&q.item.address, |b| b.address)
                .map_err(|_| anyhow::anyhow!("block outside delivery grant"))?;
            ensure!(a.inventory[i] == q.item, "wrong contracted block length");
            let reference = order.request.reference()?;
            ensure!(
                !s.dispatched.contains(&reference),
                "order already dispatched"
            );
            ensure!(
                u64::from(q.item.bytes) <= s.room(viewer.id),
                "awaiting signed delivery receipts"
            );
            let bytes = Blocks::at(&self.directory).get(q.item.address)?;
            ensure!(
                bytes.len() == q.item.bytes as usize,
                "wrong ciphertext length"
            );
            let dispatch = self.wallet.sign(Dispatch {
                request: reference,
                reservation: order.funds.reference()?,
                item: q.item,
                served: now,
            })?;
            Ok((
                Some(Event::Sent {
                    request: reference,
                    dispatch: dispatch.reference()?,
                    viewer,
                    item: q.item,
                }),
                Parcel { dispatch, bytes },
            ))
        })
    }
}
