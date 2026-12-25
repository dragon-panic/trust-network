//! Serve floors equally in a shortage. Distribute the surplus by weight.
//! Work in whole units and rotate the first tie breaker each interval.
use super::{Budget, Pool};

struct Row {
    floor: u64,
    demand: u64,
    weight: u32,
    used: u64,
    grant: u64,
    fixed: bool,
}

fn distribute(rows: &mut [Row], mut left: u64, floors: bool) -> u64 {
    let room = |r: &Row| {
        if r.fixed {
            0
        } else if floors {
            r.floor - r.grant
        } else {
            r.demand - r.grant
        }
    };
    let weight = |r: &Row| if floors { 1 } else { u128::from(r.weight) };
    while left > 0 {
        let total: u128 = rows.iter().filter(|r| room(r) > 0).map(weight).sum();
        if total == 0 {
            break;
        }
        let before = left;
        for r in rows.iter_mut().filter(|r| room(r) > 0) {
            let share = (u128::from(before) * weight(r) / total) as u64;
            let n = room(r).min(share);
            r.grant += n;
            left -= n;
        }
        if left == before {
            for r in rows.iter_mut().filter(|r| room(r) > 0) {
                if left == 0 {
                    break;
                }
                r.grant += 1;
                left -= 1;
            }
        }
    }
    left
}

fn allocate(rows: &mut [Row], mut capacity: u64) {
    loop {
        let left = distribute(rows, capacity, true);
        distribute(rows, left, false);
        // A paused worker can still hold buffers. Keep its target visible,
        // but remove the full occupied amount before redistributing.
        let mut retry = false;
        for r in rows.iter_mut().filter(|r| !r.fixed && r.used > r.grant) {
            r.fixed = true;
            capacity = capacity.saturating_sub(r.used);
            retry = true;
        }
        if !retry {
            break;
        }
        for r in rows.iter_mut().filter(|r| !r.fixed) {
            r.grant = 0;
        }
    }
}

impl Pool {
    fn dimension(&mut self, field: fn(&mut Budget) -> &mut u64) {
        let mut remaining = self
            .retired
            .values()
            .fold(self.capacity, |free, (used, _)| free.less(*used));
        let capacity = *field(&mut remaining);
        let mut rows: Vec<_> = self
            .parents
            .values_mut()
            .map(|p| {
                let r = &mut p.report;
                let demand = (*field(&mut r.demand)).min(*field(&mut r.ceiling));
                Row {
                    floor: demand.min(*field(&mut r.reservation)),
                    demand,
                    weight: r.weight,
                    used: *field(&mut r.used),
                    grant: 0,
                    fixed: false,
                }
            })
            .collect();
        let shift = (self.interval % rows.len() as u64) as usize;
        rows.rotate_left(shift);
        allocate(&mut rows, capacity);
        rows.rotate_right(shift);
        for (p, row) in self.parents.values_mut().zip(rows) {
            let r = &mut p.report;
            *field(&mut r.grant) = row.grant;
            *field(&mut r.shortfall) = row.floor.saturating_sub(row.grant);
            *field(&mut r.pressure) = row.used.saturating_sub(row.grant);
        }
    }

    pub(super) fn schedule(&mut self) {
        if self.parents.is_empty() {
            return;
        }
        self.dimension(|b| &mut b.cpu_us);
        self.dimension(|b| &mut b.memory);
        self.dimension(|b| &mut b.storage);
        self.dimension(|b| &mut b.ipc);
        self.dimension(|b| &mut b.pixels);
        self.dimension(|b| &mut b.audio_us);
        self.dimension(|b| &mut b.network);
        self.dimension(|b| &mut b.jobs);
    }
}
