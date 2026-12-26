//! Edit one signed release in the current context. A page is never the
//! target of a policy change, even when it was the way into this view.
use super::{Command, Desktop, Filter, Frame, Inspector, Route};
use crate::desktop::capacity::{AppLimits, MAX_PAGES};
use trust_network::Address;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::desktop) enum Field {
    Workers,
    Cpu,
    Playback,
}

impl Field {
    fn label(self) -> &'static str {
        match self {
            Self::Workers => "Worker limit",
            Self::Cpu => "CPU per 100 ms",
            Self::Playback => "Background playback",
        }
    }
}

fn releases(state: &Inspector, desk: &Desktop) -> Vec<(Address, String)> {
    let mut apps = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (page, guest) in desk.workers() {
        let id = guest.pin.release_digest();
        if page.context == desk.context && seen.insert(id) {
            apps.push((id, guest.pin.label()));
        }
    }
    for (name, row) in &state.inventory {
        if let Some(id) = row["digest"].as_str().and_then(|s| s.parse().ok())
            && seen.insert(id)
        {
            apps.push((id, name.clone()));
        }
    }
    apps
}

struct Limits {
    settings: AppLimits,
    used: usize,
    single_instance: bool,
    workers: usize,
    cpu_ms: u64,
    playback: &'static str,
}

impl Limits {
    fn for_app(desk: &Desktop, id: Address) -> Self {
        let settings = desk.capacity.app_limits(id);
        let (workers, ms) = desk.capacity.desktop_budget();
        Self {
            settings,
            used: desk
                .workers()
                .filter(|(p, g)| p.context == desk.context && g.pin.release_digest() == id)
                .count(),
            single_instance: desk.playground,
            workers: if desk.playground {
                1
            } else {
                settings.workers.unwrap_or(workers).min(workers)
            },
            cpu_ms: settings.cpu_ms.unwrap_or(ms).min(ms),
            playback: if desk.capacity.app_background(id) {
                "Allowed"
            } else {
                "Off"
            },
        }
    }

    fn summary(&self) -> String {
        format!(
            "{} of {} workers · up to {} ms CPU per 100 ms · background playback {}",
            self.used,
            self.workers,
            self.cpu_ms,
            self.playback.to_lowercase()
        )
    }
}

impl Frame {
    pub(super) fn app_budget(&mut self, desk: &Desktop, filter: Filter) {
        if let Filter::Release(id) | Filter::Page(id, _) = filter {
            self.tool(
                "Edit app limits",
                Command::Route(Route::EditLimits(id, None)),
            );
            self.details.push(format!(
                "App limits · {}",
                Limits::for_app(desk, id).summary()
            ));
        }
    }

    pub(super) fn limits(&mut self, desk: &Desktop, state: &Inspector, route: Route) {
        let apps = releases(state, desk);
        self.follow = false;
        let budget = desk.capacity.budget_label();
        self.details
            .push(format!("Shared desktop budget · {budget}"));
        if desk.playground {
            self.details.push("The temporary desktop keeps one worker per app. Opening the app again resumes its existing page.".into());
        }
        self.details.push("Changes apply to all pages of one release until you switch context or exit. The desktop budget and device pressure can reduce its share.".into());
        self.details.push("Each worker has a fixed 256 MiB virtual address limit. Closing a worker releases its slot. Suspending it keeps the slot.".into());
        if let Route::EditLimits(id, field) = route {
            let Some((_, label)) = apps.iter().find(|(release, _)| *release == id) else {
                self.status = "This release is no longer available.".into();
                return;
            };
            let (network, persona) = desk.labels();
            self.title = match field {
                Some(setting) => format!(
                    "System Manager · {label} · {} · {persona} / {network}",
                    setting.label()
                ),
                None => format!("System Manager · {label} · {persona} / {network}"),
            };
            let limits = Limits::for_app(desk, id);
            self.details.push(format!("Release {id}"));
            self.edit_limits(id, field, limits);
        } else {
            self.status =
                format!("Select an app to change its limits. Shared desktop budget · {budget}");
            self.columns = vec![
                "Application",
                "Workers",
                "CPU / 100 ms",
                "Background playback",
                "Policy",
            ];
            for (id, name) in self.page(&apps, state.current.offset) {
                let limits = Limits::for_app(desk, *id);
                let policy = if limits.settings == AppLimits::default() {
                    "Desktop"
                } else {
                    "Custom"
                };
                self.row(
                    id.to_string(),
                    vec![
                        name.clone(),
                        format!("{}/{}", limits.used, limits.workers),
                        format!("{} ms", limits.cpu_ms),
                        limits.playback.into(),
                        policy.into(),
                    ],
                    Command::Route(Route::EditLimits(*id, None)),
                );
            }
            if apps.is_empty() {
                self.status = "No running or installed applications. Use Desktop budget to change shared limits.".into();
            }
        }
    }

