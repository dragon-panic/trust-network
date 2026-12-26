//! Page-local display measurements. Keep the host's elapsed time distinct
//! from the widget build reported by a trusted display on a later input.
use super::Desktop;
use std::time::Duration;

#[derive(Default)]
struct Samples {
    count: u64,
    last: Duration,
    peak: Duration,
    total: Duration,
}

fn millis(duration: Duration) -> String {
    format!("{:.3} ms", duration.as_secs_f64() * 1_000.)
}

impl Samples {
    fn add(&mut self, elapsed: Duration) {
        self.count = self.count.saturating_add(1);
        self.last = elapsed;
        self.peak = self.peak.max(elapsed);
        self.total = self.total.saturating_add(elapsed);
    }

    fn summary(&self, label: &str) -> String {
        format!(
            "{label} · {} {} · last {} · mean {:.3} ms · peak {}",
            self.count,
            if self.count == 1 { "sample" } else { "samples" },
            millis(self.last),
            self.total.as_secs_f64() * 1_000. / self.count as f64,
            millis(self.peak),
        )
    }
}

#[derive(Default)]
pub(in crate::desktop) struct Rendering {
    mode: &'static str,
    frames: Samples,
    widgets: Samples,
}

impl Rendering {
    pub(in crate::desktop) fn last_frame(&self) -> String {
        if self.frames.count == 0 {
            "—".into()
        } else {
            millis(self.frames.last)
        }
    }

    pub(in crate::desktop) fn describe(&self, rows: &mut Vec<String>) {
        if self.frames.count == 0 {
            rows.push("No foreground frame measured for this page.".into());
            return;
        }
        rows.push(self.frames.summary(self.mode));
        if self.widgets.count > 0 {
            rows.push(self.widgets.summary("Reported widget build"));
        }
    }
}

impl Desktop {
    // Charge only the foreground page. Menus, prompts, inactive previews,
    // imported forms and the inspector itself have no running app owner.
    fn rendering_target(&mut self) -> Option<&mut Rendering> {
        if self.page.suspended
            || self.page.context != self.context
            || self.file_request.is_some()
            || self.imported.is_some()
            || self.active_controls().is_none()
        {
            return None;
        }
        Some(&mut self.page.rendering)
    }

    pub(super) fn record_render(&mut self, mode: &'static str, elapsed: Duration) {
        if let Some(sample) = self.rendering_target() {
            sample.mode = mode;
            sample.frames.add(elapsed);
        }
    }

    pub(super) fn record_widgets(&mut self, elapsed_ns: u64) {
        if let Some(sample) = self.rendering_target() {
            sample.widgets.add(Duration::from_nanos(elapsed_ns));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_frame_and_widget_samples_live_only_on_their_page() {
        let mut a = Rendering {
            mode: "Window frame",
            ..Default::default()
        };
        let b = Rendering::default();
        a.frames.add(Duration::from_micros(460));
        a.frames.add(Duration::from_micros(120));
        a.widgets.add(Duration::from_millis(3));
        let mut rows = vec![];
        a.describe(&mut rows);
        assert_eq!(a.last_frame(), "0.120 ms");
        assert!(rows[0].contains("mean 0.290 ms · peak 0.460 ms"));
        assert!(rows[1].contains("Reported widget build · 1 sample · last 3.000 ms"));
        assert_eq!(b.last_frame(), "—");
    }
}
