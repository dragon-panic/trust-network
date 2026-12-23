use super::{
    World,
    personal_network::launch,
    tn::{Agent, denied, start, tn, with_decisions},
};
use anyhow::{Result, ensure};
use cucumber::{then, when};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::DirBuilderExt, path::Path};
#[derive(Default)]
pub(super) struct Case {
    phone: Option<Agent>,
    laptop: Option<Agent>,
}

#[when("three personas have several software keys while two empty installations attach")]
fn setup(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    tn(root, &["stop"])?;
    ensure!(w.personal.node.take().unwrap().0.wait()?.success());
    w.personal.node = Some(launch(root, &"yes\n".repeat(24))?);
    for name in ["personal", "nightingale", "hiddenmarigold"] {
        if name != "personal" {
            tn(root, &["persona", "create", name])?;
            tn(root, &["network", "enroll", name, "--network", "home"])?;
        }
        tn(root, &["key", "create", name, "winter"])?;
        tn(root, &["key", "create", name, "excludedkey"])?;
    }
    tn(root, &["program", "remember", "calendar"])?;
    for (name, slot) in [
        ("phone", &mut w.transfers.phone),
        ("laptop", &mut w.transfers.laptop),
    ] {
        let dir = root.join(name);
        fs::DirBuilder::new().mode(0o700).create(&dir)?;
        *slot = Some(start(&dir)?);
        let invitation = tn(root, &["network", "invite", "home"])?;
        tn(
            &dir,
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
        assert_eq!(tn(&dir, &["persona", "list"])?, json!([]));
    }
    Ok(())
}

fn issue(w: &mut World, dest: &str, selection: &str) -> Result<String> {
    let root = &w.temp.0;
    let dir = root.join(dest);
    let req = tn(&dir, &["persona", "receive", "request"])?;
    w.agent = None;
    w.agent = Some(with_decisions(root, selection)?);
    let answer = tn(
        root,
        &[
            "persona",
            "send",
            &format!("{dest}/request"),
            &format!("{dest}/package"),
            "--fingerprint",
            req["fingerprint"].as_str().unwrap(),
        ],
    )?;
    let bytes = fs::read_to_string(dir.join("package"))?;
    for word in [
        "personal",
        "nightingale",
        "hiddenmarigold",
        "winter",
        "seed",
        "calendar",
        "harvest",
    ] {
        assert!(!bytes.contains(word));
    }
    Ok(answer["fingerprint"].as_str().unwrap().into())
}
fn accept(dir: &Path, digest: &str) -> Result<Value> {
    tn(
        dir,
        &["persona", "accept", "package", "--fingerprint", digest],
    )
}
#[when("the source selects a different subset for each one-time recipient")]
fn choose(w: &mut World) -> Result<()> {
    let phone = issue(
        w,
        "phone",
        "personal\ninitial\nhome\napps\nharvest/1\nyes\nyes\n",
    )?;
    let laptop = issue(
        w,
        "laptop",
        "personal,nightingale\nwinter\nhome\n\n\n\nhome\n\n\nyes\nyes\n",
    )?;
    let root = &w.temp.0;
    fs::copy(root.join("laptop/package"), root.join("phone/sibling"))?;
    denied(
        &root.join("phone"),
        &["persona", "accept", "sibling", "--fingerprint", &laptop],
    )?;
    accept(&root.join("phone"), &phone)?;
    accept(&root.join("laptop"), &laptop)?;
    w.agent = None;
    w.agent = Some(start(root)?);
    Ok(())
}

#[then("the phone has only personal and the approved preferences and collection key")]
fn phone(w: &mut World) -> Result<()> {
    let dir = w.temp.0.join("phone");
    assert_eq!(tn(&dir, &["persona", "list"])?, json!(["personal"]));
    assert_eq!(
        tn(&dir, &["key", "list", "personal"])?
            .as_array()
            .unwrap()
            .len(),
        1
    );
    tn(&dir, &["persona", "use", "personal", "--network", "home"])?;
    tn(&dir, &["whoami"])?;
    let v = tn(&dir, &["persona", "review"])?;
    assert_eq!(v["changes"]["apps"]["after"], json!(["calendar"]));
    tn(
        &dir,
        &[
            "persona",
            "review",
            "--apply",
            v["review"].as_str().unwrap(),
        ],
    )?;
    assert_eq!(
        tn(&dir, &["context", "show"])?["preferences"]["apps"],
        json!(["calendar"])
    );
    assert_eq!(
        tn(
            &dir,
            &[
                "private",
                "get",
                "harvest",
                &w.private.item,
                "--schema",
                "orchard/private-link/1"
            ]
        )?["value"],
        "apricot-trial-9487"
    );
    Ok(())
}

fn hidden(dir: &Path, words: &[&str]) -> Result<()> {
    if dir.is_dir() {
        for e in fs::read_dir(dir)? {
            hidden(&e?.path(), words)?;
        }
    } else if dir.is_file() {
        let data = fs::read(dir)?;
        for word in words {
            ensure!(
                !data.windows(word.len()).any(|s| s == word.as_bytes()),
                "excluded name in {dir:?}"
            );
        }
    }
    Ok(())
}
#[then(
    "a laptop context without its signer remains inactive and the excluded persona stays private"
)]
fn laptop(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let dir = root.join("laptop");
    assert_eq!(
        tn(&dir, &["persona", "list"])?,
        json!(["nightingale", "personal"])
    );
    assert_eq!(tn(&dir, &["key", "list", "personal"])?[0]["key"], "winter");
    for name in ["personal", "nightingale"] {
        tn(&dir, &["persona", "use", name, "--network", "home"])?;
        denied(&dir, &["whoami"])?;
    }
    hidden(
        &dir,
        &["hiddenmarigold", "excludedkey", "harvest", "calendar"],
    )?;
    hidden(
        &root.join("phone"),
        &["hiddenmarigold", "excludedkey", "nightingale", "winter"],
    )
}
#[then("a later source rotation never expands either recipient inventory")]
fn later(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    tn(root, &["key", "rotate", "--to", "spring"])?;
    for name in ["phone", "laptop"] {
        let dir = root.join(name);
        denied(&dir, &["persona", "show", "personal", "--key", "spring"])?;
        tn(&dir, &["persona", "use", "personal", "--network", "home"])?;
        denied(&dir, &["whoami"])?;
    }
    Ok(())
}
#[then("an empty choice, an expired request and a cancelled recipient cannot install any keys")]
fn cancelled(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let dir = root.join("phone");
    let r = tn(&dir, &["persona", "receive", "short", "--seconds", "1"])?;
    super::wait_until(r["expires"].as_u64().unwrap())?;
    denied(
        root,
        &[
            "persona",
            "send",
            "phone/short",
            "phone/expired",
            "--fingerprint",
            r["fingerprint"].as_str().unwrap(),
        ],
    )?;
    let empty = tn(&dir, &["persona", "receive", "empty"])?;
    w.agent = None;
    w.agent = Some(with_decisions(root, "\n")?);
    denied(
        root,
        &[
            "persona",
            "send",
            "phone/empty",
            "phone/nothing",
            "--fingerprint",
            empty["fingerprint"].as_str().unwrap(),
        ],
    )?;
    assert!(!dir.join("nothing").exists());
    let digest = issue(w, "phone", "personal\ninitial\n\nyes\nyes\n")?;
    let req: trust_network::agent::transfer::Recipient =
        serde_json::from_slice(&fs::read(dir.join("request"))?)?;
    tn(&dir, &["persona", "cancel", &req.transaction.to_string()])?;
    denied(
        &dir,
        &["persona", "accept", "package", "--fingerprint", &digest],
    )?;
    assert_eq!(tn(&dir, &["persona", "list"])?, json!([]));
    Ok(())
}

