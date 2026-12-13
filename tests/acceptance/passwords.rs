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
