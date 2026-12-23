use super::{
    World,
    tn::{denied, tn, with_decisions},
};
use anyhow::{Result, ensure};
use cucumber::{then, when};
use serde_json::json;
use std::{fs, path::Path, time::Duration};
#[derive(Default)]
pub(super) struct Case {
    item: String,
    generated: String,
    full: String,
    keys: String,
}
const VAULT: &str = "personal";
const SECRET: &str = "synthetic-amber-password-239731";
const PASS: &str = "disposable orchard passphrase";
fn agent(w: &mut World, decisions: &str) -> Result<()> {
    w.agent = None;
    w.agent = Some(with_decisions(&w.temp.0, decisions)?);
    Ok(())
}
fn inspect(path: &Path) -> Result<()> {
    if path.is_dir() {
        for e in fs::read_dir(path)? {
            inspect(&e?.path())?;
        }
    } else if path.is_file() {
        let bytes = fs::read(path)?;
        for marker in [
            SECRET,
            PASS,
            "fictional-site.invalid",
            "synthetic-username",
            "sample-title",
            "private-notes",
            "private-tag",
        ] {
            for pattern in [
                marker.as_bytes().to_vec(),
                serde_json::to_vec(marker.as_bytes())?,
            ] {
                ensure!(
                    !bytes.windows(pattern.len()).any(|v| v == pattern),
                    "private input in {path:?}"
                );
            }
        }
    }
    Ok(())
}

#[when("she creates a separately locked local password vault")]
fn create(w: &mut World) -> Result<()> {
    agent(w, &format!("yes\n{PASS}\n{PASS}\n"))?;
    let root = &w.temp.0;
    tn(root, &["vault", "create", VAULT, "--storage", "local"])?;
    assert_eq!(tn(root, &["vault", "list"])?.as_array().unwrap().len(), 1);
    assert_eq!(tn(root, &["vault", "status", VAULT])?["locked"], true);
    denied(root, &["password", "add", "--vault", VAULT])?;
    denied(root, &["password", "list", "--vault", VAULT])?;
    inspect(root)
}

#[then("after losing the rotation reply she confirms the same version after restart")]
fn lost_rotation(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    w.agent = None;
    let (running, console) = super::tn::agent_console(root, &format!("yes\n{PASS}\n"))?;
    w.agent = Some(running);
    tn(root, &["vault", "unlock", VAULT])?;
    let rotate = ["vault", "rotate", VAULT];
    super::tn::approve_without_caller(
        root,
        &rotate,
        "console",
        "Protect future entries with version 2?",
        console,
    )?;
    assert_eq!(tn(root, &["vault", "status", VAULT])?["version"], 2);

    agent(w, &format!("yes\n{PASS}\nno\nyes\nyes\nyes\n"))?;
    let root = &w.temp.0;
    assert_eq!(tn(root, &["vault", "unlock", VAULT])?["version"], 2);
    denied(root, &rotate)?;
    let before = fs::read(root.join("client/vault.json"))?;
    let retry = tn(root, &rotate)?;
    assert_eq!(retry["rotated_to"], 2);
    assert_eq!(retry["version"], 2);
    assert_eq!(before, fs::read(root.join("client/vault.json"))?);
    Ok(())
}

#[then("a delayed rotation retry leaves the newer version in use")]
fn delayed_rotation(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    assert_eq!(tn(root, &["vault", "rotate", VAULT])?["version"], 3);
    let retry = tn(root, &["vault", "rotate", VAULT, "--expected", "1"])?;
    assert_eq!(retry["rotated_to"], 2);
    assert_eq!(retry["version"], 3);
    denied(root, &["vault", "rotate", VAULT, "--expected", "5"])?;
    assert_eq!(tn(root, &["vault", "status", VAULT])?["version"], 3);
    Ok(())
}

#[when("she privately saves a disposable login and generates a second one")]
fn store(w: &mut World) -> Result<()> {
    agent(
        w,
        &format!(
            "yes\n{PASS}\nyes\nsample-title\nfictional-site.invalid\nsynthetic-username\n{SECRET}\nprivate-notes\nprivate-tag\nyes\nyes\nanother\nanother.invalid\nuser\nnotes\ntag\nyes\n"
        ),
    )?;
    let root = &w.temp.0;
    tn(root, &["vault", "unlock", VAULT])?;
    let result = tn(root, &["password", "add", "--vault", VAULT])?;
    assert_eq!(result["revision"], 1);
    ensure!(!result.to_string().contains(SECRET));
    w.passwords.item = result["item"].as_str().unwrap().into();
    let generated = tn(
        root,
        &["password", "generate", "--vault", VAULT, "--length", "40"],
    )?;
    assert_eq!(generated["revision"], 1);
    w.passwords.generated = generated["item"].as_str().unwrap().into();
    Ok(())
}

