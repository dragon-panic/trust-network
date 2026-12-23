// Append only to the frozen copy of desktop/console/style.rs.
#[test]
fn capture_terminal_baseline() {
    use crate::desktop::{App, Home, work::Work};
    use app_runtime::{Control, Field};
    use std::path::Path;

    fn plain(frame: &str) -> String {
        frame
            .split('\x1b')
            .skip(1)
            .filter_map(|s| {
                s.split_once('m')
                    .filter(|(code, _)| code.starts_with("[0;"))
            })
            .map(|(_, text)| text)
            .collect()
    }

    let mut captures = String::new();
    let root = Path::new("terminal-trial");
    std::fs::create_dir_all(root).unwrap();
    let work = Work::open(root, root, None, false, Default::default()).unwrap();
    let mut desk = Desktop::installed(
        Home::Demo("Sidebar".into()),
        None,
        Some(work),
        Default::default(),
        Default::default(),
        1,
    );
    desk.open_app(App::Observer);
    desk.navigating = true;
    for (name, captions) in [
        ("Sidebar", ["Applications", "Permissions", "Observer"]),
        (
            "Shortcuts",
            ["Go to Applications", "Go to Permissions", "Go to Observer"],
        ),
        (
            "Reordered",
            ["Go to Observer", "Go to Applications", "Go to Permissions"],
        ),
        (
            "Translated",
            ["Ir a Aplicaciones", "Ir a Permisos", "Ir al Observador"],
        ),
        (
            "Duplicate",
            ["Go to Observer", "Go to Permissions", "Go to Observer"],
        ),
    ] {
        let nav = desk.nav.as_mut().unwrap();
        nav.rows = captions.map(String::from).to_vec();
        if name == "Sidebar" {
            nav.rows.push("Library overview".into());
        }
        nav.focus = 2;
        writeln!(captures, "[{name}]").unwrap();
        for line in desk
            .render((32, 12), Palette::Mono)
            .split("\x1b[K")
            .take(12)
        {
            let row = plain(line);
            assert_eq!(row.chars().count(), 31);
            writeln!(captures, "{}", row.trim_end()).unwrap();
        }
    }
    let mut form = |title, controls: &[Control], focus| {
        assert!(app_runtime::validate_controls(controls));
        let view = form::Form::styled(title, controls, focus, true, 31, 10, 12);
        writeln!(
            captures,
            "[{title} / control {}]",
            controls[focus].id().unwrap()
        )
        .unwrap();
        for y in 0..10 {
            let mut canvas = Canvas {
                palette: Palette::Mono,
                theme: None,
                output: String::new(),
            };
            view.draw(&mut canvas, y);
            let row = plain(&canvas.output);
            assert_eq!(row.chars().count(), 31);
            writeln!(captures, "{}", row.trim_end()).unwrap();
        }
        captures.truncate(captures.trim_end().len());
        captures.push('\n');
    };
    let button = |id, name: &str| Control::Button((id, name.into()));
    let text = |id, label: &str, value: &str| {
        Control::TextField(Field {
            id,
            label: label.into(),
            value: value.into(),
        })
    };
    form(
        "Notes",
        &[
            text(7, "Text", "Café 🌹"),
            button(9, "Save"),
            Control::Label("".into()),
        ],
        0,
    );
    form(
        "Files",
        &[button(1, "Open library"), button(2, "Set up library")],
        0,
    );
    form(
        "Reader",
        &[
            text(100, "Address", ""),
            button(2, "Read public edition or work"),
        ],
        1,
    );
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../tests/application-runtime/publisher-composer.json"
    ))
    .unwrap();
    let mut controls: Vec<Control> = serde_json::from_value(fixture["controls"].clone()).unwrap();
    form("Publisher", &controls, 3);
    controls[3] = button(77, "Post publicly to Personal feed");
    form("Publisher", &controls, 3);
    for caption in [
        "Post publicly to Personal feed",
        "Publicar en el canal público",
    ] {
        controls[3] = button(20, caption);
        controls[4] = button(21, caption);
        form("Publisher", &controls, 4);
    }
    std::fs::write(
        root.join("screen.txt"),
        captures.trim_end().to_owned() + "\n",
    )
    .unwrap();
}
