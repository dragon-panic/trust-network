use super::World;
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::Command,
};
use trust_internet::{crypto::Wallet, identity::IdentityData, lab::Lab, store::atomic_write};

#[derive(Default)]
pub(super) struct Case {
    host: String,
    observed: Value,
}

fn python(script: &str, args: &[&Path]) -> Result<Vec<u8>> {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("interop")
        .join(script);
    let output = Command::new("python3").arg(script).args(args).output()?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(output.stdout)
}

fn experiment(w: &World, action: &str) -> Result<Vec<u8>> {
    python(
        "experiment.py",
        &[
            action.as_ref(),
            "--directory".as_ref(),
            &w.temp.0,
            "--binary".as_ref(),
            env!("CARGO_BIN_EXE_trust-share").as_ref(),
        ],
    )
}

#[given(expr = "a provisioned {word} archive for the read profile")]
fn setup(w: &mut World, host: String) -> Result<()> {
    experiment(w, "setup")?;
    w.interop.host = host;
    Ok(())
}

fn exercise(w: &mut World, case: &str) -> Result<()> {
    let base = &w.temp.0;
    let wallets = base.join("village/wallets");
    w.interop.observed = serde_json::from_slice(&python(
        "conformance.py",
        &[
            case.as_ref(),
            &base.join(format!("{}.route", w.interop.host)),
            &wallets.join("mira.json"),
            &wallets.join("reader.json"),
            &wallets.join("observer.json"),
        ],
    )?)?;
    Ok(())
}

#[when("two circuits request the same block with allowance for one dispatch")]
fn race(w: &mut World) -> Result<()> {
    exercise(w, "race")
}

#[when("Mira withdraws access while a committed reply is held in transit")]
fn withdraw(w: &mut World) -> Result<()> {
    exercise(w, "withdraw")
}

#[when("the first reply is dropped and Mira retries the original two-dispatch grant")]
fn lost(w: &mut World) -> Result<()> {
    exercise(w, "lost")
}

#[when(
    "a stranger tries to grant and read, then the reader requests an unrelated and a retained block"
)]
fn scope(w: &mut World) -> Result<()> {
    exercise(w, "scope")
}

#[when(
    "the reader tries audit-only and expired authority, then spends a replacement after an old withdrawal"
)]
fn bounds(w: &mut World) -> Result<()> {
    exercise(w, "bounds")
}

#[then(expr = "the observed archive outcomes are {string}")]
fn outcomes(w: &mut World, expected: String) {
    assert_eq!(
        w.interop.observed,
        json!(expected.split_whitespace().collect::<Vec<_>>())
    );
}

fn operator(w: &World, action: &str, extra: &[&Path]) -> Result<()> {
    let host = w.temp.0.join("second");
    let mut args = vec![host.as_path(), action.as_ref()];
    args.extend_from_slice(extra);
    python("archive.py", &args)?;
    Ok(())
}

#[when("the recognized reader rotates its credential after Mira grants access")]
fn rotate(w: &mut World) -> Result<()> {
    let base = &w.temp.0;
    let lab = Lab::open(&base.join("village"))?;
    let prior = lab.wallet("reader")?;
    let next = Wallet::for_id(prior.id())?;
    let route = base.join(format!("{}.route", w.interop.host));
    python(
        "control.py",
        &[
            &route,
            &base.join("village/wallets/mira.json"),
            "grant".as_ref(),
            &base.join("reader.pin"),
            "65576".as_ref(),
        ],
    )?;
    atomic_write(&base.join("rotated.wallet"), &serde_json::to_vec(&next)?)?;
    if w.interop.host == "rust" {
        let ids = lab.wallet("ids")?;
        IdentityData::at(&lab.providers, ids.credential()).associate(
            &ids,
            Some(prior.credential()),
            next.credential(),
        )?;
    } else {
        let pin = base.join("rotated.pin");
        atomic_write(&pin, &serde_json::to_vec(&next.credential())?)?;
        operator(w, "pin", &[&pin])?;
    }
    w.interop.observed = serde_json::from_slice(&python(
        "probe.py",
        &[
            &route,
            &base.join("village/wallets/reader.json"),
            &base.join("rotated.wallet"),
        ],
    )?)?;
    Ok(())
}

#[when("the operator rebuilds the archive projections after exhausting a grant")]
fn rebuild(w: &mut World) -> Result<()> {
    exercise(w, "lost")?;
    assert_eq!(w.interop.observed, json!(["verified", "denied"]));
    operator(w, "rebuild", &[])?;
    let base = &w.temp.0;
    let route = base.join("sqlite.route");
    let reader = base.join("village/wallets/reader.json");
    let probe = || -> Result<Value> {
        Ok(serde_json::from_slice(&python(
            "probe.py",
            &[&route, &reader],
        )?)?)
    };
    let exhausted = probe()?;
    python(
        "control.py",
        &[
            &route,
            &base.join("village/wallets/mira.json"),
            "grant".as_ref(),
            &base.join("reader.pin"),
            "65576".as_ref(),
        ],
    )?;
    w.interop.observed = json!([exhausted[0], probe()?[0]]);
    Ok(())
}

#[when("the original custodian goes offline and Mira authorizes delivery at the new host")]
fn migrate(w: &mut World) -> Result<()> {
    w.interop.observed = serde_json::from_slice(&experiment(w, "migrate")?)?;
    Ok(())
}

#[then("the reader recovers the original file and verifies the pickup posting")]
fn recovered(w: &mut World) {
    assert_eq!(
        w.interop.observed,
        json!({"old_only_reader":"denied", "ticket":"unchanged",
        "bytes":196625,"independent_identity":true})
    );
    assert!(w.temp.0.join("posting").is_file());
}
