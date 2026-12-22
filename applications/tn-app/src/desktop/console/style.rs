//! The host alone emits terminal sequences. Measure and clip plain cells first.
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
    RailTitle,
    Body,
    Heading,
    Focus,
    Approval,
    Key,
    Status,
}

use Ink::*;

struct Canvas {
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
            RailTitle => (("144;218;184", 115), SIDE, "1;4"),
            Body => (("232;238;230", 254), PAPER, "0"),
            Heading => (("159;226;192", 115), PAPER, "1;4"),
            Focus => (("18;54;43", 22), ("161;224;191", 158), "1;7"),
            Approval => (("54;39;16", 52), ("248;202;127", 222), "1;7"),
            Key => (("171;231;199", 158), TOP, "1"),
            Status => (("255;220;152", 222), TOP, "1"),
        };
        let weight = if matches!(ink, Bar | Body | Rail) {
            ""
        } else {
            "1;"
        };
        match self.palette {
            Palette::TrueColor => {
                write!(self.output, "\x1b[0;{weight}38;2;{};48;2;{}m", fg.0, bg.0)
            }
            Palette::Indexed => write!(self.output, "\x1b[0;{weight}38;5;{};48;5;{}m", fg.1, bg.1),
            Palette::Mono => write!(self.output, "\x1b[0;{mono}m"),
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
            "    F10 Host"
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
    fn new(lines: &'a [String], height: usize, width: usize, title: Ink, centered: bool) -> Self {
        let nav = matches!(title, RailTitle);
        let base = if nav { Rail } else { Body };
        let margin = if centered {
            let widest = lines.iter().map(String::len).max().unwrap_or(0);
            (width.saturating_sub(62.max(widest + 2)) / 2).max(1)
        } else if nav || width < 40 {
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
        let gap = usize::from(space > top && height >= 10);
        let mut rows = vec![(base, ""); top];
        rows.push((title, lines[0].as_str()));
        if gap > 0 {
            rows.push((base, ""));
        }
        for (i, line) in lines[1..].iter().enumerate() {
            if nav && i == super::PLACES.len() && space > top + gap {
                rows.push((base, ""));
            }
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
    pub(super) fn render(&self, size: (usize, usize), palette: Palette) -> String {
        let (columns, height) = size;
        // Leave the last cell to erase-in-line so the cursor never wraps.
        let width = columns.saturating_sub(1);
        let mut canvas = Canvas {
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
        let mut view = self.layout(size);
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
                        "Choose a place or a section.",
                        "",
                        "Up / Down   Move through the list",
                        "Enter       Open the selection",
                    ]
                } else {
                    [
                        "Press F2 to open navigation.",
                        "",
                        "F10     Host settings",
                        "Ctrl-D  Exit",
                    ]
                };
                view.page = vec![format!("Welcome, {subject}")];
                view.page.extend(guide.map(String::from));
            }
            view.hints = if width >= 63 {
                "F2 Navigation  Tab Move  Enter Select  Esc Back  Ctrl-D Exit"
            } else if width >= 43 {
                "F2 Nav  Tab Move  Enter Select  Esc Back"
            } else {
                "F2 Nav  Enter Select  Esc Back"
            };
        }
        let rail = (nav > 0).then(|| Panel::new(&view.navigation, h, nav, RailTitle, false));
        let page = (nav < width).then(|| {
            Panel::new(
                &view.page,
                h,
                width - nav - usize::from(divider),
                if prompt { Approval } else { Heading },
                self.overlay.is_some(),
            )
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
                if let Some(page) = &page {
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
            assert_eq!(frame.matches("> ").count(), 1);
            assert_eq!(
                frame.matches("38;").count() > 0,
                !matches!(palette, Palette::Mono)
            );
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
