//! Only the host gives controls their shape. Guest strings are always data.
use super::super::{guest_rows, guest_text};
use super::{Canvas, Ink::*, printable};
use app_runtime::Control;

enum Row<'a> {
    Gap,
    Label(&'a str),
    Title(&'a str),
    Line(String),
    Address(&'a str),
    Field(&'a str, String, usize),
    Button(&'a str),
}

pub(super) struct Form<'a> {
    title: String,
    rows: Vec<Row<'a>>,
    selected: Option<usize>,
    offset: usize,
    top: usize,
    width: usize,
    margin: usize,
}

impl<'a> Form<'a> {
    pub fn styled(
        title: &str,
        controls: &'a [Control],
        focus: usize,
        active: bool,
        width: usize,
        height: usize,
        spacing: u8,
    ) -> Self {
        let margin = if width >= 60 { 3 } else { 1 };
        let inner = width - margin * 2;
        let label_width = controls
            .iter()
            .filter_map(Control::editable)
            .map(|f| f.label.chars().count())
            .max()
            .unwrap_or_default();
        // Reserve room for the value and insertion point, even with the rail open.
        let gutter = (label_width + 4).clamp(10, inner - 12);
        let mut rows = Vec::new();
        let mut cursor = 0;
        let mut selected = None;
        let mut fields = 0;
        let mut buttons = 0;
        let mut position = None;
        let mut address_end = None;
        for (i, control) in controls.iter().enumerate() {
            if i > 0
                && matches!(
                    control,
                    Control::Heading(_)
                        | Control::Group(_)
                        | Control::Status(_)
                        | Control::Address(_)
                )
            {
                rows.push(Row::Gap);
            }
            let row = match control {
                Control::Group(group) => Row::Title(&group.label),
                Control::Heading(text) => Row::Title(text),
                Control::Label(text) | Control::Status(text) => {
                    rows.extend(guest_rows(text, inner - 2).into_iter().map(Row::Line));
                    continue;
                }
                Control::Address(field) => {
                    if i == focus {
                        cursor = rows.len();
                        selected = active.then_some(cursor);
                    }
                    rows.push(Row::Address(&field.label));
                    // The runtime checks graphic ASCII. Breaks exist only in this layout.
                    for part in field.value.as_bytes().chunks(inner - 2) {
                        rows.push(Row::Label(std::str::from_utf8(part).unwrap()));
                    }
                    if i == focus {
                        address_end = Some(rows.len());
                    }
                    continue;
                }
                Control::Button((id, text)) => {
                    buttons += 1;
                    if i == focus {
                        position = Some(("Action", buttons));
                    }
                    let mut label = text.as_str();
                    if *id == 20
                        && text.is_ascii()
                        && crate::desktop::publications::Gesture::shown(controls)
                    {
                        // Keep the whole destination readable on small terminals.
                        while label.len() > inner - 6 {
                            let (line, rest) = label.split_at(inner - 6);
                            rows.push(Row::Label(line));
                            label = rest;
                        }
                    }
                    Row::Button(label)
                }
                Control::TextField(field) | Control::Multiline(field) => {
                    fields += 1;
                    if i == focus {
                        position = Some(("Field", fields));
                    }
                    let (mut label, gutter) = if field.label.chars().count() + 4 > gutter {
                        rows.push(Row::Label(&field.label));
                        ("", 2)
                    } else {
                        (field.label.as_str(), gutter)
                    };
                    if matches!(control, Control::Multiline(_)) {
                        let room = inner - gutter - 4;
                        let mut lines = guest_rows(&field.value, room);
                        // An insertion point at the margin needs its own row.
                        if i == focus && active && lines.last().unwrap().chars().count() == room {
                            lines.push(String::new());
                        }
                        for line in lines {
                            rows.push(Row::Field(label, line, gutter));
                            label = "";
                        }
                        if i == focus {
                            cursor = rows.len() - 1;
                            selected = active.then_some(cursor);
                        }
                        continue;
                    }
                    Row::Field(label, guest_text(&field.value), gutter)
                }
            };
            if i == focus {
                cursor = rows.len();
                if active && control.id().is_some() {
                    selected = Some(cursor);
                }
            }
            rows.push(row);
            if matches!(control, Control::Heading(_) | Control::Group(_))
                && spacing >= 18
                && height >= 16
            {
                rows.push(Row::Gap);
            }
        }
        let title = if let Some((kind, index)) = position {
            let total = if kind == "Field" { fields } else { buttons };
            let counter = format!("{kind} {index}/{total}");
            let room = inner - counter.len();
            format!("{:<room$}{counter}", printable(title, room - 1))
        } else {
            title.to_owned()
        };
        // Keep the heading fixed. Leave the next two controls in sight when
        // scrolling, and retain the label above a field in a narrow pane.
        let top = 1 + usize::from(height >= 9) + usize::from(height >= 16);
        let visible = height - top;
        let offset = address_end
            .map_or(cursor + 3, |end| end.min(cursor + visible))
            .saturating_sub(visible)
            .min(rows.len().saturating_sub(visible));
        Self {
            title,
            rows,
            selected,
            offset,
            top,
            width,
            margin,
        }
    }

    pub fn scroll(mut self, amount: &mut isize, height: usize) -> Self {
        let start = self.offset;
        self.offset = self
            .offset
            .saturating_add_signed(*amount)
            .min(self.rows.len().saturating_sub(height - self.top));
        *amount = self.offset as isize - start as isize;
        self
    }

    pub fn draw(&self, canvas: &mut Canvas, y: usize) {
        let width = self.width - 2 * self.margin;
        canvas.span(Body, "", self.margin);
        if y == self.top.saturating_sub(2) {
            canvas.span(Heading, &self.title, width);
        } else if y < self.top {
            canvas.span(Body, "", width);
        } else {
            let index = self.offset + y - self.top;
            let focused = self.selected == Some(index);
            let marker = if focused { "> " } else { "  " };
            match self.rows.get(index) {
                Some(Row::Title(text)) => canvas.span(Heading, &format!("  {text}"), width),
                Some(Row::Address(text)) => {
                    canvas.span(
                        if focused { Focus } else { Caption },
                        &format!("{marker}{text}  [ Ctrl-Y Copy ]"),
                        width,
                    );
                }
                Some(Row::Line(text)) => canvas.span(Body, &format!("  {text}"), width),
                Some(Row::Label(text)) => {
                    canvas.span(Body, &format!("  {text}"), width);
                }
                Some(Row::Field(label, value, gutter)) => {
                    let caption = if label.is_empty() {
                        marker.to_owned()
                    } else {
                        format!("{marker}{label}:")
                    };
                    canvas.span(if focused { Heading } else { Caption }, &caption, *gutter);
                    let room = width - gutter;
                    let text = field(value, room, focused);
                    canvas.span(if focused { Editing } else { Input }, &text, room);
                }
                Some(Row::Button(text)) => {
                    let name = clip(text, width - 6);
                    let text = format!("{marker}[ {name} ]");
                    let cells = text.chars().count();
                    canvas.span(if focused { Focus } else { Action }, &text, cells);
                    canvas.span(Body, "", width - cells);
                }
                _ => canvas.span(Body, "", width),
            }
        }
        canvas.span(Body, "", self.margin);
    }
}

fn clip(text: &str, room: usize) -> String {
    let text = printable(text, room + 1);
    if text.chars().count() > room {
        format!("{:.precision$}...", text, precision = room - 3)
    } else {
        text
    }
}

fn field(value: &str, width: usize, focused: bool) -> String {
    let room = width - 4;
    let value = if focused {
        let cells = value.chars().count();
        if cells >= room {
            let tail: String = value.chars().skip(cells - (room - 4)).collect();
            format!("...{tail}_")
        } else {
            format!("{value}_")
        }
    } else {
        clip(value, room)
    };
    format!("| {value:<room$} |")
}

#[cfg(test)]
mod tests {
    use super::super::Palette;
    use super::*;
    use app_runtime::Field;

    #[test]
    fn multiline_wraps_at_the_cell_margin_and_keeps_the_insertion_point_visible() {
        let controls = [
            Control::Heading("Draft".into()),
            Control::Multiline(Field {
                id: 1,
                label: "Post".into(),
                value: format!(
                    "Été!\n\n{}\n{}",
                    "🌹\u{202e}\x1b[2J".repeat(10),
                    "ñ".repeat(15)
                ),
            }),
            Control::Button((2, "Publier à Montréal".into())),
        ];
        for (width, height) in [(31, 5), (58, 16), (110, 32)] {
            let mut lengths = vec![];
            for spacing in [12, 24] {
                let form = Form::styled("Publisher", &controls, 1, true, width, height, spacing);
                lengths.push(form.rows.len());
                let cursor = form.selected.unwrap();
                assert!((form.offset..form.offset + height - form.top).contains(&cursor));
                let fields: Vec<_> = form
                    .rows
                    .iter()
                    .filter_map(|row| match row {
                        Row::Field(_, s, _) => Some(s.as_str()),
                        _ => None,
                    })
                    .collect();
                assert_eq!(fields[..2], [r"Ét\u{e9}!", ""]);
                assert!(fields.join("").contains(r"\u{1f339}\u{202e}\u{1b}[2J"));
                if width == 31 {
                    // Fifteen free cells. The final accent fills the last one.
                    assert_eq!(fields.last(), Some(&""));
                }
                for y in 0..height {
                    let mut canvas = Canvas {
                        palette: Palette::Mono,
                        theme: None,
                        output: String::new(),
                    };
                    form.draw(&mut canvas, y);
                    let plain = canvas
                        .output
                        .split('\x1b')
                        .skip(1)
                        .map(|s| s.split_once('m').unwrap().1)
                        .collect::<String>();
                    assert_eq!(plain.chars().count(), width);
                    assert!(!plain.contains(['\u{202e}', '\n']));
                    if y == cursor + form.top - form.offset {
                        assert!(plain.contains("> ") && plain.contains('_'));
                    }
                }
            }
            assert_eq!(lengths[1] - lengths[0], usize::from(height >= 16));
        }
        assert_eq!(clip(&"ñ".repeat(24), 7), "ññññ...");
        assert_eq!(field(&"ñ".repeat(24), 12, true), "| ...ññññ_ |");
    }

    #[test]
    fn wrapped_addresses_survive_resizing_without_creating_controls() {
        let address = "ids://".to_owned() + &"123456789a".repeat(20);
        let controls = [
            Control::Address(Field {
                id: 24,
                label: "Feed link".into(),
                value: address.clone(),
            }),
            Control::Status("one\ntwo".into()),
        ];
        for width in [32, 64, 120] {
            let form = Form::styled("Publisher", &controls, 0, true, width, 7, 12);
            let value = form
                .rows
                .iter()
                .filter_map(|row| match row {
                    Row::Label(value) => Some(*value),
                    _ => None,
                })
                .collect::<String>();
            assert_eq!(value, address);
            assert_eq!(form.selected, Some(0));
            assert_eq!(form.offset, 0);
            let mut delta = 100;
            let bottom = form.scroll(&mut delta, 7);
            assert_eq!(delta, bottom.offset as isize);
            assert_eq!(bottom.offset + 7 - bottom.top, bottom.rows.len());
            delta = -100;
            assert_eq!(bottom.scroll(&mut delta, 7).offset, 0);
        }
    }

    #[test]
    fn every_focus_stop_survives_scrolling_in_a_small_window() {
        let mut controls = vec![Control::Label("Result".into())];
        for id in 1..=18 {
            controls.push(Control::TextField(Field {
                id,
                label: format!("Address for the selected item {id}"),
                value: format!("{}\x1b[2J-{id}", "long".repeat(50)),
            }));
        }
        controls.push(Control::Button((19, "Publish".into())));
        for (width, height) in [(31, 5), (52, 14), (81, 28)] {
            for focus in 1..controls.len() {
                let form = Form::styled("Publisher", &controls, focus, true, width, height, 24);
                let mut canvas = Canvas {
                    palette: Palette::Mono,
                    theme: None,
                    output: String::new(),
                };
                for y in 0..height {
                    form.draw(&mut canvas, y);
                }
                let text = canvas.output;
                assert!(!text.contains("\x1b[2J"));
                assert_eq!(text.matches("> ").count(), 1);
                if focus == 19 {
                    assert!(text.contains("Action 1/1") && text.contains("> [ Publish ]"));
                } else {
                    assert!(text.contains(&format!("Field {focus}/18")));
                    assert!(text.contains(&format!("-{focus}_")));
                }
            }
        }
    }
}
