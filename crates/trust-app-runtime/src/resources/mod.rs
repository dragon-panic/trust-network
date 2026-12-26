//! Host-side scheduling. One mutable pool serializes admissions and charges.
//! A lease never authorizes a service effect or a read of another copy's data.
use std::{
    collections::BTreeMap,
    fmt,
    sync::atomic::{AtomicU64, Ordering},
};

pub mod quotas;
mod schedule;

/// CPU, drawn pixels, rendered audio and transmitted bytes reset each interval.
/// Memory, storage, outstanding pipe bytes and active jobs stay held.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Budget {
    pub cpu_us: u64,
    pub memory: u64,
    pub storage: u64,
    pub ipc: u64,
    pub pixels: u64,
    pub audio_us: u64,
    pub network: u64,
    pub jobs: u64,
}

impl Budget {
    pub fn available(hard: Self, policy: Self, device: Self, reserve: Self) -> Self {
        hard.zip(policy, u64::min)
            .zip(device, u64::min)
            .less(reserve)
    }

    fn zip(self, other: Self, f: fn(u64, u64) -> u64) -> Self {
        Self {
            cpu_us: f(self.cpu_us, other.cpu_us),
            memory: f(self.memory, other.memory),
            storage: f(self.storage, other.storage),
            ipc: f(self.ipc, other.ipc),
            pixels: f(self.pixels, other.pixels),
            audio_us: f(self.audio_us, other.audio_us),
            network: f(self.network, other.network),
            jobs: f(self.jobs, other.jobs),
        }
    }

    fn held(self) -> Self {
        Self {
            memory: self.memory,
            storage: self.storage,
            ipc: self.ipc,
            jobs: self.jobs,
            ..Self::default()
        }
    }

    fn less(self, rhs: Self) -> Self {
        self.zip(rhs, u64::saturating_sub)
    }

    fn fits(self, available: Self) -> Result<(), Refusal> {
        let missing = self.less(available);
        if missing == Self::default() {
            Ok(())
        } else {
            Err(Refusal::Capacity(missing))
        }
    }
}

/// A single noisy recovery sample cannot undo a pressure cut.
pub struct Pressure {
    last: Budget,
}

impl Pressure {
    pub fn new(current: Budget) -> Self {
        Self { last: current }
    }

    /// Supply one sample per interval. Policy changes can bypass this filter.
    pub fn sample(&mut self, device: Budget) -> Budget {
        let effective = self.last.zip(device, u64::min);
        self.last = device;
        effective
    }
}

/// The host derives this key from the admitted package and trusted context.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Owner {
    pub release: String,
    pub instance: u64,
    pub persona: String,
    pub context: String,
}

/// A fresh generation for each admission, even on rollback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Lease(u64);

#[derive(Debug, Clone, Copy)]
pub struct Mode {
    pub minimum: Budget,
    pub preferred: Budget,
    pub maximum: Budget,
}

#[derive(Debug, Clone, Copy)]
pub struct Report {
    pub mode: usize,
    pub weight: u32,
    pub expires: u64,
    pub reservation: Budget,
    pub demand: Budget,
    pub ceiling: Budget,
    pub grant: Budget,
    pub used: Budget,
    /// How much of the eligible floor the host cannot grant.
    pub shortfall: Budget,
    /// Already consumed or held above the current grant. No automatic eviction.
    pub pressure: Budget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Invalid,
    Duplicate,
    Stale,
    Rate,
    Permission,
    Capacity(Budget),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid => f.write_str("invalid resource request"),
            Self::Duplicate => f.write_str("charge this release to its existing allocation"),
            Self::Stale => f.write_str("allocation expired or replaced"),
            Self::Rate => f.write_str("wait for the next interval"),
            Self::Permission => f.write_str("operation lacks authority"),
            Self::Capacity(missing) => write!(f, "additional capacity required {missing:?}"),
        }
    }
}
impl std::error::Error for Refusal {}

struct Parent {
    owner: Owner,
    report: Report,
    admitted_cpu_us: u64,
    requests: u8,
}

