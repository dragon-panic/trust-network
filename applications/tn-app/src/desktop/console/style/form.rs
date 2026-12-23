//! Only the host gives controls their shape. Guest strings are always data.
use super::{Canvas, Ink::*, printable};
use app_runtime::Control;

enum Row<'a> {
    Gap,
    Label(&'a str),
    Field(&'a str, &'a str),
    Button(&'a str),
}

pub(super) struct Form<'a> {
    title: String,
    rows: Vec<Row<'a>>,
    selected: Option<usize>,
    offset: usize,
    top: usize,
    width: usize,
    gutter: usize,
    margin: usize,
}

impl<'a> Form<'a> {
    pub fn new(
        title: &str,
        controls: &'a [Control],
        focus: usize,
        active: bool,
        width: usize,
        height: usize,
    ) -> Self {
        let margin = if width >= 60 { 3 } else { 1 };
        let inner = width - margin * 2;
        let label_width = controls
            .iter()
            .filter_map(|c| match c {
                Control::TextField(f) => Some(f.label.chars().count()),
                _ => None,
            })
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
        let mut run = 0;
        for (i, control) in controls.iter().enumerate() {
            // Break long banks of controls into smaller groups. Consecutive
            // labels can be lines of one message and must stay together.
            if i > 0
                && (std::mem::discriminant(&controls[i - 1]) != std::mem::discriminant(control)
                    || (height >= 16 && run == 5 && control.id().is_some()))
            {
                rows.push(Row::Gap);
                run = 0;
            }
            run += 1;
            let row = match control {
                Control::Label(text) => Row::Label(text),
                Control::Button((_, text)) => {
                    buttons += 1;
                    if i == focus {
                        position = Some(("Action", buttons));
                    }
                    Row::Button(text)
                }
                Control::TextField(field) => {
                    fields += 1;
                    if i == focus {
                        position = Some(("Field", fields));
                    }
                    if field.label.chars().count() + 4 > gutter {
                        rows.push(Row::Label(&field.label));
                        Row::Field("", &field.value)
                    } else {
                        Row::Field(&field.label, &field.value)
                    }
                }
            };
            if i == focus {
                cursor = rows.len();
                if active && control.id().is_some() {
                    selected = Some(cursor);
                }
            }
            rows.push(row);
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
        let offset = (cursor + 3)
            .saturating_sub(visible)
            .min(rows.len().saturating_sub(visible));
        Self {
            title,
            rows,
            selected,
            offset,
            top,
            width,
            gutter,
            margin,
        }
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
                Some(Row::Label(text)) => {
                    canvas.span(Body, &format!("  {text}"), width);
                }
                Some(Row::Field(label, value)) => {
                    let gutter = if label.is_empty() { 2 } else { self.gutter };
                    let caption = if label.is_empty() {
                        marker.to_owned()
                    } else {
                        format!("{marker}{label}:")
                    };
                    canvas.span(if focused { Heading } else { Caption }, &caption, gutter);
                    let room = width - gutter;
                    let text = field(value, room, focused);
                    canvas.span(if focused { Editing } else { Input }, &text, room);
                }
                Some(Row::Button(text)) => {
                    let name = clip(text, width - 6);
                    let text = format!("{marker}[ {name} ]");
                    canvas.span(if focused { Focus } else { Action }, &text, text.len());
                    canvas.span(Body, "", width - text.len());
                }
                _ => canvas.span(Body, "", width),
            }
        }
        canvas.span(Body, "", self.margin);
    }
}

fn clip(text: &str, room: usize) -> String {
    let mut text = printable(text, room + 1);
    if text.len() > room {
        text.replace_range(room - 3.., "...");
    }
    text
}

fn field(value: &str, width: usize, focused: bool) -> String {
    let room = width - 4;
    let value = if focused {
        let text = printable(value, value.len());
        if text.len() >= room {
            format!("...{}_", &text[text.len() - (room - 4)..])
        } else {
            format!("{text}_")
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
                let form = Form::new("Publisher", &controls, focus, true, width, height);
                let mut canvas = Canvas {
                    palette: Palette::Mono,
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