#[then("the client sees opaque entry references and the provider receives only ciphertext")]
fn metadata(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let rows = tn(root, &["password", "list", "--vault", VAULT])?;
    assert_eq!(rows.as_array().unwrap().len(), 2);
    for r in rows.as_array().unwrap() {
        assert_eq!(r.as_object().unwrap().len(), 2);
        assert_eq!(r["revision"], 1);
    }
    let current = tn(root, &["vault", "status", VAULT])?;
    let address = format!(
        "{}/{}",
        current["collection"].as_str().unwrap(),
        w.passwords.item
    );
    let item = tn(root, &["describe", "item", &address])?;
    assert_eq!(item["evidence"]["record"]["body"]["schema"], "tn/private/1");
    ensure!(!item.to_string().contains(SECRET));
    assert_eq!(tn(root, &["private", "list"])?, json!([]));
    inspect(root)
}

#[then("a stale edit and a reveal to a supervisor pipe are refused")]
fn refuse(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    denied(
        root,
        &[
            "password",
            "edit",
            &w.passwords.item,
            "--vault",
            VAULT,
            "--expected",
            "2",
        ],
    )?;
    denied(
        root,
        &["password", "show", &w.passwords.item, "--vault", VAULT],
    )?;
    inspect(root)
}

#[then("the agent confirms editing and removal before locking the vault")]
fn edit(w: &mut World) -> Result<()> {
    agent(
        w,
        &format!(
            "yes\n{PASS}\nyes\nsample-title\nfictional-site.invalid\nsynthetic-username\n{SECRET}\nprivate-notes\nprivate-tag\nyes\nyes\nyes\n"
        ),
    )?;
    let root = &w.temp.0;
    tn(root, &["vault", "unlock", VAULT])?;
    assert_eq!(
        tn(
            root,
            &[
                "password",
                "edit",
                &w.passwords.item,
                "--vault",
                VAULT,
                "--expected",
                "1"
            ]
        )?["revision"],
        2
    );
    tn(
        root,
        &[
            "password",
            "remove",
            &w.passwords.generated,
            "--vault",
            VAULT,
        ],
    )?;
    assert_eq!(
        tn(root, &["password", "list", "--vault", VAULT])?
            .as_array()
            .unwrap()
            .len(),
        1
    );
    tn(root, &["vault", "lock", VAULT])?;
    denied(root, &["password", "list", "--vault", VAULT])?;
    inspect(root)
}

#[then("a wrong vault passphrase fails and idle expiry preserves access to signing")]
fn idle(w: &mut World) -> Result<()> {
    agent(w, &format!("yes\nwrong\nyes\n{PASS}\n"))?;
    let root = &w.temp.0;
    denied(root, &["vault", "unlock", VAULT])?;
    tn(root, &["vault", "unlock", VAULT, "--idle-seconds", "1"])?;
    std::thread::sleep(Duration::from_millis(1100));
    assert_eq!(tn(root, &["vault", "status", VAULT])?["locked"], true);
    tn(root, &["whoami"])?;
    Ok(())
}

#[then("after changing the vault passphrase only the new secret reopens the vault")]
fn passwd(w: &mut World) -> Result<()> {
    agent(
        w,
        &format!(
            "yes\n{PASS}\nyes\nnext passphrase\nnext passphrase\nyes\n{PASS}\nyes\nnext passphrase\n"
        ),
    )?;
    let root = &w.temp.0;
    tn(root, &["vault", "unlock", VAULT])?;
    tn(root, &["vault", "passwd", VAULT])?;
    denied(root, &["vault", "unlock", VAULT])?;
    assert_eq!(tn(root, &["vault", "unlock", VAULT])?["locked"], false);
    inspect(root)
}

