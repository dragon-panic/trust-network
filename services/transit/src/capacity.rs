//! Aligned one-second downstream scheduling. Combine paths using the same
//! grant before claiming a floor. Keep a workshop's circuit priorities local.
use super::*;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Demand {
    pub grant: Id,
    pub terms: Share,
    pub queued_bytes: u64,
    pub backlogged: bool,
    pub oldest_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Departure {
    pub demand: Demand,
    pub payload_bytes: u64,
    pub missed_bytes: Option<u64>,
}

/// One measured resource pool, one direction, one aligned second. A missing
/// interval has no numerator or denominator and is not a successful sample.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Interval {
    pub pool: Id,
    pub second: u64,
    pub capacity_bps: u64,
    pub promised_bps: u64,
    pub ceilings_bps: u64,
    pub departures: Vec<Departure>,
}

impl Statement for Interval {
    const SCHEMA: &'static str = "tn/downstream-departures/1";
}

impl Interval {
    /// A recorded ratio is only descriptive. A separately agreed binding
    /// ceiling can prevent sale of a further share in this pool.
    pub fn can_add(&self, next: Share, binding_multiple: Option<u32>) -> bool {
        binding_multiple.is_none_or(|limit| {
            u128::from(self.ceilings_bps) + u128::from(next.ceiling_bps)
                <= u128::from(self.capacity_bps) * u128::from(limit)
        })
    }

    pub fn gap_before(&self, next: &Self) -> Result<u64> {
        ensure!(
            self.pool == next.pool && self.second < next.second,
            "unrelated intervals"
        );
        Ok(next.second - self.second - 1)
    }
}

/// Weighted water filling in whole bytes. Each round exhausts the remaining
/// capacity or removes a capped queue. Allocate rounding remainders in the
/// provided order. Callers can rotate equal-priority queues each interval.
fn distribute(bytes: &mut u64, rows: &mut [Departure], floor: bool) {
    while *bytes > 0 {
        let room = |row: &Departure| {
            let offered = if floor {
                row.demand.terms.floor_bps
            } else {
                row.demand.terms.ceiling_bps
            };
            (offered / 8).min(row.demand.queued_bytes) - row.payload_bytes
        };
        let weight = |row: &Departure| {
            if floor {
                1u128
            } else {
                u128::from(row.demand.terms.weight)
            }
        };
        let total: u128 = rows.iter().filter(|r| room(r) > 0).map(weight).sum();
        if total == 0 {
            break;
        }
        let before = *bytes;
        for row in rows.iter_mut().filter(|r| room(r) > 0) {
            let share = (u128::from(before) * weight(row) / total) as u64;
            let sent = room(row).min(share);
            row.payload_bytes += sent;
            *bytes -= sent;
        }
        if *bytes == before {
            for row in rows.iter_mut().filter(|r| room(r) > 0) {
                if *bytes == 0 {
                    break;
                }
                row.payload_bytes += 1;
                *bytes -= 1;
            }
        }
    }
}

