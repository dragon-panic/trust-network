//! Exercise the installed participant and operator commands with disposable homes.
use super::{
    World,
    tn::{client, denied, start, text_client, tn},
};
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::fs::MetadataExt,
    path::Path,
    process::{Child, Stdio},
};
use trust_network::{
    Address, Authority, Credential,
    resources::{Collection, Stored},
};

#[derive(Default)]
pub(super) struct Case {
    pub(super) node: Option<Node>,
    pins: Value,
    identity: Value,
    note: Value,
}

pub(super) struct Node(pub(super) Child);
impl Drop for Node {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
pub(super) fn launch(root: &Path, decisions: &str) -> Result<Node> {
    launch_with(root, decisions, &[])
}
pub(super) fn launch_with(root: &Path, decisions: &str, args: &[&str]) -> Result<Node> {
    Ok(node_console(root, decisions, args)?.0)
}
pub(super) fn node_console(
    root: &Path,
    decisions: &str,
    args: &[&str],
) -> Result<(Node, std::process::ChildStdin)> {
    let mut node = Node(
        client(root)
            .args(["start", "--console-stdin"])
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(root.join("operator-console"))?)
            .spawn()?,
    );
    let mut console = node.0.stdin.take().unwrap();
    console.write_all(decisions.as_bytes())?;
    let mut ready = String::new();
    BufReader::new(node.0.stdout.take().unwrap()).read_line(&mut ready)?;
    ensure!(
        ready.contains("ready"),
        "node failed: {}",
        fs::read_to_string(root.join("operator-console"))?
    );
    Ok((node, console))
}
fn init(root: &Path) -> Result<Value> {
    let mut cmd = client(root)
        .args(["init", "--network", "home", "--console-stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    cmd.stdin
        .take()
        .unwrap()
        .write_all(b"test fixture\ntest fixture\n")?;
    let out = cmd.wait_with_output()?;
    ensure!(out.status.success(), "init failed");
    Ok(serde_json::from_slice(&out.stdout)?)
}
#[given("Mira initializes home without an external operator")]
fn initialize(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    w.personal.pins = init(root)?;
    assert_eq!(tn(root, &["network", "list"])?, json!(["home"]));
    assert_eq!(tn(root, &["status"])?["status"], "stopped");
    for role in ["network", "ids"] {
        let dir = root.join("client/operator").join(role);
        assert_eq!(fs::metadata(&dir)?.mode() & 0o777, 0o700);
        assert_eq!(fs::metadata(dir.join("wallet.json"))?.mode() & 0o777, 0o600);
        assert!(!dir.join("wallets").exists());
    }
    Ok(())
}

fn text(root: &Path, args: &[&str]) -> Result<String> {
    let out = text_client(root).args(args).output()?;
    ensure!(
        out.status.success(),
        "tn {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(String::from_utf8(out.stdout)?)
}

fn check_pin(output: &str, pin: Credential) {
    assert!(output.contains(&pin.id.to_string()), "{output}");
    assert!(
        output.contains(&Address::of(&pin.key).to_string()),
        "{output}"
    );
    assert!(!output.contains(&json!(pin.id).to_string()));
    assert!(!output.contains(&json!(pin.key).to_string()));
}

#[then("setup and status display the network and storage IDs and key fingerprints")]
fn display_network(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let authority: Authority = serde_json::from_value(w.personal.pins["network"].clone())?;
    let ids: Credential = serde_json::from_value(w.personal.pins["ids"].clone())?;
    let init = text(root, &["init", "--network", "home"])?;
    let status = text(root, &["status"])?;
    assert!(status.contains("stopped"));
    for output in [init, status] {
        assert!(
            output.contains("home") && output.contains("Network ID") && output.contains("IDS ID")
        );
        assert!(output.contains(&authority.endpoint.locator()?));
        check_pin(&output, authority.issuer);
        check_pin(&output, ids);
    }
    Ok(())
}

#[then("the displayed persona and service pins match their JSON credentials")]
fn display_participant(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let persona: Credential = serde_json::from_value(tn(root, &["persona", "show", "personal"])?)?;
    let ids: Credential = serde_json::from_value(w.personal.pins["ids"].clone())?;
    let network: Credential = serde_json::from_value(w.personal.pins["network"]["issuer"].clone())?;
    for args in [["persona", "show", "personal"], ["key", "list", "personal"]] {
        check_pin(&text(root, &args)?, persona);
    }
    check_pin(&text(root, ENROLL)?, network);
    let add = text(
        root,
        &[
            "service",
            "add",
            "desk",
            &ids.id.to_string(),
            "--profile",
            "ids/2",
        ],
    )?;
    for output in [
        add,
        text(root, &["service", "list"])?,
        text(root, &["service", "show", "desk"])?,
        text(root, &["context", "show"])?,
    ] {
        assert!(output.contains("desk"));
        check_pin(&output, ids);
    }
    check_pin(&text(root, &["stop"])?, ids);
    Ok(())
}

const ENROLL: &[&str] = &["network", "enroll", "personal", "--network", "home"];
const CREATE: &[&str] = &[
    "collection",
    "create",
    "notes",
    "--schema",
    "personal/note/1",
];
fn address() -> String {
    format!("notes/{}", Address::of(b"Friday"))
}

#[when("she starts the node before unlocking the agent and enrolls personal")]
fn enroll(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    w.personal.node = Some(launch(root, &"yes\n".repeat(16))?);
    assert_eq!(tn(root, &["status"])?["status"], "ready");
    w.agent = Some(start(root)?);
    assert_eq!(tn(root, &["persona", "list"])?, json!([]));
    tn(root, &["persona", "create", "personal"])?;
    tn(root, ENROLL)?;
    tn(root, ENROLL)?;
    assert!(fs::read_to_string(root.join("console"))?.contains("recovery"));
    denied(root, &["whoami"])?;
    tn(root, &["persona", "use", "personal", "--network", "home"])?;
    w.personal.identity = tn(root, &["whoami"])?;
    assert_eq!(w.personal.identity["context"], "personal@home");
    Ok(())
}

#[when("she creates notes and signs the Friday note")]
fn publish(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    assert_eq!(tn(root, CREATE)?, tn(root, CREATE)?);
    let entries = tn(root, &["collections"])?;
    assert_eq!(entries["collections"].as_array().unwrap().len(), 2);
    fs::write(root.join("friday.txt"), "Meet at the orchard")?;
    tn(
        root,
        &[
            "put",
            &address(),
            "friday.txt",
            "--schema",
            "personal/note/1",
            "--expected",
            "0",
        ],
    )?;
    w.personal.note = tn(root, &["describe", "item", &address()])?;
    Ok(())
}
#[when("she stops the network and restarts both consoles")]
fn restart(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    tn(root, &["stop"])?;
    assert!(w.personal.node.take().unwrap().0.wait()?.success());
    denied(root, &["get", &address()])?;
    tn(root, &["agent", "lock"])?;
    w.agent = None;
    w.personal.node = Some(launch(root, "")?);
    w.agent = Some(start(root)?);
    Ok(())
}
#[then("the original network, credential, note and acceptance receipt verify")]
fn reopen(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    assert_eq!(w.personal.identity, tn(root, &["whoami"])?);
    assert_eq!(
        tn(root, &["get", &address()])?["value"],
        "Meet at the orchard"
    );
    assert_eq!(
        w.personal.note,
        tn(root, &["describe", "item", &address()])?
    );
    let stored: Stored = serde_json::from_value(w.personal.note["evidence"].clone())?;
    let network: Authority = serde_json::from_value(w.personal.pins["network"].clone())?;
    let ids: Credential = serde_json::from_value(w.personal.pins["ids"].clone())?;
    assert_ne!(ids, network.issuer);
    let subject = w.personal.identity["identity"].as_str().unwrap().parse()?;
    let item = Collection::named(subject, "notes").item(Address::of(b"Friday"));
    assert_eq!(
        stored
            .verify(network.issuer, ids, item, "personal/note/1")?
            .revision,
        1
    );
    Ok(())
}
#[when("she retries an interrupted setup and attempts a second start")]
fn retry(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let vault = fs::read(root.join("client/vault.json"))?;
    fs::remove_file(root.join("client/networks/home"))?;
    let stage = root.join("client/.operator-init");
    fs::rename(root.join("client/operator"), &stage)?;
    let original = stage.join("network/wallet.json");
    fs::hard_link(&original, stage.join("network/.interrupted.pending"))?;
    assert_eq!(init(root)?, w.personal.pins);
    assert_eq!(vault, fs::read(root.join("client/vault.json"))?);
    w.personal.node = Some(launch(root, "")?);
    let second = client(root).args(["start", "--console-stdin"]).output()?;
    ensure!(
        !second.status.success()
            && String::from_utf8_lossy(&second.stderr).contains("already running"),
        "second start did not encounter lock"
    );
    Ok(())
}
#[then("only one node answers with the original pins and another alias cannot replace it")]
fn pins(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let status = tn(root, &["status"])?;
    for k in ["network", "ids"] {
        assert_eq!(status[k], w.personal.pins[k]);
    }
    assert_eq!(status["status"], "ready");
    tn(root, &["stop"])?;
    w.personal.node.take().unwrap().0.wait()?;
    denied(root, &["init", "--network", "family", "--console-stdin"])?;
    assert_eq!(init(root)?, w.personal.pins);
    let ids = root.join("client/operator/ids/wallet.json");
    let original = fs::read(&ids)?;
    fs::copy(root.join("client/operator/network/wallet.json"), &ids)?;
    let out = client(root)
        .args(["init", "--network", "home", "--console-stdin"])
        .output()?;
    ensure!(
        !out.status.success()
            && String::from_utf8_lossy(&out.stderr).contains("wallet does not match attachment"),
        "operator failed to check service key"
    );
    fs::write(ids, original)?;
    assert_eq!(init(root)?, w.personal.pins);
    Ok(())
}
#[when("the operator declines registration then accepts it but declines notes")]
fn refuse(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    w.personal.node = Some(launch(root, "no\nyes\nno\n")?);
    w.agent = Some(start(root)?);
    tn(root, &["persona", "create", "personal"])?;
    for args in [ENROLL, CREATE] {
        let out = client(root).args(args).output()?;
        ensure!(
            !out.status.success()
                && String::from_utf8_lossy(&out.stderr).contains("operator declined"),
            "unexpected outcome: {:?}",
            out
        );
        if args == ENROLL {
            tn(root, ENROLL)?;
            tn(root, &["persona", "use", "personal", "--network", "home"])?;
        }
    }
    Ok(())
}
#[then("personal can open a circuit but has no notes assignment")]
fn limited(w: &mut World) -> Result<()> {
    let entries = tn(&w.temp.0, &["collections"])?;
    let rows = entries["collections"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["status"], "descriptors");
    Ok(())
}

use super::resource_operators::{FIRST, Operators, SECOND};
use trust_network::{Descriptor, Wallet};

fn advertise(ops: &Operators, host: &str, route: &Path) -> Result<()> {
    let lab = service_host::Network::open(&ops.root.join(host))?;
    let owner = lab.wallet("ids")?;
    let ids = ops.locator(FIRST).ids;
    let data = identity::IdentityData::at(
        &ops.root.join(FIRST).join("providers"),
        ids,
        ops.network.credential(),
    );
    if data.find(owner.id(), "ids/2")?.is_none() {
        let descriptor = Descriptor {
            profile: "ids/2".into(),
            description: "Identity storage".into(),
        };
        let provider = service_host::Network::open(&ops.root.join(FIRST))?.wallet("ids")?;
        data.publish(
            &provider,
            descriptor.submission(&owner, ids.id, 1, 0)?,
            |q| ops.authority.lookup(q),
        )?;
    }
    service_host::directory_host::advertise(lab.authority()?, &owner, "ids/2", route)?;
    Ok(())
}

fn remember(root: &Path, ops: &Operators, host: &str) -> Result<()> {
    let locator = ops.locator(host);
    advertise(ops, host, Path::new(&locator.access_point))?;
    let guid = locator.ids.id.to_string();
    denied(
        root,
        &["service", "add", "storage", &guid, "--profile", "archive/1"],
    )?;
    tn(
        root,
        &[
            "service",
            "add",
            "storage",
            &guid,
            "--profile",
            "ids/2",
            "--pin-descriptor",
        ],
    )?;
    tn(
        root,
        &["service", "default", "storage", "--profile", "ids/2"],
    )?;
    Ok(())
}

#[when("three contexts reuse a service name and a signing key rotates")]
fn favorites(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let first = w.operators.as_ref().unwrap();
    let second = w.second_network.as_ref().unwrap();
    w.personal.identity = tn(root, &["program", "list"])?;
    for (ctx, ops, host, app) in [
        ("mira@village", first, FIRST, "tn"),
        ("nightingale@village", first, SECOND, "publisher"),
        ("mira@library", second, FIRST, "reader"),
    ] {
        tn(root, &["context", "use", ctx])?;
        remember(root, ops, host)?;
        tn(root, &["program", "remember", app])?;
        tn(
            root,
            &["program", "default", app, "--schema", "personal/note/1"],
        )?;
    }
    tn(root, &["key", "rotate", "--to", "winter"])?;
    Ok(())
}
#[then("open browsers keep their own defaults and preferences export carries no device approval")]
fn scoped(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let first = w.operators.as_ref().unwrap();
    let second = w.second_network.as_ref().unwrap();
    let mut views = vec![];
    for (ctx, ops, host, app) in [
        ("mira@village", first, FIRST, "tn"),
        ("nightingale@village", first, SECOND, "publisher"),
        ("mira@library", second, FIRST, "reader"),
    ] {
        let mut browser = client(root)
            .args(["--context", ctx, "browse"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut reader = BufReader::new(browser.stdout.take().unwrap());
        writeln!(browser.stdin.as_mut().unwrap(), "context show")?;
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let view: Value = serde_json::from_str(&line)?;
        assert_eq!(view["context"], ctx);
        assert_eq!(view["preferences"]["app_defaults"]["personal/note/1"], app);
        assert_eq!(
            view["preferences"]["services"]["storage"]["credential"],
            json!(ops.locator(host).ids)
        );
        views.push((browser, reader, app));
    }
    denied(root, &["context", "export"])?;
    let export = tn(root, &["context", "export", "--include", "services,apps"])?;
    assert_eq!(export["format"], "tn/preferences/1");
    assert_eq!(
        export["preferences"]["service_defaults"]["ids/2"],
        "storage"
    );
    for forbidden in [
        "program",
        "agent.sock",
        "/work/",
        "-pipe",
        "bindings",
        "bookmarks",
        "nightingale",
        "publisher",
        "catalog",
    ] {
        assert!(!export.to_string().contains(forbidden), "{forbidden}");
    }
    tn(root, &["program", "forget", "reader"])?;
    tn(root, &["service", "remove", "storage"])?;
    assert_eq!(tn(root, &["service", "list"])?, json!({}));
    assert_eq!(w.personal.identity, tn(root, &["program", "list"])?);
    for (mut browser, mut reader, app) in views {
        writeln!(browser.stdin.take().unwrap(), "context show\nquit")?;
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let view: Value = serde_json::from_str(&line)?;
        assert!(browser.wait()?.success());
        let prefs = &view["preferences"];
        if app == "reader" {
            assert_eq!(prefs["app_defaults"], json!({}));
            assert_eq!(prefs["service_defaults"], json!({}));
        } else {
            assert_eq!(prefs["app_defaults"]["personal/note/1"], app);
        }
    }
    Ok(())
}

const PREVIEW: &[&str] = &[
    "service",
    "preview",
    "household",
    "--schema",
    "calendar/event/1",
];
#[when("Mira previews a preferred service with a missing program and the signed route changes")]
fn preview(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let ops = w.operators.as_ref().unwrap();
    remember(root, ops, FIRST)?;
    tn(root, &["program", "remember", "absent"])?;
    tn(
        root,
        &[
            "program",
            "default",
            "absent",
            "--schema",
            "calendar/event/1",
        ],
    )?;
    tn(root, &["collections"])?;
    let result = tn(root, PREVIEW)?;
    assert_eq!(result["executed"], false);
    assert_eq!(result["application"]["installed"], false);
    assert_eq!(result["persona"], "mira");
    assert_eq!(result["cost"], "unmetered");
    assert!(result["requires"].is_array());
    denied(
        root,
        &[
            "service",
            "preview",
            "studio",
            "--schema",
            "calendar/event/1",
            "--execute",
        ],
    )?;
    let moved = ops.root.join("new-endpoint");
    std::os::unix::fs::symlink(&ops.locator(FIRST).access_point, &moved)?;
    advertise(ops, FIRST, &moved)?;
    assert_eq!(
        tn(root, &["service", "show", "storage", "--refresh"])?["endpoint"],
        json!(moved)
    );
    Ok(())
}
#[then("dispatch follows the verified local assignment even after a conflicting foreign claim")]
fn conflict(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let ops = w.operators.as_mut().unwrap();
    let mut execute = PREVIEW.to_owned();
    execute.push("--execute");
    denied(root, &execute)?;
    tn(root, &["program", "forget", "absent"])?;
    assert_eq!(tn(root, &execute)?["executed"], true);
    ops.stop(FIRST)?;
    denied(root, &["service", "show", "storage", "--refresh"])?;
    assert_eq!(
        tn(root, &["context", "show"])?["last_check"]["storage"],
        "unavailable"
    );
    assert_eq!(
        tn(root, &["context", "show"])?["preferences"]["service_defaults"]["ids/2"],
        "storage"
    );
    denied(root, &execute)?;
    ops.start(FIRST)?;
    let peer = Wallet::new()?;
    let credential = Wallet::for_id(ops.locator(FIRST).ids.id)?.credential();
    ops.directory.recognize(
        &ops.network,
        peer.credential(),
        peer.sign(directory::Recognition::Key {
            credential,
            revision: 1,
        })?,
    )?;
    assert_eq!(tn(root, &execute)?["executed"], true);
    Ok(())
}

fn subject(w: &World, args: &[&str]) -> Result<Value> {
    let output = std::process::Command::new(super::binary("tn-node"))
        .arg("--home")
        .arg(w.temp.0.join("client/operator"))
        .arg("subject")
        .arg(w.personal.identity["identity"].as_str().unwrap())
        .args(args)
        .output()?;
    ensure!(
        output.status.success(),
        "tn-node subject {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(serde_json::from_slice(&output.stdout)?)
}

#[when("the operator suspends personal and restarts the node")]
fn suspend(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    assert_eq!(subject(w, &[])?["revision"], 0);
    let change = subject(w, &["suspend", "1"])?;
    assert_eq!(change["status"], "Suspended");
    assert_eq!(change["revision"], 1);
    let receipt: trust_network::Signed<trust_network::resolution::SubjectStatus> =
        serde_json::from_value(change["receipt"].clone())?;
    let network: Authority = serde_json::from_value(w.personal.pins["network"].clone())?;
    receipt.verify(network.issuer)?;
    denied(root, &["get", &address()])?;
    tn(root, &["stop"])?;
    assert!(w.personal.node.take().unwrap().0.wait()?.success());
    w.personal.node = Some(launch(root, "yes\nyes\nyes\n")?);
    Ok(())
}

#[then("personal cannot reopen Friday until the operator explicitly reinstates it")]
fn reinstate(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    denied(root, ENROLL)?;
    denied(root, &["get", &address()])?;
    assert_eq!(subject(w, &[])?["status"], "Suspended");
    let approved = subject(w, &["reinstate", "2"])?;
    assert_eq!(approved["status"], "Active");
    let retry = subject(w, &["suspend", "1"])?;
    assert_eq!(retry["receipt"]["body"]["status"], "Suspended");
    assert_eq!(retry["status"], "Active");
    assert_eq!(retry["revision"], 2);
    Ok(())
}

mod workshop;