#[then("an interrupted local installation resumes without replacing an unrelated persona")]
fn resume(w: &mut World) -> Result<()> {
    let digest = issue(w, "laptop", "personal\ninitial\nhome\napps\n\nyes\nyes\n")?;
    let dir = w.temp.0.join("laptop");
    let other = tn(&dir, &["persona", "create", "existing"])?;
    fs::write(dir.join("client/contexts"), "occupied")?;
    denied(
        &dir,
        &["persona", "accept", "package", "--fingerprint", &digest],
    )?;
    fs::rename(dir.join("client/contexts"), dir.join("aside"))?;
    w.transfers.laptop = None;
    w.transfers.laptop = Some(start(&dir)?);
    assert_eq!(accept(&dir, &digest)?, accept(&dir, &digest)?);
    assert_eq!(other, tn(&dir, &["persona", "show", "existing"])?);
    assert_eq!(
        tn(&dir, &["persona", "list"])?,
        json!(["existing", "personal"])
    );
    Ok(())
}

#[then("a collection key without a signer stays inactive until a separate approved transfer")]
fn inactive(w: &mut World) -> Result<()> {
    let dir = w.temp.0.join("phone");
    let first = issue(w, "phone", "personal\n\nhome\n\nharvest/1\nyes\nyes\n")?;
    accept(&dir, &first)?;
    tn(&dir, &["persona", "use", "personal", "--network", "home"])?;
    assert_eq!(tn(&dir, &["key", "list", "personal"])?, json!([]));
    assert_eq!(
        tn(&dir, &["private", "show", "harvest"])?["provider"],
        Value::Null
    );
    let sync = ["private", "sync", "harvest"];
    denied(&dir, &sync)?;
    for file in ["request", "package"] {
        fs::rename(dir.join(file), dir.join(format!("{file}-first")))?;
    }
    let second = issue(w, "phone", "personal\ninitial\n\nyes\nyes\n")?;
    accept(&dir, &second)?;
    assert!(tn(&dir, &sync)?["provider"].is_string());
    assert_eq!(
        tn(
            &dir,
            &[
                "private",
                "get",
                "harvest",
                &w.private.item,
                "--schema",
                "orchard/private-link/1"
            ]
        )?["value"],
        "apricot-trial-9487"
    );
    Ok(())
}
