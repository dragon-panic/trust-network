use super::{
    World,
    personal_network::launch,
    tn::{denied, start, tn, with_decisions},
};
use anyhow::{Result, ensure};
use cucumber::{then, when};
use std::{fs, path::Path};
use trust_network::resources::{Content, Stored};
#[derive(Default)]
pub(super) struct Case {
    host: Option<super::personal_network::Node>,
    item: String,
    collection: String,
}
const INNER: &str = "orchard/private-link/1";
const VALUE: &str = "apricot-trial-9487";
#[when("she stores an encrypted orchard entry in a local private collection")]
fn write(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let view = tn(root, &["private", "create", "harvest", "--cache"])?;
    w.private.collection = view["collection"].as_str().unwrap().into();
    fs::write(root.join("entry"), VALUE)?;
    let entry = tn(
        root,
        &["private", "put", "harvest", "entry", "--schema", INNER],
    )?;
    w.private.item = entry["item"].as_str().unwrap().into();
    assert_eq!(entry["revision"], 1);
    Ok(())
}
fn opaque(path: &Path) -> Result<()> {
    if path.is_dir() {
        for e in fs::read_dir(path)? {
            opaque(&e?.path())?
        }
    } else if path.is_file() {
        let raw = fs::read(path)?;
        for text in [VALUE, INNER, "harvest"] {
            for bytes in [
                text.as_bytes().to_vec(),
                serde_json::to_vec(text.as_bytes())?,
            ] {
                ensure!(
                    !raw.windows(bytes.len()).any(|s| s == bytes),
                    "private field in {path:?}"
                );
            }
        }
    }
    Ok(())
}
#[then("the provider sees a neutral signed revision and no private text or links")]
fn inspect(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let item = format!("{}/{}", w.private.collection, w.private.item);
    let result = tn(root, &["describe", "item", &item])?;
    let s: Stored = serde_json::from_value(result["evidence"].clone())?;
    assert_eq!(s.record.body.schema, "tn/private/1");
    assert!(matches!(s.record.body.content, Content::Value(_)));
    assert_eq!(s.record.body.content.links().count(), 0);
    opaque(&root.join("client/operator"))?;
    opaque(&root.join("client/audit.jsonl"))?;
    opaque(&root.join("operator-console"))?;
    Ok(())
}
#[then("only the approved private reader reopens the entry after restarting the agent")]
fn read(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let get = [
        "private",
        "get",
        "harvest",
        &w.private.item,
        "--schema",
        INNER,
    ];
    w.agent = None;
    w.agent = Some(with_decisions(root, "no\n")?);
    denied(root, &get)?;
    w.agent = None;
    w.agent = Some(start(root)?);
    assert_eq!(tn(root, &get)?["value"], VALUE);
    denied(
        root,
        &[
            "private",
            "get",
            "harvest",
            &w.private.item,
            "--schema",
            "other/1",
        ],
    )?;
    tn(
        root,
        &[
            "private",
            "remove",
            "harvest",
            &w.private.item,
            "--expected",
            "1",
        ],
    )?;
    denied(root, &get)?;
    denied(
        root,
        &[
            "private",
            "get",
            "harvest",
            &w.private.item,
            "--schema",
            INNER,
            "--offline",
        ],
    )?;
    Ok(())
}
#[when("she takes the provider offline and queues a replacement")]
fn offline(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    tn(root, &["stop"])?;
    ensure!(w.personal.node.take().unwrap().0.wait()?.success());
    fs::write(root.join("entry"), "first owner")?;
    let result = tn(
        root,
        &[
            "private",
            "put",
            "harvest",
            "entry",
            "--schema",
            INNER,
            "--item",
            &w.private.item,
            "--expected",
            "1",
            "--offline",
        ],
    )?;
    assert_eq!(result["pending"], true);
    Ok(())
}
#[then("the cached answer shows its age and pending work")]
fn cache(w: &mut World) -> Result<()> {
    let v = tn(
        &w.temp.0,
        &[
            "private",
            "get",
            "harvest",
            &w.private.item,
            "--schema",
            INNER,
            "--offline",
        ],
    )?;
    assert_eq!(v["value"], VALUE);
    assert_eq!(v["revision"], 1);
    assert_eq!(v["cached"], true);
    assert_eq!(v["pending"], true);
    Ok(())
}
#[then("a competing accepted edit blocks the pending write even after restart")]
fn conflict(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    w.personal.node = Some(launch(root, "")?);
    fs::write(root.join("entry"), "second owner")?;
    let competing = tn(
        root,
        &[
            "private",
            "prepare",
            "harvest",
            "entry",
            "--schema",
            INNER,
            "--item",
            &w.private.item,
            "--expected",
            "1",
        ],
    )?;
    fs::write(root.join("edit.json"), serde_json::to_vec(&competing)?)?;
    tn(root, &["private", "submit", "harvest", "edit.json"])?;
    tn(root, &["private", "submit", "harvest", "edit.json"])?;
    for _ in 0..2 {
        denied(root, &["private", "sync", "harvest"])?;
        w.agent = None;
        w.agent = Some(start(root)?);
    }
    tn(root, &["private", "discard", "harvest", &w.private.item])?;
    tn(root, &["private", "sync", "harvest"])?;
    assert_eq!(
        tn(
            root,
            &[
                "private",
                "get",
                "harvest",
                &w.private.item,
                "--schema",
                INNER
            ]
        )?["revision"],
        2
    );
    Ok(())
}

