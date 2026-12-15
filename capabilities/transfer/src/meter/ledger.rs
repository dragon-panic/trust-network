//! The screening adapter accounts for a viewer's purchased metered service.
//! An unrelated buyer can still purchase the same blocks directly.
use super::*;
use crypto::Id;
use std::collections::{BTreeMap, BTreeSet};
use store::{Aggregate, Stream};

#[derive(Serialize, Deserialize)]
pub struct DeliveryBalance {
    pub viewer: Id,
    pub authorization: Address,
    pub observed_at: u64,
    pub dispatched_bytes: u64,
    pub spendable_bytes: u64,
}
impl Statement for DeliveryBalance {
    const SCHEMA: &'static str = "screening/balance/1";
}

#[derive(Default)]
struct State {
    bytes: BTreeMap<Address, u64>,
    requests: BTreeSet<Address>,
}
type Row = (Signed<Batch>, Signed<Report>);
impl Aggregate for State {
    type Event = Row;
    fn apply(&mut self, (order, report): &Row) {
        self.requests.insert(report.body.request);
        *self.bytes.entry(order.body.authorization).or_default() += report
            .body
            .entries
            .iter()
            .map(|e| u64::from(e.bytes))
            .sum::<u64>();
    }
}
fn stream(lab: &Network, host: &Wallet) -> Stream<State> {
    Stream::new(
        lab.providers
            .join(host.id().to_string())
            .join("screening-dispatches"),
    )
}

pub fn traffic(lab: &Network, host: &Wallet) -> Result<u64> {
    Ok(stream(lab, host).state()?.bytes.values().sum())
}

pub fn balance(
    lab: &Network,
    host: &Wallet,
    caller: &Caller,
    terms: &Signed<Terms>,
) -> Result<Signed<DeliveryBalance>> {
    terms.verify(lab.attachment.role("clearer")?)?;
    let actor = caller.for_service(host.credential(), Pattern::Query)?;
    ensure!(
        actor.id == terms.body.viewer.id && terms.body.providers.contains(&host.credential()),
        "incorrect viewer or provider"
    );
    let authorization = terms.reference()?;
    let dispatched_bytes = stream(lab, host)
        .state()?
        .bytes
        .get(&authorization)
        .copied()
        .unwrap_or(0);
    host.sign(DeliveryBalance {
        viewer: actor.id,
        authorization,
        observed_at: now()?,
        dispatched_bytes,
        spendable_bytes: if actor == terms.body.viewer {
            terms.body.allowance.saturating_sub(dispatched_bytes)
        } else {
            0
        },
    })
}

pub(super) fn commit(
    lab: &Network,
    host: &Wallet,
    limit: u64,
    order: Signed<Batch>,
    sent: &Signed<Report>,
) -> Result<u64> {
    stream(lab, host).decide(|state, revision| {
        ensure!(
            !state.requests.contains(&sent.body.request),
            "batch was already dispatched"
        );
        let used = state
            .bytes
            .get(&order.body.authorization)
            .copied()
            .unwrap_or(0);
        let bytes = sent
            .body
            .entries
            .iter()
            .map(|e| u64::from(e.bytes))
            .sum::<u64>();
        ensure!(
            bytes <= limit.saturating_sub(used),
            "delivery byte limit exceeded"
        );
        Ok((Some((order, sent.clone())), revision))
    })
}

pub(super) fn reports(
    lab: &Network,
    host: &Wallet,
    authorization: Option<Address>,
) -> Result<Vec<Row>> {
    let rows = stream(lab, host).project(Vec::new(), |rows, event| {
        if authorization.is_none_or(|a| a == event.0.body.authorization) {
            rows.push(event.clone())
        }
    })?;
    for (order, report) in &rows {
        report.verify(host.credential())?;
        ensure!(
            order.reference()? == report.body.request,
            "unrelated screening report"
        );
    }
    Ok(rows)
}
