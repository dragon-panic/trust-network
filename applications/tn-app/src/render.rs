//! App content uses printable, single-column ASCII. Keep escapes visible,
//! including bidi formatting, and reserve terminal control for the host.
use crate::host::Host;
use std::fmt::Write;

fn literal(text: &str) -> String {
    text.chars().flat_map(char::escape_default).collect()
}

fn time(seconds: u32) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn status(host: &Host) -> String {
    if host.failed() {
        host.notice.into()
    } else if host.starting() {
        "Starting".into()
    } else if let Some(s) = &host.presenter.session {
        let verb = if s.paused { "Paused" } else { "Playing" };
        format!(
            "{verb} {} / {}",
            time(s.position),
            time(host.view.current().seconds)
        )
    } else if host.confirming() {
        "Awaiting approval".into()
    } else if !host.available {
        "Unavailable".into()
    } else if !host.notice.is_empty() {
        host.notice.into()
    } else {
        "Ready".into()
    }
}

fn body(host: &Host, width: usize, height: usize) -> Vec<String> {
    let view = &host.view;
    if host.confirming() {
        // Nothing supplied by the script appears on this surface.
        return vec![
            "Host approval".into(),
            format!("Play local item {}?", view.index() + 1),
            format!("Duration {}", time(view.current().seconds)),
        ];
    }

    let mut lines = vec![literal(&view.heading)];
    let count = height - 2;
    let first = (view.index() + 1).saturating_sub(count);
    for (i, row) in view.rows.iter().enumerate().skip(first).take(count) {
        let marker = if row.id == view.selected { '>' } else { ' ' };
        let prefix = format!("{marker} {}  ", i + 1);
        let duration = time(row.seconds);
        let space = width - prefix.len() - duration.len() - 1;
        let mut label = literal(&row.label);
        if label.len() > space {
            label.truncate(space - 3);
            label.push_str("...");
        }
        lines.push(format!("{prefix}{label:space$} {duration}"));
    }
    if !host.failed() && host.presenter.session.is_none() {
        lines.push(format!("[ {} ]", literal(&view.button.1)));
    }
    lines
}

fn fixture(host: &Host) -> (String, &'static str) {
    match &host.model {
        crate::script::Model::Native => ("Local fixture".into(), "Local"),
        #[cfg(feature = "component")]
        crate::script::Model::Component(worker) => match &worker.release {
            Some(release) => (format!("{} | Test key", release.name), "Test"),
            None => ("Wasm fixture".into(), "Wasm"),
        },
    }
}

fn mode(host: &Host) -> &'static str {
    if host.live() {
        "Playback"
    } else {
        "Simulation"
    }
}

pub fn line(host: &Host) -> String {
    let mut text = format!(
        "TN  {}  |  {}  |  quit to exit\n",
        mode(host),
        fixture(host).0
    );
    for row in body(host, 64, 128) {
        writeln!(text, "  {row}").unwrap();
    }
    if host.failed() {
        writeln!(text, "refresh to restart / quit").unwrap();
    } else if host.confirming() {
        writeln!(text, "Host decision: yes / no").unwrap();
    } else if host.live() {
        let controls = if host.presenter.session.is_some() {
            "pause / resume / seek SECONDS / stop / quit"
        } else {
            "select NUMBER / play / refresh / quit"
        };
        writeln!(text, "{controls}").unwrap();
    } else if host.presenter.session.is_some() {
        writeln!(text, "tick SECONDS / pause / resume / stop / switch / quit").unwrap();
    } else {
        writeln!(
            text,
            "select NUMBER / play / switch / refresh / availability / quit"
        )
        .unwrap();
    }
    if (host.confirming() || host.presenter.session.is_some()) && !host.notice.is_empty() {
        writeln!(text, "{}", host.notice).unwrap();
    }
    writeln!(
        text,
        "Host  |  {}    Starts {}",
        status(host),
        host.presenter.starts
    )
    .unwrap();
    text
}

#[cfg(any(feature = "tui", test))]
pub const MIN_WIDTH: usize = 26;
#[cfg(any(feature = "tui", test))]
pub const MIN_HEIGHT: usize = 9;

// Leave the rightmost column free so the terminal never wraps into a host row.
#[cfg(any(feature = "tui", test))]
pub fn screen(host: &Host, columns: usize, rows: usize) -> Vec<String> {
    let width = columns.saturating_sub(1);
    let mode = mode(host);
    if columns < MIN_WIDTH || rows < MIN_HEIGHT {
        return vec![
            format!("{mode}  q exit  26x9")
                .chars()
                .take(width)
                .collect(),
        ];
    }
    let (label, short) = fixture(host);
    let mut lines = vec![if width >= 38 + label.len() {
        format!(" TN   {mode}    |    {label}    |    q exit")
    } else {
        format!("{mode}  {short}  q exit")
    }];
    let mut content = body(host, width.min(62), rows - 5);
    if rows >= 14 {
        lines.push(String::new());
        content.insert(1, String::new());
        if !host.confirming() && host.presenter.session.is_none() {
            content.insert(content.len() - 1, String::new());
        }
    }
    lines.extend(content);
    lines.resize(rows - 4, String::new());

    let controls = if host.failed() {
        "r restart    q exit"
    } else if host.confirming() {
        "y approve   n deny"
    } else if let Some(s) = &host.presenter.session {
        if s.paused {
            "Space resume   Esc stop"
        } else {
            "Space pause    Esc stop"
        }
    } else if width >= 42 {
        "Up/Down select    Enter play"
    } else {
        "j/k select   Enter play"
    };
    lines.push(controls.into());
    lines.push(if host.failed() {
        "".into()
    } else if host.live() && host.presenter.session.is_some() {
        "Left/Right seek 2s".into()
    } else if host.live() {
        "r refresh    F10 exit".into()
    } else if width >= 53 {
        "Tab switch    u availability    r refresh    F10 exit".into()
    } else {
        "Tab switch  u on/off".into()
    });
    let extra =
        if !host.notice.is_empty() && (host.confirming() || host.presenter.session.is_some()) {
            host.notice.into()
        } else if let Some(s) = &host.presenter.session {
            let size = width.min(62);
            let n = size * s.position as usize / host.view.current().seconds as usize;
            format!("{}{}", "=".repeat(n), "-".repeat(size - n))
        } else if width >= 48 {
            "-".repeat(width.min(62))
        } else {
            format!("Starts {}", host.presenter.starts)
        };
    lines.push(extra);
    let mut footer = status(host);
    if width >= 48 {
        write!(footer, "    Starts {}", host.presenter.starts).unwrap();
    }
    lines.push(footer);
    for line in &mut lines {
        line.truncate(width);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_layout_keeps_host_rows_and_clips_only_the_label() {
        let host = Host::new();
        assert_eq!(
            screen(&host, 26, 9),
            [
                "Simulation  Local  q exit",
                "Library",
                "> 1  Night scree... 00:40",
                "  2  The ferry      04:00",
                "[ Play selected ]",
                "j/k select   Enter play",
                "Tab switch  u on/off",
                "Starts 0",
                "Ready",
            ]
        );
        for columns in 1..=100 {
            for rows in 1..=16 {
                let frame = screen(&host, columns, rows);
                assert!(frame.len() <= rows && frame.iter().all(|s| s.len() < columns));
            }
        }
        let wide = screen(&host, 100, 16);
        assert_eq!(
            wide[4],
            "> 1  Night screening                                     00:40"
        );
        assert_eq!(wide[15], "Ready    Starts 0");
    }
}
