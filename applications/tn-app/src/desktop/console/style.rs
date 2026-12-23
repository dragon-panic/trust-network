//! The host alone emits terminal sequences. Measure and clip plain cells first.
mod form;
use super::{Desktop, printable, visible};
use std::{env, fmt::Write};

#[derive(Clone, Copy)]
pub(super) enum Palette {
    TrueColor,
    Indexed,
    Mono,
}

impl Palette {
    pub(super) fn detect() -> Self {
        let term = env::var("TERM").unwrap_or_default();
        if env::var_os("NO_COLOR").is_some_and(|s| !s.is_empty()) || term == "dumb" {
            Self::Mono
        } else if matches!(env::var("COLORTERM").as_deref(), Ok("truecolor" | "24bit")) {
            Self::TrueColor
        } else if term.contains("256color") {
            Self::Indexed
        } else {
            Self::Mono
        }
    }
}

#[derive(Clone, Copy)]
enum Ink {
    Bar,
    Brand,
    Rail,
    Current,
    Body,
    Heading,
    Caption,
    Input,
    Editing,
    Action,
    Focus,
    Approval,
    Key,
    Status,
}

use super::super::theme::Theme;
use Ink::*;

struct Canvas {
    theme: Option<Theme>,
    palette: Palette,
    output: String,
}

impl Canvas {
    fn span(&mut self, ink: Ink, text: &str, width: usize) {
        // Foreground and background always travel together, including on light terminals.
        // Each swatch pairs its RGB channels with the xterm equivalent.
        const TOP: (&str, u8) = ("29;58;52", 23);
        const SIDE: (&str, u8) = ("26;45;42", 236);
        const PAPER: (&str, u8) = ("17;31;30", 234);
        let (fg, bg, mono) = match ink {
            Bar => (("223;239;230", 194), TOP, "0"),
            Brand => (("255;250;230", 230), ("31;99;80", 29), "1"),
            Rail => (("201;223;213", 152), SIDE, "0"),
            Current => (("152;237;194", 115), SIDE, "1"),
            Body => (("232;238;230", 254), PAPER, "0"),
            Heading => (("159;226;192", 115), PAPER, "1;4"),
            Caption => (("176;204;198", 152), PAPER, "0"),
            Input => (("231;242;248", 255), ("33;53;64", 237), "0"),
            Editing => (("14;40;55", 17), ("189;225;246", 153), "1;7"),
            Action => (("143;230;187", 115), PAPER, "1"),
            Focus => (("18;54;43", 22), ("161;224;191", 158), "1;7"),
            Approval => (("54;39;16", 52), ("248;202;127", 222), "1;7"),
            Key => (("171;231;199", 158), TOP, "1"),
            Status => (("255;220;152", 222), TOP, "1"),
        };
        let weight = if matches!(ink, Bar | Body | Rail | Caption | Input) {
            ""
        } else {
            "1;"
        };
        let custom = self.theme.as_ref().and_then(|theme| {
            let (fg, bg) = match ink {
                Body => (&theme.ink, &theme.paper),
                Heading | Action => (&theme.accent, &theme.paper),
                Caption => (&theme.muted, &theme.paper),
                Input => (&theme.ink, &theme.soft),
                // Protected identity, focus, prompts and warnings keep their own colors.
                _ => return None,
            };
            Some((Theme::rgb(fg), Theme::rgb(bg), theme.compact))
        });
        match (self.palette, custom) {
            (Palette::TrueColor, Some(([r, g, b], [x, y, z], _))) => {
                write!(
                    self.output,
                    "\x1b[0;{weight}38;2;{r};{g};{b};48;2;{x};{y};{z}m"
                )
            }
            (Palette::Indexed, Some((_, _, false))) => {
                let fg = match ink {
                    Heading | Action => 23,
                    Caption => 240,
                    _ => 235,
                };
                let bg = if matches!(ink, Input) { 254 } else { 230 };
                write!(self.output, "\x1b[0;{weight}38;5;{fg};48;5;{bg}m")
            }
            (Palette::TrueColor, _) => {
                write!(self.output, "\x1b[0;{weight}38;2;{};48;2;{}m", fg.0, bg.0)
            }
            (Palette::Indexed, _) => {
                write!(self.output, "\x1b[0;{weight}38;5;{};48;5;{}m", fg.1, bg.1)
            }
            (Palette::Mono, _) => write!(self.output, "\x1b[0;{mono}m"),
        }
        .unwrap();
        let text = printable(text, width);
        write!(self.output, "{text:width$}").unwrap();
    }

