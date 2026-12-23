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
    pub(super) host: Option<super::personal_network::Node>,
    pub(super) reader: Option<super::tn::Agent>,
    pub(super) grantee: String,
    pub(super) grant: String,
    source: String,
    backup: String,
    fingerprint: String,
    pub(super) item: String,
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
            "ids/2",
        ],
    )?;
    tn(root, &["service", "default", "desk", "--profile", "ids/2"])?;
    tn(root, &["program", "remember", "calendar"])?;
    tn(
        root,
        &["program", "default", "calendar", "--schema", "events/1"],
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
    tn(root, &["program", "forget", "calendar"])?;
    tn(root, &["service", "remove", "desk"])?;
    Ok(())
}
#[then("she can preview each change and restore it without changing agent permissions")]
fn prefs(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let before = tn(root, &["program", "list"])?;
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
    assert_eq!(current["preferences"]["service_defaults"]["ids/2"], "desk");
    assert_eq!(current["preferences"]["apps"][0], "calendar");
    assert_eq!(before, tn(root, &["program", "list"])?);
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
    host(w)?;
    let root = &w.temp.0;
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
    let mut import = std::process::Command::new(super::binary("tn-node"));
    import
        .current_dir(root)
        .args(["--home", "second", "import", "package"]);
    let command = import.output()?;
    ensure!(
        command.status.success(),
        "import failed: {}",
        String::from_utf8_lossy(&command.stderr)
    );
    let handoff: trust_network::resources::transfer::Handoff =
        serde_json::from_slice(&command.stdout)?;
    assert_eq!(handoff.import.body.verified_revision, 1);
    let delayed = import.output()?;
    assert!(!delayed.status.success());
    assert!(String::from_utf8_lossy(&delayed.stderr).contains("lookup closed"));
    fs::write(root.join("handoff"), &command.stdout)?;
    let apply = ["private", "move", "harvest", "barn", "--handoff", "handoff"];
    let switched = tn(root, &apply)?;
    assert_eq!(switched["provider"], handoff.import.issuer.id.to_string());
    let recovered = import.output()?;
    ensure!(
        recovered.status.success(),
        "handoff recovery failed: {}",
        String::from_utf8_lossy(&recovered.stderr)
    );
    assert_eq!(recovered.stdout, command.stdout);
    assert_eq!(tn(root, &apply)?, switched);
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

#[when("a second installation attaches and enrolls a separate reader")]
fn reader(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    tn(root, &["stop"])?;
    ensure!(w.personal.node.take().unwrap().0.wait()?.success());
    w.personal.node = Some(launch(root, &"yes\n".repeat(24))?);
    let phone = root.join("phone");
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(&phone)?;
    w.private.reader = Some(start(&phone)?);
    let invitation = tn(root, &["network", "invite", "home"])?;
    tn(
        &phone,
        &[
            "network",
            "join",
            "--name",
            "home",
            "--link",
            invitation["link"].as_str().unwrap(),
            "--fingerprint",
            invitation["fingerprint"].as_str().unwrap(),
        ],
    )?;
    assert_eq!(tn(&phone, &["persona", "list"])?, serde_json::json!([]));
    tn(&phone, &["persona", "create", "reader"])?;
    let registration = tn(
        &phone,
        &["network", "enroll", "reader", "--network", "home"],
    )?;
    w.private.grantee = registration["subject"].as_str().unwrap().into();
    tn(&phone, &["persona", "use", "reader", "--network", "home"])?;
    let owner = tn(root, &["whoami"])?;
    if w.private.collection.is_empty() {
        w.private.collection = tn(root, &["vault", "status", "personal"])?["collection"]
            .as_str()
            .unwrap()
            .into();
    }
    w.private.source = format!(
        "{}/{}",
        owner["identity"].as_str().unwrap(),
        w.private.collection
    );
    denied(&phone, &["watch", &w.private.source, "--once"])
}
#[when("Mira approves a time-limited collection grant to the reader")]
fn grant(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let reader = &w.private.grantee;
    denied(
        root,
        &[
            "private",
            "grant",
            "harvest",
            reader,
            "--access",
            "both",
            "--through",
            "1",
        ],
    )?;
    let grant = tn(
        root,
        &[
            "private",
            "grant",
            "--access",
            "both",
            "harvest",
            reader,
            "--through",
            "2100000000",
        ],
    )?;
    w.private.grant = grant["grant"].as_str().unwrap().into();
    let console = fs::read_to_string(root.join("console"))?;
    for term in [
        reader,
        &w.private.collection,
        "2100000000",
        "List",
        "Subscribe",
    ] {
        ensure!(console.contains(term), "missing confirmation field {term}");
    }
    Ok(())
}
#[then("the reader can follow opaque revisions but cannot sign as Mira or decrypt")]
fn opaque_reader(w: &mut World) -> Result<()> {
    let phone = w.temp.0.join("phone");
    let v = tn(&phone, &["watch", &w.private.source, "--once"])?;
    assert_eq!(v["records"][0]["schema"], "tn/private/1");
    ensure!(!v.to_string().contains(VALUE));
    assert_eq!(tn(&phone, &["private", "list"])?, serde_json::json!([]));
    denied(&phone, &["persona", "use", "personal", "--network", "home"])?;
    denied(
        &phone,
        &["get", &format!("{}/{}", w.private.source, w.private.item)],
    )
}
#[then("the provider refuses further access after Mira withdraws the grant")]
fn revoke(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let revoke = tn(root, &["private", "withdraw", "harvest", &w.private.grant])?;
    assert_eq!(revoke["withdrawn"], w.private.grant);
    let phone = root.join("phone");
    denied(&phone, &["watch", &w.private.source, "--once"])?;
    assert_eq!(tn(&phone, &["whoami"])?["identity"], w.private.grantee);
    Ok(())
}

#[when("both agents verify a fresh request for just the first orchard key")]
fn pair(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let phone = root.join("phone");
    let request = tn(&phone, &["persona", "receive", "request"])?;
    let sibling = tn(&phone, &["persona", "receive", "unrelated"])?;
    let request_code = request["fingerprint"].as_str().unwrap();
    let sibling_code = sibling["fingerprint"].as_str().unwrap();
    let mut send = [
        "private",
        "share",
        "harvest",
        "phone/request",
        "phone/package",
        "--version",
        "1",
        "--grant",
        &w.private.grant,
        "--fingerprint",
        sibling_code,
    ];
    denied(root, &send)?;
    assert!(!phone.join("package").exists());
    send[10] = request_code;
    let package = tn(root, &send)?;
    let code = package["fingerprint"].as_str().unwrap();
    let raw = fs::read_to_string(phone.join("package"))?;
    for word in [
        "harvest",
        "personal",
        &w.private.collection,
        VALUE,
        "seed",
        "reader",
    ] {
        ensure!(!raw.contains(word), "plaintext metadata in package");
    }
    for (path, needle) in [(root, request_code), (&phone, request_code), (root, code)] {
        assert!(fs::read_to_string(path.join("console"))?.contains(needle));
    }
    denied(
        &phone,
        &[
            "private",
            "accept",
            "fruit",
            "package",
            "--fingerprint",
            sibling_code,
        ],
    )?;
    w.private.reader = None;
    w.private.reader = Some(start(&phone)?);
    let args = [
        "private",
        "accept",
        "fruit",
        "package",
        "--cache",
        "--fingerprint",
        code,
    ];
    let first = tn(&phone, &args)?;
    assert!(fs::read_to_string(phone.join("console"))?.contains(code));
    assert_eq!(first, tn(&phone, &args)?);
    Ok(())
}

#[then("the reader can reopen it after restart without obtaining owner authority")]
fn paired(w: &mut World) -> Result<()> {
    let phone = w.temp.0.join("phone");
    w.private.reader = None;
    w.private.reader = Some(start(&phone)?);
    assert_eq!(
        tn(
            &phone,
            &[
                "private",
                "get",
                "fruit",
                &w.private.item,
                "--schema",
                INNER
            ]
        )?["value"],
        VALUE
    );
    assert_eq!(
        tn(&phone, &["persona", "list"])?,
        serde_json::json!(["reader"])
    );
    denied(
        &phone,
        &[
            "private",
            "remove",
            "fruit",
            &w.private.item,
            "--expected",
            "1",
        ],
    )?;
    denied(&phone, &["private", "rotate", "fruit"])?;
    Ok(())
}

#[then("withdrawal and rotation leave only the old cached value on the phone")]
fn old_copy(w: &mut World) -> Result<()> {
    revoke(w)?;
    let root = &w.temp.0;
    tn(root, &["private", "rotate", "harvest"])?;
    fs::write(root.join("entry"), "private new revision")?;
    tn(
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
    let phone = root.join("phone");
    denied(&phone, &["private", "sync", "fruit"])?;
    denied(
        &phone,
        &[
            "private",
            "get",
            "fruit",
            &w.private.item,
            "--schema",
            INNER,
        ],
    )?;
    assert_eq!(
        tn(
            &phone,
            &[
                "private",
                "get",
                "fruit",
                &w.private.item,
                "--schema",
                INNER,
                "--offline"
            ]
        )?["value"],
        VALUE
    );
    Ok(())
}

#[when("she backs up only personal initial to a private file and the assigned IDS")]
fn backup(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    tn(root, &["key", "create", "personal", "excluded"])?;
    denied(
        root,
        &[
            "key",
            "backup",
            "personal",
            "initial",
            "--collection",
            "harvest",
        ],
    )?;
    let a = tn(
        root,
        &[
            "key",
            "backup",
            "personal",
            "initial",
            "--file",
            "phone/software",
        ],
    )?;
    w.private.fingerprint = a["fingerprint"].as_str().unwrap().into();
    let b = tn(
        root,
        &[
            "key",
            "backup",
            "personal",
            "initial",
            "--collection",
            "harvest",
            "--reader",
            &w.private.grant,
        ],
    )?;
    w.private.backup = b["item"].as_str().unwrap().into();
    assert_eq!(b["fingerprint"], a["fingerprint"]);
    assert_eq!(b["verified_reader"], false);
    assert_eq!(tn(root, &["key", "backups"])?.as_array().unwrap().len(), 2);
    let raw = fs::read_to_string(root.join("phone/software"))?;
    for word in ["seed", "excluded", "personal", "yes"] {
        ensure!(!raw.contains(word));
    }
    Ok(())
}

#[then("a wrong password or damaged key package never installs a key")]
fn damaged(w: &mut World) -> Result<()> {
    let phone = w.temp.0.join("phone");
    let mut data: serde_json::Value = serde_json::from_slice(&fs::read(phone.join("software"))?)?;
    data["sealed"][24] = serde_json::json!(data["sealed"][24].as_u64().unwrap() ^ 1);
    fs::write(phone.join("damaged"), serde_json::to_vec(&data)?)?;
    w.private.reader = None;
    w.private.reader = Some(with_decisions(&phone, "yes\nwrong\nyes\nyes\n")?);
    let fingerprint = &w.private.fingerprint;
    for file in ["software", "damaged"] {
        denied(
            &phone,
            &[
                "key",
                "restore",
                "--file",
                file,
                "--fingerprint",
                fingerprint,
            ],
        )?;
    }
    assert_eq!(
        tn(&phone, &["persona", "list"])?,
        serde_json::json!(["reader"])
    );
    w.private.reader = None;
    w.private.reader = Some(start(&phone)?);
    let check = tn(
        &phone,
        &[
            "key",
            "check",
            "--file",
            "software",
            "--fingerprint",
            fingerprint,
        ],
    )?;
    assert_eq!(check["verified"], true);
    assert_eq!(
        tn(&phone, &["persona", "list"])?,
        serde_json::json!(["reader"])
    );
    Ok(())
}

#[then("an independent reader reopens just the selected signing key with separate approval")]
fn restore(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let phone = root.join("phone");
    let before = tn(&phone, &["program", "list"])?;
    let mut args = [
        "key",
        "check",
        "--collection",
        "fruit",
        "--item",
        &w.private.backup,
        "--fingerprint",
        &w.private.fingerprint,
    ];
    assert_eq!(tn(&phone, &args)?["verified_reader"], true);
    args[1] = "restore";
    tn(&phone, &args)?;
    assert_eq!(
        tn(&phone, &["persona", "show", "personal"])?,
        tn(root, &["persona", "show", "personal"])?
    );
    denied(
        &phone,
        &["persona", "show", "personal", "--key", "excluded"],
    )?;
    assert_eq!(tn(&phone, &["program", "list"])?, before);
    assert_eq!(tn(&phone, &["whoami"])?["identity"], w.private.grantee);
    Ok(())
}

#[then("withdrawal leaves both signing copies recognized until the shared key rotates")]
fn shared(w: &mut World) -> Result<()> {
    revoke(w)?;
    let root = &w.temp.0;
    let phone = root.join("phone");
    tn(&phone, &["persona", "use", "personal", "--network", "home"])?;
    assert_eq!(tn(&phone, &["whoami"])?, tn(root, &["whoami"])?);
    tn(root, &["key", "rotate", "--to", "excluded"])?;
    denied(&phone, &["whoami"])?;
    tn(root, &["whoami"])?;
    Ok(())
}

pub(super) fn host(w: &mut World) -> Result<()> {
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
    if tn(root, &["service", "list"])?["barn"].is_null() {
        tn(root, &["service", "add", "barn", id, "--profile", "ids/2"])?;
    } else {
        assert_eq!(
            tn(root, &["service", "show", "barn", "--refresh"])?["guid"],
            id
        );
    }
    w.private.host = Some(node);
    Ok(())
}

#[then("rollover checks the signed cutoff before moving live references and retiring the alias")]
fn rollover(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let me = tn(root, &["whoami"])?;
    let address = format!(
        "ids:{}/{}/{}?schema=tn/private/1",
        me["identity"].as_str().unwrap(),
        w.private.collection,
        w.private.item
    );
    tn(root, &["bookmark", "@fruit", &address])?;
    let new = tn(root, &["private", "create", "spring"])?;
    denied(
        root,
        &["private", "rollover", "harvest", "spring", "--cutoff", "0"],
    )?;
    let result = tn(
        root,
        &["private", "rollover", "harvest", "spring", "--cutoff", "1"],
    )?;
    assert_eq!(result["copied"], 1);
    assert_eq!(
        tn(root, &["private", "show", "harvest"])?["retired_to"],
        new["collection"]
    );
    denied(
        root,
        &["private", "put", "harvest", "entry", "--schema", INNER],
    )?;
    assert_eq!(
        tn(
            root,
            &[
                "private",
                "get",
                "spring",
                &w.private.item,
                "--schema",
                INNER
            ]
        )?["value"],
        VALUE
    );
    let prefs = tn(root, &["context", "export", "--include", "bookmarks"])?;
    ensure!(
        prefs
            .to_string()
            .contains(new["collection"].as_str().unwrap())
    );
    ensure!(!prefs.to_string().contains(&w.private.collection));
    Ok(())
}

#[then("a refused backup leaves no package and losing a completed one leaves signing available")]
fn lost(w: &mut World) -> Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let root = &w.temp.0;
    fs::DirBuilder::new()
        .mode(0o700)
        .create(root.join("removable"))?;
    let args = [
        "key",
        "backup",
        "personal",
        "initial",
        "--file",
        "removable/package",
    ];
    w.agent = None;
    w.agent = Some(with_decisions(root, "yes\npartial\n")?);
    denied(root, &args)?;
    assert!(!root.join("removable/package").exists());
    w.agent = None;
    w.agent = Some(start(root)?);
    assert_eq!(tn(root, &["key", "backups"])?, serde_json::json!([]));
    let row = tn(root, &args)?;
    denied(root, &args)?;
    fs::rename(root.join("removable"), root.join("unmounted"))?;
    denied(
        root,
        &[
            "key",
            "check",
            "--file",
            "removable/package",
            "--fingerprint",
            row["fingerprint"].as_str().unwrap(),
        ],
    )?;
    tn(root, &["key", "rotate", "--to", "winter"])?;
    assert_eq!(tn(root, &["key", "backups"])?.as_array().unwrap().len(), 1);
    tn(root, &["whoami"])?;
    Ok(())
}

#[then("Mira can withdraw listing while the reader keeps notices")]
fn split_reader(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let phone = root.join("phone");
    let grant = |choice: &str| {
        tn(
            root,
            &[
                "private",
                "grant",
                "harvest",
                &w.private.grantee,
                "--access",
                choice,
                "--through",
                "2100000000",
            ],
        )
    };
    let list = ["ls", &w.private.source];
    let watch = ["watch", &w.private.source, "--once"];
    let start = fs::read_to_string(root.join("console"))?.len();
    let pages = grant("list")?;
    assert_eq!(pages, grant("list")?);
    let first = fs::read_to_string(root.join("console"))?;
    ensure!(first[start..].contains("List") && !first[start..].contains("Subscribe"));
    assert_eq!(tn(&phone, &list)?["records"][0]["schema"], "tn/private/1");
    denied(&phone, &watch)?;
    let notices = grant("subscribe")?;
    let second = fs::read_to_string(root.join("console"))?;
    ensure!(second[first.len()..].contains("Subscribe") && !second[first.len()..].contains("List"));
    assert_ne!(pages["grant"], notices["grant"]);
    assert_eq!(tn(&phone, &watch)?["notice_only"], false);
    let withdraw = |grant: &serde_json::Value| {
        tn(
            root,
            &[
                "private",
                "withdraw",
                "harvest",
                grant["grant"].as_str().unwrap(),
            ],
        )
    };
    withdraw(&pages)?;
    denied(&phone, &list)?;
    let snapshot = tn(&phone, &watch)?;
    assert_eq!(snapshot["notice_only"], true);
    assert_eq!(snapshot["records"], serde_json::json!([]));
    withdraw(&notices)?;
    denied(&phone, &watch)
}