pub fn schedule(
    pool: Id,
    second: u64,
    capacity_bps: u64,
    paths: impl IntoIterator<Item = Demand>,
) -> Result<Interval> {
    let mut grants = BTreeMap::<Id, Demand>::new();
    for path in paths {
        let terms = path.terms;
        ensure!(
            terms.floor_bps <= terms.ceiling_bps
                && terms.weight > 0
                && terms.floor_bps.is_multiple_of(8)
                && terms.ceiling_bps.is_multiple_of(8),
            "invalid share"
        );
        if let Some(existing) = grants.get_mut(&path.grant) {
            ensure!(existing.terms == terms, "contradictory grant");
            existing.queued_bytes = existing
                .queued_bytes
                .checked_add(path.queued_bytes)
                .context("queue overflow")?;
            existing.backlogged |= path.backlogged;
            existing.oldest_ms = existing.oldest_ms.max(path.oldest_ms);
        } else {
            grants.insert(path.grant, path);
        }
    }
    let mut interval = Interval {
        pool,
        second,
        capacity_bps,
        promised_bps: 0,
        ceilings_bps: 0,
        departures: vec![],
    };
    for demand in grants.into_values() {
        interval.promised_bps = interval
            .promised_bps
            .checked_add(demand.terms.floor_bps)
            .context("floor overflow")?;
        interval.ceilings_bps = interval
            .ceilings_bps
            .checked_add(demand.terms.ceiling_bps)
            .context("ceiling overflow")?;
        interval.departures.push(Departure {
            demand,
            payload_bytes: 0,
            missed_bytes: None,
        });
    }
    let mut capacity = capacity_bps / 8;
    distribute(&mut capacity, &mut interval.departures, true);
    distribute(&mut capacity, &mut interval.departures, false);
    for row in &mut interval.departures {
        if row.demand.backlogged && row.demand.queued_bytes >= row.demand.terms.floor_bps / 8 {
            row.missed_bytes =
                Some((row.demand.terms.floor_bps / 8).saturating_sub(row.payload_bytes));
        }
    }
    Ok(interval)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto::Wallet;
    const MBPS: u64 = 1_000_000;
    fn row(n: u8) -> Demand {
        Demand {
            grant: Id::for_obligation(Address::from_bytes([n; 32])),
            terms: Share {
                floor_bps: 10 * MBPS,
                ceiling_bps: 100 * MBPS,
                weight: 1,
            },
            queued_bytes: 100 * MBPS / 8,
            backlogged: true,
            oldest_ms: 1000,
        }
    }

    #[test]
    fn busy_paths_share_one_grant_and_gaps_are_not_samples() -> Result<()> {
        let pool = Id::new()?;
        let operator = Wallet::new()?;
        for count in [1, 2, 5] {
            let mut demands: Vec<_> = (0..5).map(row).collect();
            for d in &mut demands[count..] {
                d.queued_bytes = 0;
                d.backlogged = false;
            }
            demands.push(row(0));
            let result = schedule(pool, 1, 100 * MBPS, demands)?;
            assert_eq!(result.departures.len(), 5);
            assert_eq!(result.promised_bps, 50 * MBPS);
            assert_eq!(result.ceilings_bps, 500 * MBPS);
            for d in &result.departures[..count] {
                assert_eq!(d.payload_bytes * 8, 100 * MBPS / count as u64);
                assert_eq!(d.missed_bytes, Some(0));
            }
            for d in &result.departures[count..] {
                assert!(d.missed_bytes.is_none());
            }
        }
        let slow = operator.sign(schedule(pool, 2, 40 * MBPS, (0..5).map(row))?)?;
        slow.verify(operator.credential())?;
        assert_eq!(slow.body.promised_bps, 50 * MBPS);
        assert!(
            slow.body
                .departures
                .iter()
                .all(|d| d.payload_bytes == MBPS && d.missed_bytes == Some(MBPS / 4))
        );
        let restored = schedule(pool, 63, 100 * MBPS, (0..5).map(row))?;
        assert_eq!(slow.body.gap_before(&restored)?, 60);
        assert!(!restored.can_add(row(5).terms, Some(5)));
        assert!(restored.can_add(row(5).terms, None));
        let next = schedule(pool, 64, 100 * MBPS, (0..6).map(row))?;
        assert_eq!(next.ceilings_bps, 6 * next.capacity_bps);
        assert_eq!(
            next.departures.iter().map(|d| d.payload_bytes).sum::<u64>(),
            100 * MBPS / 8
        );
        Ok(())
    }

    #[test]
    fn video_priority_changes_only_the_use_of_one_workshops_share() -> Result<()> {
        let pool = Id::new()?;
        let total = schedule(pool, 1, 100 * MBPS, (0..5).map(row))?;
        let slice = total.departures[0].payload_bytes * 8;
        for priority in [false, true] {
            let circuits = (0..10).map(|n| {
                let mut d = row(n);
                d.terms.floor_bps = if n == 0 && priority { 12 * MBPS } else { 0 };
                if n == 0 {
                    d.queued_bytes = 12 * MBPS / 8;
                }
                d
            });
            let local = schedule(row(0).grant, 1, slice, circuits)?;
            let player = local.departures[0].payload_bytes * 8;
            let restore = local.departures[1..]
                .iter()
                .map(|r| r.payload_bytes * 8)
                .sum::<u64>();
            assert_eq!(
                (player, restore),
                if priority {
                    (12 * MBPS, 8 * MBPS)
                } else {
                    (2 * MBPS, 18 * MBPS)
                }
            );
            assert_eq!(
                total.departures[1..]
                    .iter()
                    .map(|r| r.payload_bytes * 8)
                    .sum::<u64>(),
                80 * MBPS
            );
        }
        Ok(())
    }
}
