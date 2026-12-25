//! Only the host gives controls their shape. Guest strings are always data.
use super::super::{cells, guest_rows, guest_text, padded};
use super::{Canvas, Ink::*, printable};
use app_runtime::{Control, GroupKind};
use unicode_segmentation::UnicodeSegmentation;

enum Row<'a> {
    Gap,
    Label(&'a str),
    Group(String),
    Title(String),
    Line(String),
    Message(String),
    Address(String),
    Field(String, String, usize),
    Button {
        label: String,
        first: bool,
        last: bool,
        active: bool,
    },
}

struct Line<'a> {
    depth: usize,
    list: bool,
    row: Row<'a>,
}

enum Position {
    Field(usize),
    Action(usize),
}

pub(super) struct Form<'a> {
    title: String,
    rows: Vec<Line<'a>>,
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
            .map(|f| cells(&guest_text(&f.label)))
            .max()
            .unwrap_or_default();
        let roomy = spacing >= 18 && height >= 16;
        let mut groups = Vec::new();
        let mut rows = Vec::new();
        let mut cursor = 0;
        let mut selected = None;
        let mut fields = 0;
        let mut buttons = 0;
        let mut position = None;
        let mut focus_end = None;
        for (i, control) in controls.iter().enumerate() {
            // Group spans count controls. A wrapped caption or a multiline
            // edit can occupy many rows without changing its parent.
            let mut closed = false;
            while groups.last().is_some_and(|&(end, _)| end == i) {
                groups.pop();
                closed = true;
            }
            // Prefer the content over indentation. Even at maximum nesting,
            // reserve ten cells for a field label and twelve for editing.
            let depth = groups.len().min((inner - 22) / 2);
            let inner = inner - 2 * depth;
            let list = matches!(groups.last(), Some((_, GroupKind::List)));
            let line = |row| Line { depth, list, row };
            let wrap = |text: &str, role: fn(String) -> Row<'a>| {
                guest_rows(text, inner - 2).into_iter().map(role).map(line)
            };
            let marked = |text: &str, marker: char, role: fn(String) -> Row<'a>| {
                guest_rows(text, inner - 2)
                    .into_iter()
                    .enumerate()
                    .map(move |(i, text)| {
                        let prefix = if i == 0 { marker } else { ' ' };
                        line(role(format!("{prefix} {text}")))
                    })
            };
            if i > 0
                && !matches!(controls[i - 1], Control::Group(_))
                && !matches!(rows.last(), Some(Line { row: Row::Gap, .. }))
                && (matches!(control, Control::Heading(_) | Control::Address(_))
                    || (groups.is_empty() && matches!(control, Control::Status(_)))
                    || (roomy && (closed || matches!(control, Control::Group(_)))))
            {
                rows.push(line(Row::Gap));
            }
            let row = match control {
                Control::Group(group) => {
                    groups.push((i + 1 + group.count as usize, group.kind));
                    rows.extend(marked(&group.label, '+', Row::Group));
                    continue;
                }
                Control::Heading(title) => {
                    rows.extend(wrap(title, Row::Title));
                    if roomy && groups.is_empty() {
                        rows.push(line(Row::Gap));
                    }
                    continue;
                }
                Control::Label(text) => {
                    rows.extend(wrap(text, Row::Line));
                    continue;
                }
                Control::Status(text) => {
                    rows.extend(marked(text, '*', Row::Message));
                    continue;
                }
                Control::Address(field) => {
                    if i == focus {
                        cursor = rows.len();
                        selected = active.then_some(cursor);
                    }
                    let caption = format!("{}  [ Ctrl-Y Copy ]", guest_text(&field.label));
                    rows.extend(wrap(&caption, Row::Address));
                    // The runtime checks graphic ASCII. Breaks exist only in this layout.
                    for part in field.value.as_bytes().chunks(inner - 2) {
                        rows.push(line(Row::Label(std::str::from_utf8(part).unwrap())));
                    }
                    if i == focus {
                        focus_end = Some(rows.len());
                    }
                    continue;
                }
                Control::Button((_, text)) => {
                    buttons += 1;
                    if i == focus {
                        position = Some(Position::Action(buttons));
                        cursor = rows.len();
                        selected = active.then_some(cursor);
                    }
                    // A wrapped caption is still one button, with one pair of
                    // brackets and one focus stop. Escape before measuring it.
                    let lines = guest_rows(text, inner - 6);
                    let count = lines.len();
                    for (index, label) in lines.into_iter().enumerate() {
                        rows.push(line(Row::Button {
                            label,
                            first: index == 0,
                            last: index + 1 == count,
                            active: active && i == focus,
                        }));
                    }
                    if i == focus && count > 1 {
                        focus_end = Some(rows.len());
                    }
                    continue;
                }
                Control::TextField(field) | Control::Multiline(field) => {
                    fields += 1;
                    if i == focus {
                        position = Some(Position::Field(fields));
                    }
                    let mut label = guest_text(&field.label);
                    let gutter = (label_width + 4).clamp(10, inner - 12);
                    let gutter = if cells(&label) + 4 > gutter {
                        rows.extend(wrap(&label, Row::Line));
                        label.clear();
                        2
                    } else {
                        gutter
                    };
                    if matches!(control, Control::Multiline(_)) {
                        let room = inner - gutter - 4;
                        let mut lines = guest_rows(&field.value, room);
                        // An insertion point at the margin needs its own row.
                        if i == focus && active && cells(lines.last().unwrap()) == room {
                            lines.push(String::new());
                        }
                        for value in lines {
                            rows.push(line(Row::Field(std::mem::take(&mut label), value, gutter)));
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
            rows.push(line(row));
        }
        let title = if let Some(position) = position {
            let counter = match position {
                Position::Field(index) => format!("Field {index}/{fields}"),
                Position::Action(index) => format!("Action {index}/{buttons}"),
            };
            let room = inner - cells(&counter);
            format!("{} {counter}", padded(title, room - 1))
        } else {
            title.to_owned()
        };
        // Keep the heading fixed. Leave the next two controls in sight when
        // scrolling, and retain the label above a field in a narrow pane.
        let top = 1 + usize::from(height >= 9) + usize::from(height >= 16);
        let visible = height - top;
        let offset = focus_end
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
        } else if let Some(line) = self.rows.get(self.offset + y - self.top) {
            let focused = self.selected == Some(self.offset + y - self.top);
            let marker = if focused { "> " } else { "  " };
            let inset = line.depth * 2;
            if inset > 0 {
                canvas.span(Caption, &"| ".repeat(line.depth), inset);
            }
            let width = width - inset;
            match &line.row {
                Row::Group(text) => {
                    let used = cells(text);
                    canvas.span(Heading, text, used);
                    let rule = "-".repeat((width - used).saturating_sub(1));
                    canvas.span(Caption, &format!(" {rule}"), width - used);
                }
                Row::Title(text) => canvas.span(Heading, &format!("  {text}"), width),
                Row::Address(text) => {
                    canvas.span(
                        if focused { Focus } else { Caption },
                        &format!("{marker}{text}"),
                        width,
                    );
                }
                Row::Line(text) => canvas.span(Body, &format!("  {text}"), width),
                // Keep guest feedback distinct from protected host warnings.
                Row::Message(text) => canvas.span(Action, text, width),
                Row::Label(text) => {
                    canvas.span(Body, &format!("  {text}"), width);
                }
                Row::Field(label, value, gutter) => {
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
                Row::Button {
                    label,
                    first,
                    last,
                    active,
                } => {
                    let left = if *first { "[ " } else { "  " };
                    let right = if *last { " ]" } else { "" };
                    let text = format!("{marker}{left}{label}{right}");
                    if line.list {
                        canvas.span(if *active { Focus } else { Body }, &text, width);
                    } else {
                        let cells = cells(&text);
                        canvas.span(if *active { Focus } else { Action }, &text, cells);
                        canvas.span(Body, "", width - cells);
                    }
                }
                Row::Gap => canvas.span(Body, "", width),
            }
        } else {
            canvas.span(Body, "", width);
        }
        canvas.span(Body, "", self.margin);
    }
}

fn clip(text: &str, room: usize) -> String {
    if cells(text) > room && room >= 3 {
        format!("{}...", printable(text, room - 3))
    } else {
        printable(text, room)
    }
}

fn field(value: &str, width: usize, focused: bool) -> String {
    let room = width - 4;
    let value = if focused {
        if cells(value) >= room {
            let mut left = room - 4;
            let mut start = value.len();
            for (index, cluster) in value.grapheme_indices(true).rev() {
                let Some(rest) = left.checked_sub(cells(cluster)) else {
                    break;
                };
                start = index;
                left = rest;
            }
            format!("...{}_", &value[start..])
        } else {
            format!("{value}_")
        }
    } else {
        clip(value, room)
    };
    format!("| {} |", padded(&value, room))
}

#[cfg(test)]
mod tests {
    use super::super::{Palette, Theme};
    use super::*;
    use app_runtime::{Field, Group};
    use unicode_width::UnicodeWidthStr;

    fn group(kind: GroupKind, label: &str, count: u32) -> Control {
        Control::Group(Group {
            kind,
            label: label.into(),
            count,
        })
    }

    fn plain(row: &str) -> String {
        row.split('\x1b')
            .skip(1)
            .map(|s| s.split_once('m').unwrap().1)
            .collect()
    }

    #[test]
    fn group_guides_end_with_their_children_and_only_the_selected_list_row_is_highlighted() {
        let controls = [
            group(GroupKind::Section, "Today", 5),
            group(GroupKind::List, "Items", 2),
            Control::Button((0, "First".into())),
            Control::Button((1, "Second".into())),
            Control::Status("Saved".into()),
            Control::Button((2, "Refresh".into())),
            Control::Button((3, "Back".into())),
        ];
        for theme in [Theme::journal(), Theme::compact()] {
            let form = Form::styled("Example", &controls, 3, true, 42, 18, theme.spacing);
            for palette in [Palette::Mono, Palette::TrueColor, Palette::Indexed] {
                let mut canvas = Canvas {
                    palette,
                    theme: Some(theme.clone()),
                    output: String::new(),
                };
                let mut rows = Vec::new();
                for y in form.top..18 {
                    canvas.output.clear();
                    form.draw(&mut canvas, y);
                    let text = plain(&canvas.output);
                    assert_eq!(text.width(), 42);
                    if y == form.top {
                        assert!(text.contains("+ Today ---"));
                    }
                    for (caption, ink) in [("  [ First ]", Body), ("> [ Second ]", Focus)] {
                        if text.contains(caption) {
                            let rendered = std::mem::take(&mut canvas.output);
                            canvas.span(ink, caption, form.width - 2 * form.margin - 4);
                            assert!(rendered.contains(&canvas.output));
                        }
                    }
                    let text = text.trim();
                    if !text.is_empty() {
                        rows.push(text.trim_end_matches('-').trim_end().to_owned());
                    }
                }
                let mut expected = vec![
                    "+ Today",
                    "| + Items",
                    "| |   [ First ]",
                    "| | > [ Second ]",
                    "| * Saved",
                    "|   [ Refresh ]",
                    "[ Back ]",
                ];
                if !theme.compact {
                    expected.insert(4, "|");
                }
                assert_eq!(rows, expected);
            }
        }
    }

    #[test]
    fn deep_groups_leave_space_for_editing_at_minimum_size() {
        let mut controls = (1..=8)
            .rev()
            .map(|count| group(GroupKind::Section, "Items", count))
            .collect::<Vec<_>>();
        controls.push(Control::Multiline(Field {
            id: 0,
            label: "Item".into(),
            value: "Orchard".into(),
        }));
        let form = Form::styled("Draft", &controls, 8, true, 31, 5, 24);
        let mut canvas = Canvas {
            palette: Palette::Mono,
            theme: None,
            output: String::new(),
        };
        form.draw(&mut canvas, form.selected.unwrap() + form.top - form.offset);
        let text = plain(&canvas.output);
        assert_eq!(text.width(), 31);
        assert!(
            text.contains("| > Item:") && text.contains("| Orchard_"),
            "{text}"
        );
    }

    #[test]
    fn long_duplicate_captions_keep_their_last_word_and_one_focus_marker() {
        for caption in [
            "Post publicly to Personal feed",
            "Publicar en el canal público",
            "Publicar en el canal 月🌹 Cafe\u{301}",
            "Post publicly to Orchard for the first forty friends today",
            "Approve \x1b[2J and \u{202e} review",
        ] {
            let controls = [
                Control::Button((77, caption.into())),
                Control::Button((20, caption.into())),
            ];
            for focus in [0, 1] {
                let form = Form::styled("Example", &controls, focus, true, 31, 5, 12);
                let mut canvas = Canvas {
                    palette: Palette::Mono,
                    theme: None,
                    output: String::new(),
                };
                for y in 0..5 {
                    form.draw(&mut canvas, y);
                }
                let highlighted = canvas
                    .output
                    .split('\x1b')
                    .filter_map(|s| s.strip_prefix("[0;1;7m"))
                    .collect::<Vec<_>>();
                assert!(highlighted.len() > 1);
                assert!(highlighted[0].starts_with("> [ "));
                assert!(highlighted.last().unwrap().ends_with(" ]"));
                let label = highlighted
                    .iter()
                    .map(|part| &part[4..])
                    .collect::<String>();
                assert_eq!(label, format!("{} ]", guest_text(caption)));
                assert_eq!(canvas.output.matches("> ").count(), 1);
            }
        }
    }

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
                    .filter_map(|line| match &line.row {
                        Row::Field(_, s, _) => Some(s.as_str()),
                        _ => None,
                    })
                    .collect();
                assert_eq!(fields[..2], ["Été!", ""]);
                assert!(fields.join("").contains(r"🌹\u{202e}\u{1b}[2J"));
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
                    let plain = plain(&canvas.output);
                    assert_eq!(plain.width(), width);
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
        assert_eq!(clip("月月月月", 6), "月...");
        assert_eq!(field("12345月月", 12, true), "| ...月月_ |");
        assert_eq!(field("12345月e\u{301}", 12, true), "| ...5月e\u{301}_ |");
    }

    #[test]
    fn a_full_draft_with_an_expanded_label_keeps_its_content_and_cursor() {
        let draft = "月e\u{301}🌹".repeat(400);
        assert_eq!(draft.len(), 4000);
        let controls = [Control::Multiline(Field {
            id: 1,
            label: "Texto de la publicación ".repeat(10),
            value: draft.clone(),
        })];
        for width in [31, 45, 62, 110] {
            let form = Form::styled("Página", &controls, 0, true, width, 5, 12);
            let mut displayed = String::new();
            for line in &form.rows {
                if let Row::Field(_, value, gutter) = &line.row {
                    assert!(value.width() + gutter + 4 <= width - 2 * form.margin);
                    displayed.push_str(value);
                }
            }
            assert_eq!(displayed, draft);
            let cursor = form.selected.unwrap();
            assert!((form.offset..form.offset + 5 - form.top).contains(&cursor));
        }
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
                .filter_map(|line| match &line.row {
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