#[when("she moves the vault to an independent host and grants the reader access")]
fn host(w: &mut World) -> Result<()> {
    super::private_collections::host(w)?;
    agent(w, &format!("yes\n{PASS}\n{}", "yes\n".repeat(20)))?;
    let root = &w.temp.0;
    tn(root, &["vault", "unlock", VAULT])?;
    let export = tn(
        root,
        &["vault", "move", VAULT, "barn", "--export", "snapshot"],
    )?;
    assert_eq!(export["cutoff"], 2);
    let command = std::process::Command::new(super::binary("tn-node"))
        .current_dir(root)
        .args(["--home", "second", "import", "snapshot"])
        .output()?;
    ensure!(command.status.success());
    fs::write(root.join("proof"), command.stdout)?;
    let result = tn(
        root,
        &["vault", "move", VAULT, "barn", "--handoff", "proof"],
    )?;
    let status = tn(root, &["vault", "status", VAULT])?;
    assert_eq!(status["provider"], result["provider"]);
    let grant = tn(
        root,
        &[
            "vault",
            "grant",
            "--access",
            "both",
            VAULT,
            &w.private.grantee,
            "--through",
            "2100000000",
        ],
    )?;
    w.private.grant = grant["grant"].as_str().unwrap().into();
    inspect(root)
}

#[then("only a paired and separately unlocked reader can list the hosted vault")]
fn pair(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let phone = root.join("phone");
    let list = ["password", "list", "--vault", "shared"];
    denied(&phone, &list)?;
    let request = tn(&phone, &["persona", "receive", "request"])?;
    let send = tn(
        root,
        &[
            "vault",
            "share",
            VAULT,
            "phone/request",
            "phone/sealed",
            "--version",
            "1",
            "--grant",
            &w.private.grant,
            "--fingerprint",
            request["fingerprint"].as_str().unwrap(),
        ],
    )?;
    let code = send["fingerprint"].as_str().unwrap();
    denied(
        &phone,
        &[
            "private",
            "accept",
            "shared",
            "sealed",
            "--fingerprint",
            code,
        ],
    )?;
    w.private.reader = None;
    w.private.reader = Some(with_decisions(
        &phone,
        "yes\nindependent choice\nindependent choice\nyes\nindependent choice\n",
    )?);
    let receive = ["vault", "accept", "shared", "sealed", "--fingerprint", code];
    tn(&phone, &receive)?;
    tn(&phone, &receive)?;
    denied(&phone, &list)?;
    tn(&phone, &["vault", "unlock", "shared"])?;
    assert_eq!(tn(&phone, &list)?.as_array().unwrap().len(), 2);
    denied(&phone, &["password", "add", "--vault", "shared"])?;
    inspect(root)
}
#[then("withdrawal and rotation exclude that reader from new entries")]
fn withdraw(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    tn(root, &["vault", "withdraw", VAULT, &w.private.grant])?;
    assert_eq!(tn(root, &["vault", "rotate", VAULT])?["version"], 2);
    tn(root, &["password", "generate", "--vault", VAULT])?;
    let list = ["password", "list", "--vault", VAULT];
    assert_eq!(tn(root, &list)?.as_array().unwrap().len(), 3);
    denied(
        &root.join("phone"),
        &["password", "list", "--vault", "shared"],
    )?;
    inspect(root)
}

