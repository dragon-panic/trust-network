//! The ordinary spec host has no worker. The distribution check runs this
//! feature again with the signed Resources and Notes applications.
use super::{World, binary, simulate};
use anyhow::{Context, Result, ensure};
use cucumber::{then, when};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdout, Command, Stdio},
};

const PAUSE: &str = "Pause before app handoff";
const LETTER: &str = "Friday at six";

#[when("Jo opens Permissions without selecting an application")]
fn unscoped(w: &mut World) -> Result<()> {
    simulate(w, "enter\nenter\ninspect\nnext\nenter\nquit\n")
}

#[then("Jo cannot arm a handoff pause for every application at once")]
fn scoped(w: &mut World) {
    assert!(w.simulation.contains("Inspect · Permissions"));
    assert!(!w.simulation.contains(PAUSE));
}

#[then("with Resources and Notes installed Jo can stop the handoff before the editor starts")]
fn refuse(w: &mut World) -> Result<()> {
    if std::env::var("TN_PHOTO_TRIAL").as_deref() == Ok("1") {
        exercise(w, false)?;
    }
    Ok(())
}

#[then("continuing the handoff still leaves reading the Friday note subject to approval")]
fn continue_once(w: &mut World) -> Result<()> {
    if std::env::var("TN_PHOTO_TRIAL").as_deref() == Ok("1") {
        exercise(w, true)?;
    }
    Ok(())
}

struct Window {
    child: Child,
    output: BufReader<ChildStdout>,
    view: Value,
}

impl Drop for Window {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Window {
    fn read(&mut self) -> Result<()> {
        let mut line = String::new();
        self.output.read_line(&mut line)?;
        self.view = serde_json::from_str(&line).context("missing desktop frame")?;
        ensure!(!line.contains("Worker lost"));
        Ok(())
    }

    fn send(&mut self, action: &str, id: Option<u64>) -> Result<()> {
        let answer = json!({"ticket": self.view["ticket"], "action": action, "id": id});
        writeln!(self.child.stdin.as_mut().unwrap(), "{answer}")?;
        if action == "quit" {
            ensure!(self.child.wait()?.success());
        } else {
            self.read()?;
            if action != "allow" || self.view["title"] != "Notes" {
                ensure!(
                    !self.view.to_string().contains(LETTER),
                    "early text disclosure"
                );
            }
        }
        Ok(())
    }

    fn inspect(&mut self, label: &str) -> Result<()> {
        let panel = &self.view["inspector"];
        let id = ["tabs", "tools"]
            .into_iter()
            .flat_map(|list| panel[list].as_array().into_iter().flatten())
            .find(|button| button["label"] == label)
            .and_then(|button| button["id"].as_u64())
            .with_context(|| format!("missing inspector control {label}"))?;
        self.send("inspect-choose", Some(id))
    }

