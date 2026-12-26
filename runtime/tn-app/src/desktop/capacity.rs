//! The event loop owns the only admission path into the desktop page stack.
//! Other desktop processes have separate pools. No physical RAM guarantee.
mod app;
pub(super) use app::AppLimits;
mod menu;
#[cfg(test)]
mod tests;

use super::{Desktop, Input, Page, Revision, Sandbox, Shortcut, sandbox};
use app_runtime::resources::{Budget, Lease, Mode, Owner, Pool, Pressure};
use rustix::time::{ClockId, clock_gettime};
use std::{
    collections::HashMap,
    fs, io,
    time::{Duration, Instant},
};
use trust_network::Address;

// Include suspend time. Sleeping cannot bank an idle machine's spare CPU.
pub(super) fn elapsed() -> Duration {
    let t = clock_gettime(ClockId::Boottime);
    Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
}

const INTERVAL: Duration = Duration::from_millis(100);
pub(super) const MAX_PAGES: usize = 18; // Home, current page and sixteen history entries.
const FLOOR: u64 = 1_000;
const HOST: u64 = 10_000;
const FULL: u64 = 100_000;
const NO_ROOM: &str = "Need 1 worker. F10 > Desktop budget to raise the limit or stop a page";
const CPU_BUSY: &str = "Worker CPU busy. Try again next interval";
const DRAFT: &str = "Private draft unavailable";

fn cpu(cpu_us: u64) -> Budget {
    Budget {
        cpu_us,
        ..Budget::default()
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
enum Policy {
    #[default]
    Automatic,
    Economical,
    Performance,
    Custom,
}

#[derive(Clone, Copy)]
struct Settings {
    policy: Policy,
    pages: usize,
    cpu_ms: u64,
    background: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            policy: Policy::Automatic,
            pages: 10,
            cpu_ms: 80,
            background: true,
        }
    }
}

impl Settings {
    fn limits(self, low: bool) -> (usize, Budget) {
        let (pages, target) = match self.policy {
            Policy::Automatic => (10, 80),
            Policy::Economical => (3, 40),
            Policy::Performance => (MAX_PAGES, 90),
            Policy::Custom => (self.pages, self.cpu_ms),
        };
        let device = if low { 50_000 } else { FULL };
        (
            pages,
            Budget::available(cpu(FULL), cpu(target * 1000 + HOST), cpu(device), cpu(HOST)),
        )
    }
}

struct Account {
    lease: Lease,
    last_active: u64,
    wait_us: u64,
    delayed_us: u64,
    estimated: bool,
    cpu: super::measurements::Cpu,
}

pub(super) struct Capacity {
    pub(super) samples: super::measurements::Samples,
    settings: Settings,
    interval: u64,
    pool: Pool,
    accounts: HashMap<Address, Account>,
    overrides: HashMap<Address, AppLimits>,
    favored: Option<(Address, Duration)>,
    sample: Option<Duration>,
    pressure: Pressure,
    low: bool,
    memory_observed: bool,
    battery_observed: bool,
    memory_slots: usize,
    pub(super) last_refusal: Option<&'static str>,
}

impl Default for Capacity {
    fn default() -> Self {
        Self {
            samples: Default::default(),
            settings: Settings::default(),
            interval: 0,
            pool: Pool::new(cpu(80_000)),
            accounts: HashMap::new(),
            overrides: HashMap::new(),
            favored: None,
            sample: None,
            pressure: Pressure::new(Budget {
                memory: MAX_PAGES as u64,
                ..cpu(FULL)
            }),
            low: false,
            memory_observed: false,
            battery_observed: false,
            memory_slots: MAX_PAGES,
            last_refusal: None,
        }
    }
}

// Treat the measured ~18 MiB as a planning input only. Keep 64 MiB free
// and allow 32 MiB per additional worker when a Linux estimate is available.
fn slots(available_kib: Option<u64>, live: usize) -> usize {
    available_kib.map_or(MAX_PAGES, |free| {
        (live + (free.saturating_sub(64 * 1024) / (32 * 1024)) as usize).min(MAX_PAGES)
    })
}

fn low_battery() -> Option<bool> {
    let mut observed = None;
    for entry in fs::read_dir("/sys/class/power_supply").ok()?.flatten() {
        let path = entry.path();
        let Ok(status) = fs::read_to_string(path.join("status")) else {
            continue;
        };
        let Some(percent) = fs::read_to_string(path.join("capacity"))
            .ok()
            .and_then(|s| s.trim().parse::<u8>().ok())
        else {
            continue;
        };
        if status.trim() == "Discharging" && percent <= 20 {
            return Some(true);
        }
        observed = Some(false);
    }
    observed
}