#[when("she saves separate key and bulk backups before rolling over a vault")]
fn export(w: &mut World) -> Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    agent(w, &format!("yes\n{PASS}\n{}", "yes\n".repeat(60)))?;
    let root = &w.temp.0;
    fs::DirBuilder::new()
        .mode(0o700)
        .create(root.join("copies"))?;
    tn(root, &["vault", "unlock", VAULT])?;
    let failure = super::tn::client(root)
        .args(["password", "generate", "--vault", VAULT])
        .output()?;
    ensure!(
        !failure.status.success()
            && String::from_utf8_lossy(&failure.stderr).contains("collection full"),
        "wrong refusal: {:?}",
        failure
    );
    let pending = tn(root, &["vault", "status", VAULT])?;
    tn(
        root,
        &[
            "vault",
            "discard",
            VAULT,
            pending["pending"][0].as_str().unwrap(),
        ],
    )?;
    let keys = tn(root, &["vault", "backup", VAULT, "copies/keys"])?;
    assert_eq!(keys["data"], false);
    let backup = tn(root, &["vault", "export", VAULT, "copies/full"])?;
    assert_eq!(backup["cutoff"], 4);
    w.passwords.full = backup["fingerprint"].as_str().unwrap().into();
    w.passwords.keys = keys["fingerprint"].as_str().unwrap().into();
    tn(root, &["vault", "create", "next", "--storage", "local"])?;
    tn(root, &["vault", "unlock", "next"])?;
    denied(root, &["vault", "rollover", VAULT, "next", "--cutoff", "3"])?;
    let moved = tn(root, &["vault", "rollover", VAULT, "next", "--cutoff", "4"])?;
    assert_eq!(moved["copied"], 1);
    assert_eq!(
        tn(root, &["password", "list", "--vault", "next"])?[0]["item"],
        w.passwords.item
    );
    denied(root, &["password", "add", "--vault", VAULT])?;
    tn(root, &["vault", "lock", VAULT])?;
    inspect(root)
}
#[then("a missing revision or key-only package cannot restore a database")]
fn missing(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let mut data: serde_json::Value = serde_json::from_slice(&fs::read(root.join("copies/full"))?)?;
    data["history"]["records"].as_array_mut().unwrap().remove(1);
    fs::write(root.join("copies/broken"), serde_json::to_vec(&data)?)?;
    tn(root, &["vault", "create", "restored", "--storage", "local"])?;
    tn(root, &["vault", "unlock", "restored"])?;
    for (file, fp) in [
        ("copies/broken", &w.passwords.full),
        ("copies/keys", &w.passwords.keys),
    ] {
        denied(
            root,
            &["vault", "restore", "restored", file, "--fingerprint", fp],
        )?;
    }
    assert_eq!(
        tn(root, &["password", "list", "--vault", "restored"])?,
        json!([])
    );
    Ok(())
}
#[then("a new vault restores just the live login under a fresh key")]
fn restored(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let restored = tn(
        root,
        &[
            "vault",
            "restore",
            "restored",
            "copies/full",
            "--fingerprint",
            &w.passwords.full,
        ],
    )?;
    assert_eq!(restored["copied"], 1);
    assert_eq!(restored["cutoff"], 4);
    assert_eq!(
        tn(root, &["password", "list", "--vault", "restored"])?,
        json!([{"item":w.passwords.item,"revision":1}])
    );
    inspect(root)
}

#[then("a separate installation can recover only keys and still needs the live provider")]
fn keys_only(w: &mut World) -> Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let root = &w.temp.0;
    let phone = root.join("phone");
    fs::DirBuilder::new().mode(0o700).create(&phone)?;
    let signer = tn(
        root,
        &[
            "key",
            "backup",
            "personal",
            "initial",
            "--file",
            "phone/key",
        ],
    )?;
    w.private.reader = Some(super::tn::start(&phone)?);
    tn(
        &phone,
        &[
            "network",
            "attach",
            "home",
            "../client/operator/network/attachment.json",
        ],
    )?;
    tn(
        &phone,
        &[
            "key",
            "restore",
            "--file",
            "key",
            "--fingerprint",
            signer["fingerprint"].as_str().unwrap(),
        ],
    )?;
    tn(&phone, &["persona", "use", "personal", "--network", "home"])?;
    w.private.reader = None;
    w.private.reader = Some(with_decisions(
        &phone,
        "yes\nyes\nsecond choice\nsecond choice\nyes\nsecond choice\n",
    )?);
    let row = tn(
        &phone,
        &[
            "vault",
            "restore-keys",
            "old",
            "../copies/keys",
            "--fingerprint",
            &w.passwords.keys,
        ],
    )?;
    assert_eq!(row["data"], false);
    assert_eq!(tn(&phone, &["vault", "status", "old"])?["locked"], true);
    tn(&phone, &["vault", "unlock", "old"])?;
    let list = ["password", "list", "--vault", "old"];
    assert_eq!(tn(&phone, &list)?[0]["item"], w.passwords.item);
    tn(root, &["stop"])?;
    ensure!(w.personal.node.take().unwrap().0.wait()?.success());
    denied(&phone, &list)?;
    inspect(root)
}

#[when("the local operator caps each collection at four revisions")]
fn limit(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    tn(root, &["stop"])?;
    ensure!(w.personal.node.take().unwrap().0.wait()?.success());
    w.personal.node = Some(super::personal_network::launch_with(
        root,
        "yes\nyes\n",
        &["--revision-limit", "4"],
    )?);
    let cutoff = tn(root, &["vault", "cutoff", VAULT])?;
    assert_eq!(cutoff["cutoff"], 4);
    assert_eq!(cutoff["live"], 1);
    Ok(())
}
