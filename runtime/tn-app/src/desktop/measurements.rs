//! Private measurements. CPU follows the scheduler account across pages.
//! RSS follows a single worker. Disk outlives both until the context closes.
mod disk;
pub(super) use disk::Storage;

use super::Desktop;
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    time::Duration,
};
use trust_network::Address;

const INTERVAL: Duration = Duration::from_secs(1);
const HISTORY: usize = 12;

pub(super) struct Cpu {
    pub(super) used: u64,
    history: RefCell<History>,
}

#[derive(Clone)]
struct History {
    at: Duration,
    used: u64,
    missing: bool,
    recent: VecDeque<(Duration, Option<u64>)>,
}

impl Cpu {
    pub(super) fn new(at: Duration) -> Self {
        Self {
            used: 0,
            history: RefCell::new(History {
                at,
                used: 0,
                missing: false,
                recent: VecDeque::new(),
            }),
        }
    }

    pub(super) fn record(&mut self, micros: u64) {
        self.used += micros;
    }

    pub(super) fn missing(&mut self) {
        // The scheduler charges elapsed time when a worker sample is
        // missing. Don't turn that estimate into a measured percentage.
        self.history.get_mut().missing = true;
    }

    fn sample(&self, now: Duration) {
        let mut history = self.history.borrow_mut();
        let wall = now.saturating_sub(history.at);
        if wall < INTERVAL {
            return;
        }
        let used = u128::from(self.used - history.used);
        let percent = (!history.missing)
            .then(|| ((used * 1000 + wall.as_micros() / 2) / wall.as_micros()) as u64);
        if history.recent.len() == HISTORY {
            history.recent.pop_front();
        }
        history.recent.push_back((wall, percent));
        history.used = self.used;
        history.missing = false;
        history.at = now;
    }
}

#[derive(Default)]
pub(super) struct Samples {
    pages: RefCell<HashMap<u64, Worker>>,
    storage: RefCell<disk::Storage>,
}

struct Worker {
    at: Duration,
    footprint: Option<(u64, u64, usize)>,
}

pub(super) struct Reading {
    /// A tenth of one percent of one CPU. Two workers can exceed 100%.
    pub cpu: Option<u64>,
    pub memory: Option<u64>,
    pub disk: Option<u64>,
    pub partial: bool,
    history: Option<History>,
    storage: disk::Allocation,
}

fn percent(value: Option<u64>) -> String {
    value.map_or_else(|| "—".into(), |v| format!("{}.{:01}", v / 10, v % 10))
}

pub(super) fn bytes(value: Option<u64>) -> String {
    match value {
        Some(v) if v >= 1 << 30 => format!("{:.1} GiB", v as f64 / (1u64 << 30) as f64),
        Some(v) if v >= 1 << 20 => format!("{:.1} MiB", v as f64 / (1u64 << 20) as f64),
        Some(v) if v >= 1024 => format!("{:.1} KiB", v as f64 / 1024.),
        Some(v) => format!("{v} B"),
        None => "—".into(),
    }
}

impl Reading {
    pub(super) fn disk_age(&self) -> String {
        self.storage.age()
    }
    pub(super) fn cells(&self) -> [String; 3] {
        let mut disk = bytes(self.disk);
        if self.partial {
            disk.push_str(" (partial)");
        }
        [percent(self.cpu), bytes(self.memory), disk]
    }

    pub(super) fn overview(&self) -> Vec<String> {
        let [cpu, memory, disk] = self.cells();
        vec![
            format!("CPU % · {cpu}    Memory · {memory} RSS    Local disk · {disk}"),
            self.storage.age(),
        ]
    }

    pub(super) fn performance(&self) -> Vec<String> {
        let mut rows = self.overview();
        rows.push(
            "100% CPU is one core. Summed RSS can include resident pages shared by workers.".into(),
        );
        if let Some(history) = &self.history {
            if history.recent.is_empty() {
                rows.push("Waiting for a CPU interval.".into());
            } else {
                rows.push(format!(
                    "Recent CPU % · oldest first · {}",
                    history
                        .recent
                        .iter()
                        .map(|(wall, cpu)| format!(
                            "{} over {:.2} s",
                            percent(*cpu),
                            wall.as_secs_f64()
                        ))
                        .collect::<Vec<_>>()
                        .join(" · ")
                ));
            }
        }
        rows
    }

    pub(super) fn storage(&self) -> Vec<String> {
        self.storage.describe()
    }
}

impl Desktop {
    pub(super) fn sample_resources(&self) {
        let now = super::capacity::elapsed();
        let mut pages = self.capacity.samples.pages.borrow_mut();
        pages.retain(|&id, _| {
            self.workers()
                .any(|(p, _)| p.instance == id && p.context == self.context)
        });
        for (page, guest) in self.workers().filter(|(p, _)| p.context == self.context) {
            if let Some(cpu) = self.capacity.cpu(guest.pin.release_digest()) {
                cpu.sample(now);
            }
            if pages
                .get(&page.instance)
                .is_none_or(|old| now.saturating_sub(old.at) >= INTERVAL)
            {
                pages.insert(
                    page.instance,
                    Worker {
                        at: now,
                        footprint: guest.footprint(),
                    },
                );
            }
        }
    }

    pub(super) fn page_footprint(&self, instance: u64) -> Option<(u64, u64, usize)> {
        self.capacity
            .samples
            .pages
            .borrow()
            .get(&instance)?
            .footprint
    }

    pub(super) fn page_memory(&self, instance: u64) -> Option<u64> {
        self.page_footprint(instance)?.0.checked_mul(1024)
    }

    pub(super) fn measurements(&self, release: Address) -> Reading {
        let mut workers = self
            .workers()
            .filter(|(p, g)| p.context == self.context && g.pin.release_digest() == release)
            .peekable();
        let live = workers.peek().is_some();
        let memory = live
            .then(|| {
                workers.try_fold(0u64, |n, (p, _)| {
                    n.checked_add(self.page_memory(p.instance)?)
                })
            })
            .flatten();
        let history = self
            .capacity
            .cpu(release)
            .filter(|_| live)
            .map(|cpu| cpu.history.borrow().clone());
        let storage = self.storage_reading(release);
        Reading {
            cpu: history.as_ref().and_then(|h| h.recent.back()?.1),
            memory,
            disk: storage.total(),
            partial: storage.partial(),
            history,
            storage,
        }
    }
}

#[cfg(test)]
mod tests;
