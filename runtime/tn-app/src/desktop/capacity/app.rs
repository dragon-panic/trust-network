//! An override belongs to one signed release, including its suspended pages.
//! It survives worker teardown, but never a network or persona switch.
use super::{Capacity, FULL};
use trust_network::Address;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(in crate::desktop) struct AppLimits {
    pub workers: Option<usize>,
    pub cpu_ms: Option<u64>,
    pub stop_background: bool,
}

impl AppLimits {
    pub(super) fn cpu_us(self) -> u64 {
        self.cpu_ms.map_or(FULL, |ms| ms * 1000)
    }
}

impl Capacity {
    pub(in crate::desktop) fn app_limits(&self, id: Address) -> AppLimits {
        self.overrides.get(&id).copied().unwrap_or_default()
    }

    pub(in crate::desktop) fn set_app_limits(&mut self, id: Address, limits: AppLimits) {
        if limits
            .workers
            .is_some_and(|n| !(1..=super::MAX_PAGES).contains(&n))
            || limits.cpu_ms.is_some_and(|n| !(10..=90).contains(&n))
        {
            return;
        }
        if let Some(account) = self.accounts.get(&id) {
            self.pool
                .cpu_ceiling(account.lease, limits.cpu_us())
                .expect("live desktop CPU lease");
        }
        if limits == AppLimits::default() {
            self.overrides.remove(&id);
        } else {
            self.overrides.insert(id, limits);
        }
    }

    pub(in crate::desktop) fn desktop_budget(&self) -> (usize, u64) {
        (self.pages(), self.settings.limits(self.low).1.cpu_us / 1000)
    }

    pub(in crate::desktop) fn budget_label(&self) -> String {
        let (pages, ms) = self.desktop_budget();
        format!(
            "{:?} · {pages} workers · {ms} ms CPU per 100 ms · background playback {}",
            self.settings.policy,
            if self.background() { "allowed" } else { "off" }
        )
    }

    pub(in crate::desktop) fn app_background(&self, id: Address) -> bool {
        self.background() && !self.app_limits(id).stop_background
    }
}
