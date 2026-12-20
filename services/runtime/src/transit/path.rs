//! The provider selects directed links. The workshop considers an approved
//! carrier's service level and maximum charge before signing an acceptance.
use super::*;
use client::Delivery;
use std::collections::BTreeSet;
use std::time::Instant;

/// Properties of a TN payload stream on an installed neighbor connection.
/// QUIC repairs packet loss. A broken stream requires a fresh circuit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Service {
    OrderedReliableQuicWithServiceTls,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub from: Id,
    pub to: Id,
    pub pool: Id,
    pub max_payload: usize,
    pub service: Service,
}

impl Link {
    pub fn quic(from: Id, to: Id, pool: Id) -> Self {
        Self {
            from,
            to,
            pool,
            max_payload: transport::link::MAX_PAYLOAD,
            service: Service::OrderedReliableQuicWithServiceTls,
        }
    }
}

pub struct Path {
    pub provider: Credential,
    pub links: Vec<Link>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    Unavailable,
    Expired,
    OverBudget,
    UnknownOutcome,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "delivery unavailable",
            Self::Expired => "expired delivery terms",
            Self::OverBudget => "over budget",
            Self::UnknownOutcome => "unknown transit outcome",
        })
    }
}
impl std::error::Error for Refusal {}

impl Path {
    /// Check the downstream direction independently. A cycle, change of
    /// destination or disconnected segment cannot extend a published route.
    pub fn pools(&self, source: Id, destination: Id) -> Result<BTreeSet<Id>> {
        let mut previous = source;
        let mut visited = BTreeSet::from([source]);
        let mut pools = BTreeSet::new();
        ensure!(!self.links.is_empty(), "missing transit links");
        for link in &self.links {
            ensure!(
                link.from == previous
                    && visited.insert(link.to)
                    && (1..=transport::link::MAX_PAYLOAD).contains(&link.max_payload),
                "invalid directional link"
            );
            previous = link.to;
            pools.insert(link.pool);
        }
        ensure!(previous == destination, "wrong destination");
        Ok(pools)
    }

    /// Only consider locally approved alternatives. This check bounds an
    /// individual order. Budget::reserve serializes the workshop's total.
    pub fn check(
        &self,
        endpoints: (Id, Id),
        offer: &Signed<Offer>,
        bytes: u64,
        delivery: Delivery,
        now: u64,
    ) -> Result<u64> {
        offer.verify(self.provider)?;
        let terms = &offer.body;
        terms.validate()?;
        let pools = self.pools(endpoints.0, endpoints.1)?;
        ensure!(
            pools.contains(&terms.pool)
                && terms.share.floor_bps >= delivery.minimum_bps
                && bytes > 0
                && bytes <= terms.max_bytes,
            Refusal::Unavailable
        );
        ensure!(
            terms.from <= now
                && now < terms.until
                && delivery
                    .deadline
                    .is_none_or(|deadline| Instant::now() < deadline),
            Refusal::Expired
        );
        let cost = terms.charge(bytes)?;
        ensure!(cost <= delivery.max_nanocents, Refusal::OverBudget);
        Ok(cost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto::Wallet;

    #[test]
    fn an_alternate_needs_a_complete_authorized_path_and_an_affordable_floor() -> Result<()> {
        let issuer = Wallet::new()?;
        let pool = Id::new()?;
        let (origin, relay, laptop) = (Id::new()?, Id::new()?, Id::new()?);
        let mut path = Path {
            provider: issuer.credential(),
            links: vec![
                Link::quic(origin, relay, pool),
                Link::quic(relay, laptop, pool),
            ],
        };
        let terms = issuer.sign(Offer {
            pool,
            version: 1,
            meter: Meter::DownstreamAcceptedBytes,
            share: Share {
                floor_bps: 10_000_000,
                ceiling_bps: 100_000_000,
                weight: 1,
            },
            cents_per_gb: 5,
            max_bytes: 20,
            from: 1,
            until: 10,
        })?;
        assert_eq!(path.pools(origin, laptop)?.len(), 1);
        let check = |delivery, now| path.check((origin, laptop), &terms, 10, delivery, now);
        let approved = Delivery {
            deadline: None,
            minimum_bps: 10_000_000,
            max_nanocents: 50,
        };
        assert_eq!(check(approved, 2)?, 50);
        for (delivery, now, reason) in [
            (Delivery::default(), 2, Refusal::OverBudget),
            (approved, 10, Refusal::Expired),
            (
                Delivery {
                    minimum_bps: 12_000_000,
                    ..approved
                },
                2,
                Refusal::Unavailable,
            ),
            (
                Delivery {
                    deadline: Some(Instant::now()),
                    ..approved
                },
                2,
                Refusal::Expired,
            ),
        ] {
            assert_eq!(
                check(delivery, now).unwrap_err().downcast::<Refusal>()?,
                reason
            );
        }
        assert!(path.pools(laptop, origin).is_err());
        path.links[1].from = Id::new()?;
        assert!(path.pools(origin, laptop).is_err());
        path.links[1] = Link::quic(relay, origin, pool);
        assert!(path.pools(origin, origin).is_err());
        Ok(())
    }
}