impl Capacity {
    pub(super) fn new_context(&mut self) {
        self.samples = Default::default();
        self.overrides.clear();
        self.favored = None;
        for (_, account) in self.accounts.drain() {
            self.pool.release(account.lease);
        }
    }

    pub(super) fn cpu(&self, release: Address) -> Option<&super::measurements::Cpu> {
        self.accounts.get(&release).map(|a| &a.cpu)
    }

    pub(super) fn background(&self) -> bool {
        self.settings.background && !self.low
    }

    fn pages(&self) -> usize {
        self.settings.limits(self.low).0.min(self.memory_slots)
    }

    fn observe(&mut self, live: usize) {
        if self
            .sample
            .is_some_and(|t| elapsed().saturating_sub(t) < Duration::from_secs(1))
        {
            return;
        }
        self.sample = Some(elapsed());
        let available = fs::read_to_string("/proc/meminfo").ok().and_then(|s| {
            s.lines()
                .find_map(|line| line.strip_prefix("MemAvailable:"))?
                .split_whitespace()
                .next()?
                .parse()
                .ok()
        });
        let low = low_battery();
        self.memory_observed = available.is_some();
        self.battery_observed = low.is_some();
        let sample = self.pressure.sample(Budget {
            memory: slots(available, live) as u64,
            ..cpu(if low == Some(true) { 50_000 } else { FULL })
        });
        self.low = sample.cpu_us < FULL;
        self.memory_slots = sample.memory as usize;
    }

    fn advance(&mut self) {
        self.advance_to(elapsed());
    }

    fn advance_to(&mut self, instant: Duration) {
        let now = (instant.as_millis() / INTERVAL.as_millis()) as u64;
        self.interval = now;
        self.pool.advance(now, self.settings.limits(self.low).1);
        if self
            .favored
            .is_some_and(|(_, start)| instant.saturating_sub(start) >= Duration::from_secs(60))
        {
            self.favored = None;
        }
        for (id, account) in &self.accounts {
            let lease = account.lease;
            let weight = if self.favored.is_some_and(|(app, _)| app == *id) {
                2
            } else {
                1
            };
            let report = self.pool.report(lease).unwrap();
            if report.weight != weight {
                self.pool.weight(lease, weight).unwrap();
            }
            // Only callers active this interval compete for the surplus.
            if account.last_active < now && report.demand.cpu_us > 0 {
                let _ = self.pool.request(lease, cpu(0));
            }
        }
    }

    fn wait(&mut self) -> u64 {
        let start = elapsed();
        let boundary = Duration::from_millis((self.interval + 1) * INTERVAL.as_millis() as u64);
        std::thread::sleep(boundary.saturating_sub(start));
        self.advance();
        elapsed().saturating_sub(start).as_micros() as u64
    }

    fn admit(&mut self, id: Address, owner: Owner) -> Result<(), &'static str> {
        if self.accounts.contains_key(&id) {
            return Ok(());
        }
        let modes = [Mode {
            minimum: cpu(FLOOR),
            preferred: cpu(FULL),
            maximum: cpu(FULL),
        }];
        let mut delayed_us = 0;
        for attempt in 0..2 {
            if let Ok(lease) = self
                .pool
                .admit(owner.clone(), &modes, 1, u64::MAX - self.interval)
            {
                self.pool
                    .cpu_ceiling(lease, self.app_limits(id).cpu_us())
                    .expect("new desktop CPU lease");
                self.accounts.insert(
                    id,
                    Account {
                        lease,
                        last_active: self.interval,
                        wait_us: 0,
                        delayed_us,
                        estimated: false,
                        cpu: super::measurements::Cpu::new(elapsed()),
                    },
                );
                return Ok(());
            }
            if attempt == 0 {
                delayed_us = self.wait();
            }
        }
        Err(CPU_BUSY)
    }

    fn begin(&mut self, id: Address, reply: bool) -> Instant {
        self.advance();
        let lease = self.accounts[&id].lease;
        let report = self.pool.report(lease).unwrap();
        if report.demand.cpu_us == 0 {
            let _ = self.pool.request(lease, cpu(FULL));
        }
        let report = self.pool.report(lease).unwrap();
        // One bounded dispatch at a time. Never queue a service result or
        // a cancellation behind a new participant activation.
        if !reply && report.used.cpu_us >= report.grant.cpu_us {
            let delay = self.wait();
            self.accounts.get_mut(&id).unwrap().delayed_us += delay;
            let _ = self.pool.request(lease, cpu(FULL));
        }
        self.accounts.get_mut(&id).unwrap().last_active = self.interval;
        Instant::now()
    }

    fn finish(
        &mut self,
        id: Address,
        start: Instant,
        before: Option<(u64, u64)>,
        after: Option<(u64, u64)>,
    ) {
        let account = self.accounts.get_mut(&id).unwrap();
        let elapsed = if let Some(((cpu0, wait0), (cpu1, wait1))) = before.zip(after) {
            account.wait_us += wait1.saturating_sub(wait0) / 1000;
            cpu1.saturating_sub(cpu0).div_ceil(1000)
        } else {
            account.estimated = true;
            account.cpu.missing();
            start.elapsed().as_micros() as u64
        };
        account.cpu.record(elapsed);
        self.pool.record_cpu(account.lease, elapsed).unwrap();
    }

    pub(super) fn turn(
        &mut self,
        guest: &mut Sandbox,
        input: Input,
    ) -> io::Result<Option<super::Effect>> {
        let id = guest.pin.release_digest();
        let start = self.begin(id, matches!(input, Input::Reply(_)));
        let before = guest.scheduled();
        let result = guest.send(guest.generation(), input);
        self.finish(id, start, before, guest.scheduled());
        result
    }
}

