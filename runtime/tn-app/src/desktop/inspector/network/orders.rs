//! Join an outbox write to a later check by the exact desk and local order
//! reference. The signed instruction and the broker's files stay outside.
use super::{Command, Frame, Measurements};
use std::collections::BTreeMap;
use trust_network::{
    Address, Id,
    activity::{DeskResult, Detail, Event, Recipient, Scope},
};

#[derive(Default)]
struct Order {
    latest: u64,
    queued: Option<u64>,
    terms: Option<(u64, u64, u64)>,
    charge: Option<(u64, u64)>,
    result: Option<DeskResult>,
}

impl Order {
    fn record(&mut self, e: &Event, measures: &Measurements) {
        self.latest = e.sequence;
        match e.detail {
            Detail::OrderTerms {
                credits,
                ceiling,
                through,
            } => {
                self.queued = Some(e.sequence);
                self.terms = Some((credits, ceiling, through));
            }
            Detail::Charge { credits } => {
                // Repeated status checks can recover the same decision.
                self.charge.get_or_insert((e.sequence, credits));
                if let Some(r) = e.attempt.and_then(|id| measures.get(&id)?.desk_receipt) {
                    self.result = Some(r.result);
                    self.terms.get_or_insert((r.price, r.ceiling, r.through));
                }
            }
            _ => (),
        }
    }

    fn state(&self) -> String {
        match (self.result, self.charge, self.queued) {
            (Some(result), ..) => format!("{result:?} · verified"),
            (_, Some(_), _) => "Verified receipt".into(),
            (_, _, Some(_)) => "Pending · charge unknown".into(),
            _ => "Unknown".into(),
        }
    }
}

fn orders(events: &[Event], measures: &Measurements) -> BTreeMap<(Id, Address), Order> {
    let mut orders = BTreeMap::<_, Order>::new();
    for event in events {
        if let (Recipient::SimulatedDesk(id), Scope::Order(order)) = (event.recipient, event.scope)
        {
            orders
                .entry((id, order))
                .or_default()
                .record(event, measures);
        }
    }
    orders
}

impl Frame {
    pub(super) fn costs(&mut self, events: &[Event], measures: &Measurements) {
        self.columns = vec![
            "Order",
            "Quote",
            "Ceiling",
            "Charge",
            "Decision",
            "Simulated desk",
        ];
        let mut total = 0u128;
        let mut decisions = 0;
        let amount = |n: Option<u64>| n.map_or_else(|| "—".into(), |n| format!("{n} credits"));
        for ((desk, id), order) in orders(events, measures) {
            if let Some((_, charged)) = order.charge {
                total += u128::from(charged);
                decisions += 1;
            }
            self.row(
                format!("{desk}-{id}"),
                vec![
                    id.to_string(),
                    amount(order.terms.map(|t| t.0)),
                    amount(order.terms.map(|t| t.1)),
                    amount(order.charge.map(|(_, charged)| charged)),
                    order.state(),
                    desk.to_string(),
                ],
                Command::Select(order.charge.map_or(order.latest, |(id, _)| id)),
            );
        }
        if decisions == 0 {
            self.details
                .push("No simulated charges verified in this view.".into());
        } else {
            self.details.push(format!(
                "Simulated desk · {decisions} verified decisions · {total} credits"
            ));
        }
        self.details.push("Each order counts once. A queued instruction records agreed terms. Only a verified receipt establishes the charge.".into());
    }

    pub(super) fn order_evidence(
        &mut self,
        selected: &Event,
        events: &[Event],
        measures: &Measurements,
    ) {
        let (Recipient::SimulatedDesk(issuer), Scope::Order(reference)) =
            (selected.recipient, selected.scope)
        else {
            return;
        };
        let Some(order) = orders(events, measures).remove(&(issuer, reference)) else {
            return;
        };
        self.details
            .push(format!("Simulated desk {issuer} · {}", order.state()));
        if let Some((price, ceiling, through)) = order.terms {
            self.details.push(format!("Agreed terms · quoted {price} · ceiling {ceiling} credits · through {through} UTC seconds"));
        }
        if let Some(seq) = order.queued {
            self.details.push(format!("Local outbox write #{seq}"));
            if seq != selected.sequence {
                self.tool("Agreed terms", Command::Select(seq));
            }
        }
        if let Some((seq, charged)) = order.charge {
            self.details.push(format!(
                "Verified receipt #{seq} · issuer {issuer} · charged {charged} credits"
            ));
            if seq != selected.sequence {
                self.tool("Verified receipt", Command::Select(seq));
            }
        } else {
            self.details
                .push("No verified receipt here. Charge unknown.".into());
        }
    }
}