pub struct Pool {
    interval: u64,
    capacity: Budget,
    // Consumption of retired workers until the next interval.
    retired: BTreeMap<String, (Budget, u8)>,
    parents: BTreeMap<Lease, Parent>,
}

impl Pool {
    pub fn new(capacity: Budget) -> Self {
        Self {
            interval: 0,
            capacity,
            retired: BTreeMap::new(),
            parents: BTreeMap::new(),
        }
    }

    /// Try the agreed modes in order. No partial holds or callbacks while
    /// selecting. Reserve the whole minimum before disclosing private inputs.
    pub fn admit(
        &mut self,
        owner: Owner,
        modes: &[Mode],
        weight: u32,
        lifetime: u64,
    ) -> Result<Lease, Refusal> {
        if weight == 0
            || lifetime == 0
            || !(1..=16).contains(&modes.len())
            || modes.iter().any(|m| {
                m.minimum.fits(m.preferred).is_err() || m.preferred.fits(m.maximum).is_err()
            })
        {
            return Err(Refusal::Invalid);
        }
        if self
            .parents
            .values()
            .any(|p| p.owner.release == owner.release)
        {
            return Err(Refusal::Duplicate);
        }
        let expires = self
            .interval
            .checked_add(lifetime)
            .ok_or(Refusal::Invalid)?;
        let mut free = self.capacity;
        let (used, requests) = self
            .retired
            .get(&owner.release)
            .copied()
            .unwrap_or_default();
        if !self.retired.contains_key(&owner.release)
            && self.parents.len() + self.retired.len() >= 256
        {
            return Err(Refusal::Rate);
        }
        for (release, (consumed, _)) in &self.retired {
            if release != &owner.release {
                consumed.fits(free)?;
                free = free.less(*consumed);
            }
        }
        for parent in self.parents.values() {
            let r = parent.report;
            let required = r.reservation.zip(r.used, u64::max);
            required.fits(free)?;
            free = free.less(required);
        }
        used.fits(free)?;
        let Some((mode, m)) = modes
            .iter()
            .enumerate()
            .find(|(_, m)| m.minimum.fits(free).is_ok())
        else {
            return Err(Refusal::Capacity(modes.last().unwrap().minimum.less(free)));
        };
        static NEXT: AtomicU64 = AtomicU64::new(1);
        #[allow(deprecated)] // try_update is newer than Rust 1.89.
        let lease = Lease(
            NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
                .map_err(|_| Refusal::Invalid)?,
        );
        let report = Report {
            mode,
            weight,
            expires,
            reservation: m.minimum,
            demand: m.preferred,
            ceiling: m.maximum,
            grant: Budget::default(),
            used,
            shortfall: Budget::default(),
            pressure: Budget::default(),
        };
        self.retired.remove(&owner.release);
        self.parents.insert(
            lease,
            Parent {
                owner,
                report,
                admitted_cpu_us: m.maximum.cpu_us,
                requests,
            },
        );
        self.schedule();
        Ok(lease)
    }

    /// Advance the host clock. Expired leases cannot work. The host must
    /// still retire their workers and release any outstanding holds.
    pub fn advance(&mut self, interval: u64, capacity: Budget) {
        if interval < self.interval || (interval == self.interval && capacity == self.capacity) {
            return;
        }
        if interval > self.interval {
            self.retired.clear();
            self.interval = interval;
            self.parents.retain(|_, parent| {
                parent.requests = 0;
                let r = &mut parent.report;
                r.used = r.used.held();
                if r.expires <= interval {
                    r.demand = Budget::default();
                    r.reservation = Budget::default();
                    return r.used != Budget::default();
                }
                true
            });
        }
        self.capacity = capacity;
        self.schedule();
    }

    pub fn report(&self, lease: Lease) -> Option<Report> {
        self.parents
            .get(&lease)
            .map(|p| p.report)
            .filter(|r| r.expires > self.interval)
    }

