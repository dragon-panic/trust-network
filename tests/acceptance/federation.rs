//! Local consoles decide what to issue and what to recognize. Files are the
//! explicit exchange between independent operators.
use super::{
    World,
    tn::{self, denied, family_note, friday, installation, join_network, tn},
};
use anyhow::{Result, ensure};
use cucumber::{then, when};
use serde_json::{Value, json};
use std::{fs, path::Path};
use trust_network::{Authority, Id};
fn subject(root: &Path) -> Result<Id> {
    tn(root, &["whoami"])?["identity"].as_str().unwrap().parse()
}
fn authority(root: &Path) -> Result<Authority> {
    Ok(serde_json::from_slice(&fs::read(
        root.join("client/networks/family"),
    )?)?)
}
fn accept(root: &Path, file: &str, name: &str, out: &str) -> Result<Value> {
    tn(
        &root.join("family"),
        &[
            "federation",
            "accept",
            &format!("../{file}"),
            "--peer",
            "home",
            "--name",
            name,
            "--out",
            out,
        ],
    )
}
#[when("home offers only the personal credential and family verifies the signed terms")]
fn offer(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let family = root.join("family");
    join_network(root, "home", &family)?;
    tn(root, &["persona", "create", "nightingale"])?;
    tn(
        root,
        &["network", "enroll", "nightingale", "--network", "family"],
    )?;
    let offer = tn(
        root,
        &[
            "federation",
            "offer",
            "family",
            "--identity",
            "personal",
            "--out",
            "key",
        ],
    )?;
    assert_eq!(offer["subject"], subject(root)?.to_string());
    let bytes = fs::read_to_string(root.join("key"))?;
    for term in [
        "nightingale",
        "personal",
        "friday",
        "access_point",
        "seed",
        "recovery",
    ] {
        ensure!(!bytes.contains(term));
    }
    let view = tn(
        &family,
        &["federation", "inspect", "../key", "--peer", "home"],
    )?;
    assert_eq!(view["kind"], "credential");
    assert_eq!(view["revision"], 1);
    assert!(authority(root)?.resolve(subject(root)?).is_err());
    let mut data: Value = serde_json::from_str(&bytes)?;
    data["body"]["terms"]["revision"] = json!(2);
    fs::write(root.join("damaged"), serde_json::to_vec(&data)?)?;
    denied(
        &family,
        &[
            "federation",
            "accept",
            "../damaged",
            "--peer",
            "home",
            "--out",
            "bad",
        ],
    )?;
    let result = accept(root, "key", "home", "receipt")?;
    assert_eq!(result["revision"], 1);
    assert_eq!(
        tn(root, &["federation", "show", "family"])?["pending"],
        true
    );
    tn(root, &["federation", "ack", "family", "family/receipt"])?;
    assert_eq!(tn(root, &["federation", "list"])?[0]["pending"], false);
    Ok(())
}
#[then("family recognizes one subject without admission, other personas or transitive authority")]
fn no_access(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let family = root.join("family");
    let id = subject(root)?;
    let net = authority(root)?;
    net.resolve(id)?;
    assert!(net.public_provider(id).is_err());
    denied(root, &["--context", "personal@family", "collections"])?;
    assert_eq!(
        tn(root, &["--context", "nightingale@family", "whoami"])?["context"],
        "nightingale@family"
    );
    let third = root.join("third");
    let _third = installation(&third, "third")?;
    join_network(&third, "third", &family)?;
    denied(
        &family,
        &[
            "federation",
            "offer",
            "third",
            "--subject",
            &id.to_string(),
            "--out",
            "transitive",
        ],
    )?;
    assert!(!family.join("transitive").exists());
    Ok(())
}
#[when("family separately permits introductions and grants its supper note")]
fn supper(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let family = root.join("family");
    let id = subject(root)?.to_string();
    let net = authority(root)?;
    for service in [
        net.issuer.id.to_string(),
        tn(&family, &["status"])?["storage"]
            .as_str()
            .unwrap()
            .into(),
    ] {
        tn(&family, &["network", "permit", "family", &id, &service])?;
    }
    let address = family_note(&family, &id)?;
    let read = ["--context", "personal@family", "get", &address];
    assert_eq!(tn(root, &read)?["value"], "Supper at seven");
    fs::write(root.join("address"), address)?;
    Ok(())
}
#[then("a source rotation requires a fresh offer before the new credential works at family")]
fn rotation(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let old = tn(root, &["--context", "personal@family", "whoami"])?;
    tn(root, &["key", "rotate", "--to", "winter"])?;
    assert_eq!(tn(root, &["--context", "personal@family", "whoami"])?, old);
    tn(root, &["federation", "refresh", "family", "--out", "new"])?;
    accept(root, "new", "home", "second")?;
    assert_eq!(
        tn(root, &["--context", "personal@family", "whoami"])?["key"],
        "winter"
    );
    let address = fs::read_to_string(root.join("address"))?;
    assert_eq!(
        tn(root, &["--context", "personal@family", "get", &address])?["value"],
        "Supper at seven"
    );
    ensure!(accept(root, "key", "home", "stale").is_err());
    Ok(())
}
#[then("withdrawal survives a lost reply and old evidence cannot restart recognition")]
fn end(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let family = root.join("family");
    tn(root, &["federation", "withdraw", "family", "--out", "end"])?;
    assert_eq!(
        tn(root, &["federation", "show", "family"])?["pending"],
        true
    );
    tn(root, &["--context", "personal@family", "whoami"])?;
    accept(root, "end", "home", "lost")?;
    denied(root, &["--context", "personal@family", "whoami"])?;
    accept(root, "end", "home", "again")?;
    assert_eq!(
        fs::read(family.join("lost"))?,
        fs::read(family.join("again"))?
    );
    denied(root, &["federation", "ack", "family", "family/receipt"])?;
    tn(root, &["federation", "ack", "family", "family/again"])?;
    assert_eq!(
        tn(root, &["federation", "show", "family"])?["pending"],
        false
    );
    ensure!(accept(root, "new", "home", "replay").is_err());
    tn(root, &["--context", "nightingale@family", "whoami"])?;
    tn(root, &["get", &friday()])?;
    Ok(())
}
#[when("family accepts and then stops relying on the separately named notes placement")]
fn placement(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let family = root.join("family");
    let id = subject(root)?;
    let net = authority(root)?;
    tn(
        &family,
        &[
            "network",
            "permit",
            "family",
            &id.to_string(),
            &net.issuer.id.to_string(),
        ],
    )?;
    tn(
        root,
        &[
            "federation",
            "offer",
            "family",
            "--identity",
            "personal",
            "--collection",
            "notes",
            "--name",
            "calendar",
            "--out",
            "location",
        ],
    )?;
    assert_eq!(
        accept(root, "location", "calendar", "proof")?["kind"],
        "placement"
    );
    let args = ["--context", "personal@family", "collections"];
    let accepted = tn::client(root).args(args).output()?;
    let value: Value = serde_json::from_slice(&accepted.stdout)?;
    assert_eq!(value["collections"].as_array().unwrap().len(), 1);
    tn(
        &family,
        &["federation", "withdraw", "calendar", "--out", "stop"],
    )?;
    ensure!(accept(root, "location", "calendar", "stale").is_err());
    assert_eq!(tn(root, &args)?["collections"], json!([]));
    net.resolve(id)?;
    Ok(())
}
#[then("a credential dispute blocks introductions independently of that placement")]
fn dispute(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let family = root.join("family");
    tn(root, &["key", "create", "personal", "winter"])?;
    denied(
        root,
        &[
            "network",
            "enroll",
            "personal",
            "--network",
            "family",
            "--key",
            "winter",
        ],
    )?;
    let error = authority(root)?.resolve(subject(root)?).err().unwrap();
    ensure!(
        error.to_string().contains("conflicting recognized keys"),
        "{error:#}"
    );
    tn(
        &family,
        &["federation", "withdraw", "home", "--out", "suspended"],
    )?;
    assert_eq!(
        tn(root, &["--context", "personal@family", "whoami"])?["key"],
        "winter"
    );
    Ok(())
}
#[then("a short recognition decision expires locally with the source offline")]
fn expiry(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let family = root.join("family");
    join_network(root, "home", &family)?;
    let net = authority(root)?;
    let id = subject(root)?;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let until = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() + 6;
    tn(
        root,
        &[
            "federation",
            "offer",
            "family",
            "--identity",
            "personal",
            "--out",
            "short",
            "--through",
            &until.to_string(),
        ],
    )?;
    accept(root, "short", "home", "receipt")?;
    tn(root, &["stop"])?;
    ensure!(w.personal.node.take().unwrap().0.wait()?.success());
    assert_eq!(net.resolve(id)?.credential.id, id);
    std::thread::sleep(Duration::from_secs(
        until + 1 - SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
    ));
    ensure!(net.resolve(id).is_err());
    assert_eq!(
        tn(&family, &["federation", "show", "home"])?["expired"],
        true
    );
    Ok(())
}
