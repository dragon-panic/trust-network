//! Trusted controls shared by terminal and window displays.
use super::{Desktop, MAX_PAGES, Policy, Settings, elapsed};

impl super::Capacity {
    pub(in crate::desktop) fn favor(&mut self, release: trust_network::Address) {
        self.favored = Some((release, elapsed()));
    }
}

impl Desktop {
    pub(in crate::desktop) fn worker_details(
        &self,
        page: &super::Page,
        guest: &super::Sandbox,
    ) -> Vec<String> {
        self.sample_resources();
        let mut rows = vec!["CPU in us per release this interval. Memory per worker.".into()];
        self.append_stats(page, guest, &mut rows, true);
        rows
    }

    pub(in crate::desktop) fn budget_choice(&mut self, index: usize) {
        let cap = &mut self.capacity;
        let settings = &mut cap.settings;
        let (pages, budget) = settings.limits(false);
        match index {
            0 => {
                *settings = Settings::default();
                cap.favored = None;
            }
            1 => {
                settings.policy = Policy::Economical;
                settings.background = false;
            }
            2 => {
                settings.policy = Policy::Performance;
                settings.background = true;
            }
            3..=6 => {
                settings.policy = Policy::Custom;
                settings.pages = match index {
                    3 => pages.saturating_sub(1).max(1),
                    4 => (pages + 1).min(MAX_PAGES),
                    _ => pages,
                };
                settings.cpu_ms = match index {
                    5 => (budget.cpu_us / 1000 - 10).max(20),
                    6 => (budget.cpu_us / 1000 + 10).min(90),
                    _ => budget.cpu_us / 1000,
                };
            }
            8 => {
                settings.policy = Policy::Custom;
                settings.pages = pages;
                settings.cpu_ms = budget.cpu_us / 1000;
                settings.background = !settings.background;
            }
            _ => (),
        }
        self.refresh_capacity();
    }

    pub(in crate::desktop) fn budget_rows(&self) -> Vec<String> {
        self.sample_resources();
        let c = &self.capacity;
        let pages = c.pages();
        let used = self.workers().count();
        let budget = c.settings.limits(c.low).1;
        let mut rows: Vec<String> = vec![
            "Automatic · 10 workers, 80 ms CPU, playback allowed".into(),
            "Economical · 3 workers, 40 ms CPU, no background playback".into(),
            "Performance · 18 workers, 90 ms CPU, playback allowed".into(),
            "Custom · one fewer worker".into(),
            "Custom · allow one more worker".into(),
            "Custom · 10 ms less CPU".into(),
            "Custom · 10 ms more CPU".into(),
            "App limits · choose an application".into(),
            format!(
                "Background playback · {} (toggle)",
                if c.settings.background {
                    "allowed"
                } else {
                    "off"
                }
            ),
            "Running apps".into(),
            format!(
                "{:?} · {used}/{pages} workers · {} ms CPU per 100 ms",
                c.settings.policy,
                budget.cpu_us / 1000
            ),
            "This desktop only. No machine-wide guarantee.".into(),
            "Controls, saves and approvals keep their own limits.".into(),
        ];
        if let Some(index) = [Policy::Automatic, Policy::Economical, Policy::Performance]
            .iter()
            .position(|p| *p == c.settings.policy)
        {
            rows[index].push_str(" · selected");
        }
        if !c.memory_observed {
            rows.push("Free RAM unknown. Using the worker limit.".into());
        }
        if !c.battery_observed {
            rows.push("No battery reading.".into());
        }
        if c.low {
            rows.push("Low battery limits CPU and stops background playback".into());
        }
        if used >= pages {
            rows.push(if pages < c.settings.limits(false).0 {
                "Low available memory. Wait or stop a page.".into()
            } else if used < MAX_PAGES {
                format!(
                    "Keep pages open. Allow {} more to start another app.",
                    used + 1 - pages
                )
            } else {
                "No free worker. Return to a page and stop it first.".into()
            });
        }
        if self
            .library
            .unknown
            .as_ref()
            .is_some_and(|r| r.owner == self.context)
            || self
                .library
                .work
                .as_ref()
                .and_then(|w| w.notes.as_ref())
                .is_some_and(|n| n.pending())
        {
            rows.push("Save outcome unknown. Use Reconcile save before retrying.".into());
        }
        rows.push("CPU in us per release this interval. Memory per worker.".into());
        rows.push("Demand estimate · active apps can use the full interval.".into());
        let mut seen = Vec::new();
        for (page, guest) in self.workers() {
            let id = guest.pin.release_digest();
            let first = !seen.contains(&id);
            if first {
                seen.push(id);
            }
            self.append_stats(page, guest, &mut rows, first);
        }
        rows
    }
    pub(in crate::desktop) fn append_stats(
        &self,
        page: &super::Page,
        guest: &super::Sandbox,
        rows: &mut Vec<String>,
        first: bool,
    ) {
        let c = &self.capacity;
        let id = guest.pin.release_digest();
        let Some(a) = c.accounts.get(&id) else {
            return;
        };
        let Some(r) = c.pool.report(a.lease) else {
            return;
        };
        if first {
            rows.push(guest.pin.label());
            rows.push(format!(
                "Demand {} · reserved {} · grant {} · used {}",
                r.demand.cpu_us, r.reservation.cpu_us, r.grant.cpu_us, r.used.cpu_us
            ));
            rows.push(format!(
                "Weight {} · total CPU {} us{} · wait {} us",
                r.weight,
                a.cpu.used,
                if a.estimated {
                    " est. (missing samples)"
                } else {
                    ""
                },
                a.wait_us
            ));
            rows.push(format!(
                "CPU limit delay {} us · {}",
                a.delayed_us,
                if r.pressure.cpu_us > 0 {
                    "turn exceeded target"
                } else if r.demand.cpu_us == 0 {
                    "idle"
                } else if r.grant.cpu_us < r.demand.cpu_us {
                    "sharing CPU"
                } else {
                    "no known limit"
                }
            ));
        }
        rows.push(format!(
            "Page {} · turn {} · state {} B · 256 MiB address limit",
            page.instance,
            guest.generation(),
            guest.state().len()
        ));
        rows.push(self.page_footprint(page.instance).map_or_else(
            || "Memory and IPC sample unavailable".into(),
            |(rss, vm, bytes)| format!("Resident {rss} KiB · mapped {vm} KiB · pipe {bytes} B"),
        ));
        if self.activity.playing_for(page.instance) {
            rows.push("Owns playback · decoder and display CPU unknown".into());
        }
    }
}
