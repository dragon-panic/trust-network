use super::*;
use {
    crate::delivery::{Dispatch, FundedOrder, Parcel, Quote},
    service_host::Network,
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

    pub(crate) fn quotes(
        &self,
        caller: &Caller,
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
        for (id, agreement) in &s.agreements {
            let a = &agreement.body;
            if !s.receipts.contains_key(id) || s.ended.contains(id) || now < a.start || now >= a.end
            {
                continue;
            }
            for address in addresses {
                if let Ok(i) = a.inventory.binary_search_by_key(address, |b| b.address)
                    && u64::from(a.inventory[i].bytes) <= room
                    && self.directory.join(address.to_string()).try_exists()?
                    && !result.contains_key(address)
                {
                    let expires = a
                        .end
                        .min(now.saturating_add(inventory::market::QUOTE_SECONDS));
                    result.insert(
                        *address,
                        Quote::issue(self.wallet, self.profile, a.inventory[i], expires)?,
                    );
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
        let item = q.item();
        self.stream.decide(|s, _| {
            ensure!(now < q.expires(), "expired delivery quote");
            ensure!(
                s.agreements
                    .iter()
                    .any(|(id, a)| s.receipts.contains_key(id)
                        && !s.ended.contains(id)
                        && a.body.start <= now
                        && now < a.body.end
                        && a.body
                            .inventory
                            .binary_search_by_key(&item.address, |b| b.address)
                            .is_ok_and(|i| a.body.inventory[i] == item)),
                "block unavailable"
            );
            let reference = order.request.reference()?;
            ensure!(
                !s.dispatched.contains(&reference),
                "order already dispatched"
            );
            ensure!(
                u64::from(item.bytes) <= s.room(viewer.id),
                "awaiting signed delivery receipts"
            );
            let bytes = Blocks::at(&self.directory).get(item.address)?;
            ensure!(
                bytes.len() == item.bytes as usize,
                "wrong ciphertext length"
            );
            let dispatch = self.wallet.sign(Dispatch {
                request: reference,
                reservation: order.funds.reference()?,
                item,
                served: now,
            })?;
            Ok((
                Some(Event::Sent {
                    request: reference,
                    dispatch: dispatch.reference()?,
                    viewer,
                    item,
                }),
                Parcel { dispatch, bytes },
            ))
        })
    }
}