    fn edit_limits(&mut self, id: Address, field: Option<Field>, limits: Limits) {
        let settings = limits.settings;
        self.details.push("CPU time is shared across these pages. One turn may run past the target. Lowering a worker limit leaves open pages intact.".into());
        let Some(field) = field else {
            self.status = if limits.single_instance {
                "Temporary desktop · one worker per app. Select a setting to change it.".into()
            } else {
                format!("{} · Select a setting to change it.", limits.summary())
            };
            self.columns = vec!["Setting", "App limit", "Effective now"];
            let inherited = || "Use desktop".to_string();
            for (field, configured, effective) in [
                (
                    Field::Workers,
                    settings.workers.map_or_else(inherited, |n| n.to_string()),
                    format!("{}/{} in use", limits.used, limits.workers),
                ),
                (
                    Field::Cpu,
                    settings
                        .cpu_ms
                        .map_or_else(inherited, |n| format!("{n} ms")),
                    format!("Up to {} ms", limits.cpu_ms),
                ),
                (
                    Field::Playback,
                    if settings.stop_background {
                        "Off".into()
                    } else {
                        inherited()
                    },
                    limits.playback.into(),
                ),
            ] {
                if limits.single_instance && field == Field::Workers {
                    continue;
                }
                self.row(
                    field.label().into(),
                    vec![field.label().into(), configured, effective],
                    Command::Route(Route::EditLimits(id, Some(field))),
                );
            }
            if settings != AppLimits::default() {
                self.tool(
                    "Use desktop defaults",
                    Command::SetLimits(id, AppLimits::default()),
                );
            }
            return;
        };
        self.status = format!(
            "{} · Choose a value for this release. Esc cancels.",
            field.label()
        );
        self.columns = vec![field.label(), "Selection"];
        let mut choice = |label: String, value: AppLimits| {
            let selected = if value == settings { "Current" } else { "" };
            self.row(
                label.clone(),
                vec![label, selected.into()],
                Command::SetLimits(id, value),
            );
        };
        let inherit = "Use desktop".to_string();
        match field {
            Field::Workers => {
                choice(
                    inherit,
                    AppLimits {
                        workers: None,
                        ..settings
                    },
                );
                for n in 1..=MAX_PAGES {
                    choice(
                        format!("{n}"),
                        AppLimits {
                            workers: Some(n),
                            ..settings
                        },
                    );
                }
            }
            Field::Cpu => {
                choice(
                    inherit,
                    AppLimits {
                        cpu_ms: None,
                        ..settings
                    },
                );
                for n in (10..=90).step_by(10) {
                    choice(
                        format!("{n} ms"),
                        AppLimits {
                            cpu_ms: Some(n),
                            ..settings
                        },
                    );
                }
            }
            Field::Playback => {
                choice(
                    inherit,
                    AppLimits {
                        stop_background: false,
                        ..settings
                    },
                );
                choice(
                    "Off".into(),
                    AppLimits {
                        stop_background: true,
                        ..settings
                    },
                );
                self.details
                    .push("Turning this off stops playback when you leave the page.".into());
            }
        }
    }
}