    pub fn owns(&self, lease: Lease, owner: &Owner) -> bool {
        self.parents
            .get(&lease)
            .is_some_and(|p| p.report.expires > self.interval && &p.owner == owner)
    }

    fn live(&mut self, lease: Lease) -> Result<&mut Parent, Refusal> {
        self.parents
            .get_mut(&lease)
            .filter(|p| p.report.expires > self.interval)
            .ok_or(Refusal::Stale)
    }

    fn limited(&mut self, lease: Lease) -> Result<&mut Report, Refusal> {
        let p = self.live(lease)?;
        if p.requests >= 8 {
            return Err(Refusal::Rate);
        }
        p.requests += 1;
        Ok(&mut p.report)
    }

    /// Only a trusted policy change can alter a weight.
    pub fn weight(&mut self, lease: Lease, weight: u32) -> Result<(), Refusal> {
        if weight == 0 {
            return Err(Refusal::Invalid);
        }
        self.live(lease)?.report.weight = weight;
        self.schedule();
        Ok(())
    }

    /// A trusted host can adjust a release's CPU target within its admitted
    /// mode. Keep current demand and charge any overrun to this interval.
    pub fn cpu_ceiling(&mut self, lease: Lease, cpu_us: u64) -> Result<(), Refusal> {
        let parent = self.live(lease)?;
        if !(parent.report.reservation.cpu_us..=parent.admitted_cpu_us).contains(&cpu_us) {
            return Err(Refusal::Invalid);
        }
        parent.report.ceiling.cpu_us = cpu_us;
        self.schedule();
        Ok(())
    }

    /// A lower demand lends idle capacity without cancelling the floor.
    /// Requests and renewals share eight attempts per release per interval.
    pub fn request(&mut self, lease: Lease, demand: Budget) -> Result<(), Refusal> {
        let r = self.limited(lease)?;
        r.demand = demand;
        self.schedule();
        Ok(())
    }

    pub fn renew(&mut self, lease: Lease, lifetime: u64) -> Result<(), Refusal> {
        let expires = self
            .interval
            .checked_add(lifetime)
            .ok_or(Refusal::Invalid)?;
        let r = self.limited(lease)?;
        if expires <= r.expires {
            return Err(Refusal::Invalid);
        }
        r.expires = expires;
        Ok(())
    }

    /// Check and debit all dimensions together before beginning work.
    pub fn charge(&mut self, lease: Lease, amount: Budget) -> Result<(), Refusal> {
        let r = &mut self.live(lease)?.report;
        amount.fits(r.grant.less(r.used))?;
        r.used = r.used.zip(amount, u64::saturating_add);
        Ok(())
    }

    /// A bounded, non-preemptible turn can cross a soft CPU target.
    /// Include the overrun and defer further work on this lease.
    pub fn record_cpu(&mut self, lease: Lease, elapsed_us: u64) -> Result<(), Refusal> {
        let r = &mut self.live(lease)?.report;
        r.used.cpu_us = r.used.cpu_us.saturating_add(elapsed_us);
        if r.used.cpu_us > r.grant.cpu_us {
            self.schedule();
        }
        Ok(())
    }

    /// A host measurement or completed teardown establishes the return.
    /// A guest acknowledgement cannot call this path.
    pub fn refund(&mut self, lease: Lease, amount: Budget) -> Result<(), Refusal> {
        let r = &mut self.live(lease)?.report;
        if amount.fits(r.used.held()).is_err() {
            return Err(Refusal::Invalid);
        }
        r.used = r.used.less(amount);
        self.schedule();
        Ok(())
    }

    /// Call after cancellation, confirmed retirement or crash cleanup. A
    /// repeated notification cannot release a replacement's reservation.
    pub fn release(&mut self, lease: Lease) -> bool {
        let Some(parent) = self.parents.remove(&lease) else {
            return false;
        };
        let used = parent.report.used;
        self.retired.insert(
            parent.owner.release,
            (used.less(used.held()), parent.requests),
        );
        self.schedule();
        true
    }
}

#[cfg(test)]
mod tests;