impl Desktop {
    pub(super) fn workers(&self) -> impl Iterator<Item = (&Page, &Sandbox)> {
        std::iter::once(&self.page)
            .chain(self.nav.iter())
            .chain(self.history.iter().rev())
            .filter_map(|page| Some((page, page.guest.as_ref()?)))
    }

    pub(super) fn observe_device(&mut self) {
        let live = self.workers().count();
        self.capacity.observe(live);
    }

    // Page owns Worker, whose Drop kills and waits. Reconcile from those
    // owners before every grant, including after failed launches and Back.
    pub(super) fn refresh_capacity(&mut self) -> usize {
        let live: Vec<_> = self
            .workers()
            .map(|(_, g)| g.pin.release_digest())
            .collect();
        let cap = &mut self.capacity;
        cap.observe(live.len());
        cap.advance();
        cap.accounts.retain(|key, account| {
            if live.contains(key) {
                true
            } else {
                cap.pool.release(account.lease);
                if cap.favored.is_some_and(|(id, _)| id == *key) {
                    cap.favored = None;
                }
                false
            }
        });
        live.len()
    }

    pub(super) fn start_guest(
        &mut self,
        app: sandbox::Inspected,
        shortcuts: Vec<Shortcut>,
        request: Option<(sandbox::Intent, Option<Revision>)>,
    ) -> io::Result<Sandbox> {
        let count = self.refresh_capacity();
        let id = app.pin.release_digest();
        let principal = self.principal();
        let owner = Owner {
            release: id.to_string(),
            instance: self.next_id,
            persona: format!("{:?}", principal.subject),
            context: format!("{:?}", principal.network),
        };
        self.capacity.last_refusal = None;
        // Normal launches resume the exact page before admission. A handler
        // needs a fresh invocation, and a different release cannot inherit it.
        let result = if self.playground
            && self
                .workers()
                .any(|(_, g)| g.pin == app.pin || g.pin.same_application(&app.pin))
        {
            Err("App already running. Close it before starting a separate request.")
        } else if self.capacity.app_limits(id).workers.is_some_and(|limit| {
            self.workers()
                .filter(|(_, guest)| guest.pin.release_digest() == id)
                .count()
                >= limit
        }) {
            Err("App worker limit reached. F10 > App limits to allow another page")
        } else if count >= self.capacity.pages() {
            Err(NO_ROOM)
        } else {
            self.capacity.admit(id, owner)
        };
        if let Err(reason) = result {
            self.capacity.last_refusal = Some(reason);
            return Err(io::Error::new(io::ErrorKind::WouldBlock, reason));
        }

        // The page stack cannot change between this check and insertion.
        let state = if app.kind == super::Kind::Home || app.pin.is_run_once() {
            vec![]
        } else {
            let input = request.as_ref().and_then(|(_, r)| r.as_ref());
            self.draft(&app.pin, input).map_err(|_| {
                self.refresh_capacity();
                self.capacity.last_refusal = Some(DRAFT);
                io::Error::other(DRAFT)
            })?
        };
        let start = self.capacity.begin(id, false);
        let result = app.open(state, shortcuts, request, &self.features());
        let after = result.as_ref().ok().and_then(Sandbox::scheduled);
        self.capacity.finish(id, start, Some((0, 0)), after);
        if result.is_err() {
            self.refresh_capacity();
        }
        result
    }
}