#[when("she publishes just her service and application preferences in a private collection")]
fn publish(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let status = tn(root, &["status"])?;
    tn(
        root,
        &[
            "service",
            "add",
            "desk",
            status["storage"].as_str().unwrap(),
            "--profile",
            "ids/1",
        ],
    )?;
    tn(root, &["service", "default", "desk", "--profile", "ids/1"])?;
    tn(root, &["app", "remember", "calendar"])?;
    tn(
        root,
        &["app", "default", "calendar", "--schema", "events/1"],
    )?;
    tn(root, &["private", "create", "settings"])?;
    let saved = tn(
        root,
        &[
            "private",
            "publish",
            "settings",
            "--include",
            "services,apps",
        ],
    )?;
    w.private.item = saved["item"].as_str().unwrap().into();
    tn(root, &["app", "forget", "calendar"])?;
    tn(root, &["service", "remove", "desk"])?;
    Ok(())
}
#[then("she can preview each change and restore it without changing agent permissions")]
fn prefs(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let before = tn(root, &["app", "list"])?;
    let preview = tn(root, &["private", "import", "settings", &w.private.item])?;
    assert_eq!(
        preview["changes"]["app_defaults"]["after"]["events/1"],
        "calendar"
    );
    assert_eq!(preview["applications"][0]["installed"], false);
    assert_eq!(
        tn(root, &["context", "show"])?["preferences"]["apps"],
        serde_json::json!([])
    );
    denied(
        root,
        &[
            "private",
            "import",
            "settings",
            &w.private.item,
            "--apply",
            "wrong",
        ],
    )?;
    tn(
        root,
        &[
            "private",
            "import",
            "settings",
            &w.private.item,
            "--apply",
            preview["review"].as_str().unwrap(),
        ],
    )?;
    let current = tn(root, &["context", "show"])?;
    assert_eq!(current["preferences"]["service_defaults"]["ids/1"], "desk");
    assert_eq!(current["preferences"]["apps"][0], "calendar");
    assert_eq!(before, tn(root, &["app", "list"])?);
    Ok(())
}
#[then("a different persona cannot apply the same choices")]
fn isolate(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    tn(root, &["persona", "create", "nightingale"])?;
    tn(
        root,
        &["persona", "use", "nightingale", "--network", "home"],
    )?;
    denied(root, &["private", "import", "settings", &w.private.item])?;
    assert_eq!(
        tn(root, &["context", "show"])?["preferences"]["apps"],
        serde_json::json!([])
    );
    Ok(())
}

#[when("she exports a final checkpoint to a separately enrolled storage operator")]
fn stage(w: &mut World) -> Result<()> {
    use std::{
        io::{BufRead, BufReader},
        process::{Command, Stdio},
    };
    let root = &w.temp.0;
    tn(root, &["stop"])?;
    ensure!(w.personal.node.take().unwrap().0.wait()?.success());
    w.personal.node = Some(launch(root, &"yes\n".repeat(12))?);
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(root, fs::Permissions::from_mode(0o700))?;
    let mut node = super::personal_network::Node(
        Command::new(super::binary("tn-node"))
            .current_dir(root)
            .args([
                "--home",
                "second",
                "host",
                "--network",
                "client/networks/home",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut ready = String::new();
    BufReader::new(node.0.stdout.take().unwrap()).read_line(&mut ready)?;
    let info: serde_json::Value = serde_json::from_str(&ready)?;
    let id = info["storage"].as_str().unwrap();
    ensure!(tn(root, &["status"])?["storage"] != id);
    tn(root, &["service", "add", "barn", id, "--profile", "ids/1"])?;
    w.private.host = Some(node);
    let export = tn(
        root,
        &["private", "move", "harvest", "barn", "--export", "package"],
    )?;
    assert_eq!(export["cutoff"], 1);
    denied(
        root,
        &["private", "move", "harvest", "barn", "--handoff", "package"],
    )?;
    opaque(&root.join("package"))?;
    Ok(())
}

#[then("the replacement and directory verify the same signed cutoff before switching")]
fn handoff(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let command = std::process::Command::new(super::binary("tn-node"))
        .current_dir(root)
        .args(["--home", "second", "import", "package"])
        .output()?;
    ensure!(
        command.status.success(),
        "import failed: {}",
        String::from_utf8_lossy(&command.stderr)
    );
    let handoff: trust_network::resources::transfer::Handoff =
        serde_json::from_slice(&command.stdout)?;
    assert_eq!(handoff.import.body.verified_revision, 1);
    fs::write(root.join("handoff"), command.stdout)?;
    let switched = tn(
        root,
        &["private", "move", "harvest", "barn", "--handoff", "handoff"],
    )?;
    assert_eq!(switched["provider"], handoff.import.issuer.id.to_string());
    Ok(())
}

#[then("Mira opens the original encrypted revision without disclosing its fields to either host")]
fn migrated(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let data = tn(
        root,
        &[
            "private",
            "get",
            "harvest",
            &w.private.item,
            "--schema",
            INNER,
        ],
    )?;
    assert_eq!(data["value"], VALUE);
    assert_eq!(data["revision"], 1);
    tn(root, &["private", "rotate", "harvest"])?;
    let entry = tn(
        root,
        &[
            "private",
            "put",
            "harvest",
            "entry",
            "--schema",
            INNER,
            "--item",
            &w.private.item,
            "--expected",
            "1",
        ],
    )?;
    assert_eq!(entry["revision"], 2);
    opaque(&root.join("client/operator"))?;
    opaque(&root.join("second"))
}