    fn header(&mut self, width: usize, brand: usize, mode: &str, context: &str) {
        let mut room = width;
        if width >= brand + context.len() + mode.len() + 5 {
            self.span(Brand, "  Trust Network", brand);
            room -= brand;
        }
        let settings = if room >= context.len() + mode.len() + 17 {
            "    Ctrl-O Host"
        } else {
            ""
        };
        let end = format!(" {mode}{settings} ");
        let room = room - end.len();
        let label = if room >= context.len() + 3 {
            format!("  {context}")
        } else if room + 2 >= context.len() {
            context.replace(" / ", "/")
        } else {
            context.rsplit(" / ").next().unwrap().into()
        };
        self.span(Bar, &label, room);
        self.span(Key, &end, end.len());
    }

    fn footer(&mut self, width: usize, hints: &str, status: Option<&str>) {
        if let Some(text) = status {
            self.span(Status, &format!("  {text}"), width);
            return;
        }
        let mut left = width;
        let pad = if width >= 60 { 2 } else { 1 };
        for hint in hints.split("  ") {
            let (key, action) = hint.split_once(' ').unwrap_or((hint, ""));
            if hint.len() + pad > left {
                break;
            }
            self.span(Bar, "", pad);
            self.span(Key, key, key.len());
            if !action.is_empty() {
                self.span(Bar, &format!(" {action}"), action.len() + 1);
            }
            left -= hint.len() + pad;
        }
        self.span(Bar, "", left);
    }

    fn panel(&mut self, panel: &Panel, y: usize) {
        let (ink, text) = panel.rows.get(y).copied().unwrap_or((panel.base, ""));
        let inner = panel.width - 2 * panel.margin;
        self.span(panel.base, "", panel.margin);
        if text.len() < inner && !text.is_empty() {
            self.span(ink, &format!(" {text}"), inner);
        } else {
            self.span(ink, text, inner);
        }
        self.span(panel.base, "", panel.margin);
    }
}

struct Panel<'a> {
    base: Ink,
    margin: usize,
    width: usize,
    rows: Vec<(Ink, &'a str)>,
}

impl<'a> Panel<'a> {
    fn navigation(lines: &'a [String], height: usize, width: usize, group: usize) -> Self {
        let space = height - lines.len();
        let top = usize::from(space > 0 && height >= 15);
        let mut rows = vec![(Rail, ""); top];
        for (i, line) in lines.iter().enumerate() {
            if i > 0 && i == group && space > top {
                rows.push((Rail, ""));
            }
            let ink = if line.starts_with("> ") {
                Focus
            } else if line.starts_with("  * ") {
                Current
            } else if line.starts_with("Networks  ") || line.starts_with("In ") || line == "Review"
            {
                Key
            } else {
                Rail
            };
            rows.push((ink, line.as_str()));
        }
        Self {
            base: Rail,
            margin: 1,
            width,
            rows,
        }
    }

    fn new(lines: &'a [String], height: usize, width: usize, title: Ink, centered: bool) -> Self {
        let base = Body;
        let margin = if centered {
            let widest = lines.iter().map(String::len).max().unwrap_or(0);
            (width.saturating_sub(62.max(widest + 2)) / 2).max(1)
        } else if width < 40 {
            1
        } else {
            2
        };
        // Spend only surplus rows on padding. Approval scrolling must agree
        // exactly with Dialog::reviewed, even at the minimum height.
        let space = height - lines.len();
        let top = if centered {
            space / 3
        } else {
            usize::from(space > 0 && height >= 15)
        };
        let mut rows = vec![(base, ""); top];
        rows.push((title, lines[0].as_str()));
        if space > top && height >= 10 {
            rows.push((base, ""));
        }
        for line in &lines[1..] {
            // Only lists have a host-supplied focus prefix. Approval text is literal.
            let ink = if !matches!(title, Approval) && line.starts_with("> ") {
                Focus
            } else {
                base
            };
            rows.push((ink, line));
        }
        Self {
            base,
            margin,
            width,
            rows,
        }
    }
}