    fn workers(&self) -> Result<Vec<u32>> {
        let pid = self.child.id();
        let list = fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"))?;
        Ok(list
            .split_whitespace()
            .map(str::parse)
            .collect::<Result<_, _>>()?)
    }
}

fn exercise(w: &World, allow: bool) -> Result<()> {
    let report = w
        .temp
        .0
        .join(if allow { "allowed.json" } else { "denied.json" });
    let mut child = Command::new(binary("tn-app"))
        .current_dir(&w.temp.0)
        .env_clear()
        .args([
            "--demo",
            "--library",
            "--home",
            "sidebar",
            "--view-stream",
            "--packages",
        ])
        .arg(crate::programs().join("packages"))
        .arg("--activity-report")
        .arg(&report)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let output = BufReader::new(child.stdout.take().unwrap());
    let mut app = Window {
        child,
        output,
        view: Value::Null,
    };
    app.read()?;
    app.send("activate", Some(5))?; // Sidebar → Resources
    ensure!(app.view["title"] == "Resources");
    let caller = app.view["instance"].clone();
    app.send("activate", Some(1))?; // List my notes
    ensure!(app.view["kind"] == "review");
    app.send("allow", None)?;
    ensure!(app.view["controls"].to_string().contains("Edit text 1 r1"));
    app.send("inspect", None)?;
    for button in ["Permissions", PAUSE, "Close"] {
        app.inspect(button)?;
    }
    let before = app.workers()?;
    ensure!(before.len() == 2, "expected Home and Resources workers");
    app.send("activate", Some(2))?;
    ensure!(app.view["kind"] == "review" && app.view["title"] == "Before privileged work");
    ensure!(app.view["rows"].to_string().contains("App handoff"));
    ensure!(app.workers()? == before);
    if allow {
        app.send("allow", None)?;
        ensure!(
            app.view["title"]
                .as_str()
                .is_some_and(|s| s.starts_with("Open with"))
        );
        ensure!(app.workers()? == before);
        let notes = app.view["rows"]
            .as_array()
            .unwrap()
            .iter()
            .position(|r| {
                r.as_str()
                    .is_some_and(|s| s.starts_with("Just once  Notes "))
            })
            .context("no Notes handler")?;
        app.send("choose", Some(notes as u64))?;
        ensure!(app.view["title"] == "Notes" && app.view["instance"] != caller);
        ensure!(app.workers()?.len() == before.len() + 1);
        app.send("activate", Some(8))?; // Read original
        ensure!(app.view["kind"] == "review" && app.view["title"] == "Host approval");
        app.send("allow", None)?;
        ensure!(app.view["controls"].to_string().contains(LETTER));
    } else {
        app.send("deny", None)?;
        ensure!(app.view["title"] == "Resources" && app.view["instance"] == caller);
        ensure!(app.view["controls"].to_string().contains("Edit text 1 r1"));
        ensure!(app.workers()? == before);
    }
    app.send("quit", None)?;
    let text = fs::read_to_string(report)?;
    ensure!(!text.contains(LETTER));
    let report: Value = serde_json::from_str(&text)?;
    ensure!(report["gaps"] == 0 && report["truncated"] == 0);
    let events = report["events"].as_array().unwrap();
    let recipient = json!({"Guest":"Notes"});
    assert_eq!(events.iter().any(|e| e["guest"] == "Notes"), allow);
    assert_eq!(
        events
            .iter()
            .filter(|e| e["recipient"] == recipient && e["detail"]["Access"]["category"] == "Text")
            .count(),
        usize::from(allow)
    );
    Ok(())
}

#[then("a saved sidebar keeps its other pins and replaces retired tools once across restarts")]
fn upgrade(w: &mut World) -> Result<()> {
    if std::env::var("TN_PHOTO_TRIAL").as_deref() != Ok("1") {
        return Ok(());
    }
    use local_storage::Installation;
    use trust_network::{Address, Id};
    let profile = w.temp.0.join("profile");
    let space = Installation::open(&profile.join("work"))?.local_scope("desktop/sidebar-v1")?;
    let notes: Value =
        serde_json::from_slice(include_bytes!("../../../applications/fixtures/notes.json"))?;
    let pin = |app: &str, subject: Id, sequence: u64, release: &str, digest: Address| {
        json!({"Installed":{"app":app,"subject":subject,"sequence":sequence,
            "release":release,"digest":digest,"publisher":notes["publisher"],"network":notes["network"]}})
    };
    let editor = pin(
        "Notes",
        serde_json::from_value(notes["subject"].clone())?,
        3,
        "1.2.0",
        Address::of(include_bytes!("../../../applications/fixtures/notes.tnapp")),
    );
    let packages = pin(
        "Applications",
        "ebde4c78-b059-5ba7-a55d-a35db975fff4".parse()?,
        2,
        "1.1.0",
        "7e81081dffe4af36419053ce16a2bc4b1e13ae03b3c2fd54eb3f9206c726aaa7".parse()?,
    );
    let network = pin(
        "NetworkManager",
        "81a6e5b3-e775-53d1-836d-0ad411be0eb5".parse()?,
        1,
        "1.0.0",
        "7d79b506ab0089dabd3e2e34ad02136ac989745a30beed22ab25662a569f226d".parse()?,
    );
    for mask in 0u8..8 {
        let mut order = vec![json!("Applications")];
        if mask & 1 != 0 {
            order.push(packages.clone());
        }
        order.push(editor.clone());
        if mask & 2 != 0 {
            order.push(network.clone());
        }
        order.push(json!("Permissions"));
        if mask & 4 != 0 {
            order.push(json!("Observer"));
        }
        space.save("order", &order)?;
        let mut expected = vec!["Applications", "Notes", "Permissions"];
        if mask != 0 {
            expected.insert(mask.trailing_zeros() as usize + 1, "System Manager");
        }
        for _ in 0..2 {
            let mut child = Command::new(binary("tn-app"))
                .current_dir(&w.temp.0)
                .env_clear()
                .args(["--profile", "profile", "--home", "sidebar", "--view-stream"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?;
            let output = BufReader::new(child.stdout.take().unwrap());
            let mut app = Window {
                child,
                output,
                view: Value::Null,
            };
            app.read()?;
            let labels: Vec<_> = app.view["controls"]
                .as_array()
                .context("missing sidebar")?
                .iter()
                .filter(|c| c["Button"][0] != 0)
                .map(|c| c["Button"][1].as_str().unwrap())
                .collect();
            assert_eq!(labels, expected, "sidebar mask {mask}");
            app.send("quit", None)?;
        }
    }
    Ok(())
}
