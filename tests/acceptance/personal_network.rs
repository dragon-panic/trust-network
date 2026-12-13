//! Exercise the installed participant and operator commands with disposable homes.
use super::{
    World,
    tn::{client, denied, start, tn},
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
    node: Option<Node>,
    pins: Value,
    identity: Value,
    note: Value,
}

struct Node(Child);
impl Drop for Node {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn launch(root: &Path, decisions: &str) -> Result<Node> {
    let mut node = Node(
        client(root)
            .args(["start", "--console-stdin"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(fs::File::create(root.join("operator-console"))?)
            .spawn()?,
    );
    node.0
        .stdin
        .take()
        .unwrap()
        .write_all(decisions.as_bytes())?;
    let mut ready = String::new();
    BufReader::new(node.0.stdout.take().unwrap()).read_line(&mut ready)?;
    ensure!(
        ready.contains("ready"),
        "node failed: {}",
        fs::read_to_string(root.join("operator-console"))?
    );
    Ok(node)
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
    w.personal.node = Some(launch(root, "yes\nyes\nyes\nyes\n")?);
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