impl Desktop {
    pub(super) fn render(&mut self, size: (usize, usize), palette: Palette) -> String {
        let (columns, height) = size;
        // Leave the last cell to erase-in-line so the cursor never wraps.
        let width = columns.saturating_sub(1);
        let mut canvas = Canvas {
            theme: self.active_controls().map(|_| self.themes.active().clone()),
            palette,
            output: String::new(),
        };
        let prompt = self.prompt();
        if !visible(size, prompt) {
            canvas.output.push_str("\x1b[2J\x1b[1;1H");
            canvas.span(
                Status,
                if prompt {
                    "Resize to 60x7 or Esc"
                } else {
                    "Resize to 32x7 or Ctrl-D"
                },
                width,
            );
            canvas.output.push_str("\x1b[0m");
            return canvas.output;
        }
        let mut view = self.layout(size, false);
        let h = height - 2;
        let nav = if view.navigation.is_empty() {
            0
        } else if view.page.is_empty() {
            width
        } else {
            (width / 4).clamp(25, 32)
        };
        let split = nav > 0 && nav < width;
        let divider = split && matches!(palette, Palette::Mono);
        let brand = if split { nav } else { 17 };
        if self.overlay.is_none() {
            if self.page.release == "Host" && nav < width {
                let subject = self.labels().1;
                let guide = if self.navigating {
                    [
                        if self.library.work.is_some() {
                            "Choose an application."
                        } else {
                            "Choose a place or a section."
                        },
                        "",
                        "Up / Down   Move through the list",
                        "Enter       Open the selection",
                    ]
                } else {
                    [
                        "Press F2 to open navigation.",
                        "",
                        "Ctrl-O  Host settings",
                        "Ctrl-D  Exit",
                    ]
                };
                view.page = vec![format!("Welcome, {subject}")];
                view.page.extend(guide.map(String::from));
            }
            view.hints = if self.can_organize() && self.navigating && self.networks.focus.is_none()
            {
                "Enter Open  Ctrl-T Theme  Ctrl-E Organize sidebar  Tab Move  F2 Navigation  Esc Back"
            } else if self.page.release == "Organize sidebar" {
                "Enter Edit shortcut  Tab Move  Esc Back"
            } else if self.page.permissions.is_some() {
                "Enter Open  Tab Move  Esc Back  F2 Navigation"
            } else if self.page.release == "Observer" {
                "Enter Details  Tab Move  Esc Back  F2 Navigation"
            } else if width >= 63 {
                "F2 Navigation  Tab Move  Enter Select  Esc Back  Ctrl-D Exit"
            } else if width >= 43 {
                "F2 Nav  Tab Move  Enter Select  Esc Back"
            } else {
                "F2 Nav  Enter Select  Esc Back"
            };
        }
        let rail = (nav > 0).then(|| {
            let group = if self.library.work.is_some() {
                view.navigation
                    .iter()
                    .position(|l| l.starts_with("In "))
                    .unwrap_or(0)
            } else {
                super::PLACES.len()
            };
            Panel::navigation(&view.navigation, h, nav, group)
        });
        let form = self.page.guest.as_ref()
            .filter(|_| nav < width && self.overlay.is_none())
            .map(|guest| {
                let controls = guest.controls();
                if !self.navigating {
                    view.hints = match controls.get(self.page.focus) {
                        Some(app_runtime::Control::Address(_)) => "Ctrl-Y Copy address  PgUp/PgDn Scroll  Tab Next  Esc Back",
                        Some(app_runtime::Control::Multiline(_)) => "Enter New line  Tab Next  Ctrl-U Clear  PgUp/PgDn Scroll  Ctrl-T Theme",
                        Some(app_runtime::Control::TextField(_)) => "Type to edit  Ctrl-U Clear  Tab Next  Shift-Tab Previous  Esc Back  F2 Navigation",
                        Some(app_runtime::Control::Button(_)) => "Enter Run  Tab Next  Shift-Tab Previous  Esc Back  F2 Navigation",
                        _ => view.hints,
                    };
                }
                form::Form::styled(&self.page.release, controls, self.page.focus, !self.navigating,
                    width - nav - usize::from(divider), h, self.themes.active().spacing).scroll(&mut self.scroll, h)
            });
        if !prompt && self.themes.previewing() {
            view.status = Some(format!(
                "{}  Ctrl-S Save  Ctrl-R Undo  Ctrl-T Switch",
                self.themes.active().name()
            ));
        } else if !prompt && self.themes.invalid() {
            view.status = Some("Invalid theme. Ctrl-T to preview a replacement".into());
        }
        if self.scroll != 0 {
            view.status = Some("PgUp/PgDn Scroll  Any other key returns to focus".into());
        }
        let page = (nav < width && form.is_none()).then(|| {
            let mut panel = Panel::new(
                &view.page,
                h,
                width - nav - usize::from(divider),
                if prompt { Approval } else { Heading },
                self.overlay.is_some(),
            );
            if self.page.permissions.is_some() && self.overlay.is_none() {
                for (ink, text) in &mut panel.rows {
                    if matches!(*text, "On this device" | "Review this session") {
                        *ink = Action;
                    }
                }
            }
            panel
        });
        for i in 0..height {
            write!(canvas.output, "\x1b[{};1H", i + 1).unwrap();
            if i == 0 {
                canvas.header(width, brand, view.mode, &view.context);
            } else if i == height - 1 {
                canvas.footer(width, view.hints, view.status.as_deref());
            } else {
                if let Some(rail) = &rail {
                    canvas.panel(rail, i - 1);
                }
                if divider {
                    canvas.span(Rail, "|", 1);
                }
                if let Some(form) = &form {
                    form.draw(&mut canvas, i - 1);
                } else if let Some(page) = &page {
                    canvas.panel(page, i - 1);
                }
            }
            canvas.output.push_str("\x1b[K\x1b[0m");
        }
        canvas.output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::{Event, Home};

    #[test]
    fn only_the_focused_pane_gets_a_highlight_and_text_cannot_style_it() {
        let mut desk = Desktop::new(Home::Demo("Sidebar".into()));
        desk.handle(Event::Enter);
        desk.handle(Event::Enter);
        desk.page.rows[0] = "Note\x1b[2J\r\n".into();
        for palette in [Palette::TrueColor, Palette::Indexed, Palette::Mono] {
            let frame = desk.render((80, 16), palette);
            assert!(frame.contains("> Note?[2J??"));
            assert!(!frame.contains("\x1b[2J"));
            assert!(!frame.contains("> Resources"));
            assert!(!frame.contains("Sidebar"));
            assert!(frame.contains("Personal"));
            assert_eq!(frame.matches("> ").count(), 1);
            assert_eq!(
                frame.matches("38;").count() > 0,
                !matches!(palette, Palette::Mono)
            );
        }
    }

    #[test]
    fn permission_headings_never_take_focus_or_hide_the_selected_action() {
        use crate::desktop::review::Section;
        let mut desk = Desktop::new(Home::Demo("Sidebar".into()));
        for section in [Section::Home, Section::Applications, Section::Services] {
            desk.open_permissions(section);
            for label in desk.page.rows.clone() {
                for size in [(32, 7), (72, 10), (80, 16), (110, 32)] {
                    let frame = desk.render(size, Palette::Mono);
                    assert!(
                        frame.contains(&format!("> [ {label} ]")),
                        "{size:?} {frame}"
                    );
                    assert_eq!(frame.matches("> ").count(), 1);
                    if size.1 >= 16 && section == Section::Home {
                        assert!(frame.contains("On this device"));
                        assert!(frame.contains("Review this session"));
                    }
                }
                desk.handle(Event::Next);
            }
            assert_eq!(desk.page.focus, 0);
        }
    }

    #[test]
    fn approval_padding_never_hides_the_last_reviewed_character() {
        let mut desk = Desktop::new(Home::Demo("Sidebar".into()));
        for _ in 0..3 {
            desk.handle(Event::Enter);
        }
        desk.page.rows[0] = "X".repeat(45);
        let question = format!("Read {} once?", desk.page.rows[0]);
        assert_eq!(question.len(), 56);
        for size in [(60, 7), (72, 10), (120, 30)] {
            let frame = desk.render(size, Palette::TrueColor);
            assert!(frame.contains(&question));
            assert!(!frame.contains("Sidebar"));
        }
    }
}
