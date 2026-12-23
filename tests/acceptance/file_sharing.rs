use super::World;
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use files::FileRoles;
use serde_json::Value;
use std::{
    ffi::OsStr,
    fs,
    process::{Command, Output},
};
use trust_tests::{clearing::ReceiptBundle, lab::Attachment};

#[derive(Default)]
pub(super) struct Case {
    receipt: Option<ReceiptBundle>,
    status: Option<Value>,
    denied: bool,
}
fn command(w: &World, arguments: &[&OsStr]) -> Result<Output> {
    Ok(Command::new(crate::share_bin())
        .current_dir(&w.temp.0)
        .args(arguments)
        .output()?)
}
pub(super) fn cli(w: &World, args: &[&str]) -> Result<String> {
    let args = args.iter().map(OsStr::new).collect::<Vec<_>>();
    let output = command(w, &args)?;
    ensure!(
        output.status.success(),
        "CLI failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(String::from_utf8(output.stdout)?)
}
#[given("a fresh file-sharing network and a binary file of 45 KiB")]
fn setup(w: &mut World) -> Result<()> {
    cli(w, &["init", "village"])?;
    let bytes: Vec<_> = (0..45 * 1024).map(|i| (i % 251) as u8).collect();
    fs::write(w.temp.0.join("cut.bin"), bytes)?;
    Ok(())
}
#[when("Mira publishes it for the named reader")]
fn share(w: &mut World) -> Result<()> {
    cli(
        w,
        &[
            "share",
            "village",
            "cut.bin",
            "ticket.json",
            "--to",
            "reader",
        ],
    )?;
    Ok(())
}
fn collect(w: &mut World) -> Result<()> {
    cli(
        w,
        &[
            "fetch",
            "village",
            "ticket.json",
            "pickup.bin",
            "--as",
            "reader",
            "--receipt",
            "receipt.json",
        ],
    )?;
    w.app.receipt = Some(serde_json::from_slice(&fs::read(
        w.temp.0.join("receipt.json"),
    )?)?);
    w.app.status = Some(serde_json::from_str(&cli(w, &["status", "village"])?)?);
    Ok(())
}
#[when("the reader fetches the share after both clients restart")]
fn fetch(w: &mut World) -> Result<()> {
    collect(w)
}
#[then("the destination file matches its source byte for byte")]
fn identical(w: &mut World) -> Result<()> {
    assert_eq!(
        fs::read(w.temp.0.join("cut.bin"))?,
        fs::read(w.temp.0.join("pickup.bin"))?
    );
    Ok(())
}
#[then("the retained evidence accounts for a single 90 credit fee")]
fn receipt(w: &mut World) -> Result<()> {
    let b = w.app.receipt.as_ref().unwrap();
    let anchor: Attachment =
        serde_json::from_slice(&fs::read(w.temp.0.join("village/attachment.json"))?)?;
    b.verify(anchor.parties()?)?;
    assert_eq!(b.execution.body.paid, 90);
    let status = w.app.status.as_ref().unwrap();
    assert_eq!(status["production"]["postings"], 1);
    assert_eq!(status["runner"]["available"], 90);
    cli(w, &["verify", "village/attachment.json", "receipt.json"])?;
    Ok(())
}
#[then("replaying the streams reconstructs the same balances and transfer counts")]
fn replay(w: &mut World) -> Result<()> {
    let again: Value = serde_json::from_str(&cli(w, &["status", "village"])?)?;
    assert_eq!(Some(again), w.app.status);
    Ok(())
}
#[when("an uninvited observer tries to fetch the same share")]
fn trespass(w: &mut World) -> Result<()> {
    let args = [
        "fetch",
        "village",
        "ticket.json",
        "pickup.bin",
        "--as",
        "observer",
        "--receipt",
        "receipt.json",
    ]
    .map(OsStr::new);
    let output = command(w, &args)?;
    w.app.denied = !output.status.success()
        && String::from_utf8_lossy(&output.stderr).contains("pickup authority");
    Ok(())
}
#[then("no destination file is written and no fee is posted")]
fn denied(w: &mut World) -> Result<()> {
    assert!(w.app.denied);
    assert!(!w.temp.0.join("pickup.bin").exists());
    assert!(!w.temp.0.join("receipt.json").exists());
    let s: Value = serde_json::from_str(&cli(w, &["status", "village"])?)?;
    assert_eq!(s["production"]["postings"], 0);
    Ok(())
}
#[when("the reader repeats a successful pickup after losing the posting reply")]
fn retry(w: &mut World) -> Result<()> {
    collect(w)?;
    let receipt = w.app.receipt.clone();
    fs::remove_file(w.temp.0.join("receipt.json"))?;
    collect(w)?;
    assert_eq!(receipt, w.app.receipt);
    Ok(())
}

#[when("a separate workstation collects through the provider's stream access point")]
fn workstation(w: &mut World) -> Result<()> {
    let work = w.temp.0.join("workstation");
    fs::create_dir(&work)?;
    for (from, to) in [
        ("ticket.json", "ticket.json"),
        ("village/attachment.json", "attachment.json"),
        ("village/wallets/reader.json", "wallet.json"),
    ] {
        fs::copy(w.temp.0.join(from), work.join(to))?;
    }
    let host = w.temp.0.join("village");
    let binary = crate::share_bin();
    let out = Command::new(binary)
        .current_dir(&work)
        .args([
            "receive",
            "attachment.json",
            "wallet.json",
            "ticket.json",
            "pickup.bin",
            "--receipt",
            "receipt.json",
            "--",
            binary,
            "serve",
        ])
        .arg(host)
        .output()?;
    ensure!(
        out.status.success(),
        "reader workstation: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    fs::copy(work.join("pickup.bin"), w.temp.0.join("pickup.bin"))?;
    fs::copy(work.join("receipt.json"), w.temp.0.join("receipt.json"))?;
    w.app.receipt = Some(serde_json::from_slice(&fs::read(
        work.join("receipt.json"),
    )?)?);
    w.app.status = Some(serde_json::from_str(&cli(w, &["status", "village"])?)?);
    Ok(())
}
#[given("a fresh file-sharing network and an empty file")]
fn empty(w: &mut World) -> Result<()> {
    cli(w, &["init", "village"])?;
    fs::write(w.temp.0.join("cut.bin"), [])?;
    Ok(())
}
#[then("zero eligible KiB releases the full reservation")]
fn zero(w: &mut World) {
    let bundle = w.app.receipt.as_ref().unwrap();
    assert_eq!(bundle.execution.body.paid, 0);
    assert_eq!(bundle.execution.body.released, 120);
    assert_eq!(bundle.evidence.completion.body.eligible_kib, 0);
}
#[when("the publisher retries the same share before trying a different source at that path")]
fn repeat_share(w: &mut World) -> Result<()> {
    let original = fs::read(w.temp.0.join("ticket.json"))?;
    share(w)?;
    assert_eq!(fs::read(w.temp.0.join("ticket.json"))?, original);
    fs::write(w.temp.0.join("another.bin"), b"another edition")?;
    let args = [
        "share",
        "village",
        "another.bin",
        "ticket.json",
        "--to",
        "reader",
    ]
    .map(OsStr::new);
    let outcome = command(w, &args)?;
    w.app.denied = !outcome.status.success()
        && String::from_utf8_lossy(&outcome.stderr).contains("ticket conflict");
    assert_eq!(fs::read(w.temp.0.join("ticket.json"))?, original);
    Ok(())
}
#[then("the original ticket and its single reservation survive the conflict")]
fn preserved(w: &mut World) -> Result<()> {
    assert!(w.app.denied);
    let state: Value = serde_json::from_str(&cli(w, &["status", "village"])?)?;
    assert_eq!(state["jobs"], 1);
    assert_eq!(state["production"]["reserved"], 120);
    collect(w)?;
    identical(w)
}

fn worker_route(w: &World, allowed: bool) -> Result<()> {
    let lab = trust_tests::lab::Lab::open(&w.temp.0.join("village"))?;
    lab.ncs()?.permit(
        &lab.wallet("ncs")?,
        trust_network::Id::new()?,
        lab.attachment.role("runner")?.id,
        lab.attachment.role("archive")?.id,
        allowed,
    )?;
    Ok(())
}
#[when("the worker loses its archive circuit and Mira attempts publication")]
fn interrupt_publication(w: &mut World) -> Result<()> {
    worker_route(w, false)?;
    let args = ["share", "village", "cut.bin", "ticket.json"].map(OsStr::new);
    let result = command(w, &args)?;
    ensure!(
        !result.status.success()
            && String::from_utf8_lossy(&result.stderr).contains("circuit permission denied"),
        "expected worker route denial"
    );
    Ok(())
}
#[then("the job and reservation exist but no ticket has been issued")]
fn unfinished(w: &mut World) -> Result<()> {
    assert!(!w.temp.0.join("ticket.json").exists());
    let status: Value = serde_json::from_str(&cli(w, &["status", "village"])?)?;
    assert_eq!(status["jobs"], 1);
    assert_eq!(status["production"]["reserved"], 120);
    assert_eq!(status["production"]["postings"], 0);
    Ok(())
}
#[when("the circuit is restored and Mira retries the saved publication")]
fn resume(w: &mut World) -> Result<()> {
    worker_route(w, true)?;
    share(w)?;
    let status: Value = serde_json::from_str(&cli(w, &["status", "village"])?)?;
    assert_eq!(status["jobs"], 1);
    assert_eq!(status["production"]["reserved"], 120);
    Ok(())
}
#[when("Mira audits one block of her retained inventory")]
fn audit(w: &mut World) -> Result<()> {
    let report: trust_tests::crypto::Signed<trust_tests::audit::Audit> =
        serde_json::from_str(&cli(w, &["audit", "village", "ticket.json"])?)?;
    let pins: Attachment =
        serde_json::from_slice(&fs::read(w.temp.0.join("village/attachment.json"))?)?;
    report.verify(pins.role("mira")?)?;
    assert_eq!(report.body.samples.len(), 1);
    assert_eq!(
        report.body.samples[0].outcome,
        trust_tests::audit::Observation::Matched
    );
    Ok(())
}
#[then("the audit consumed bandwidth with the full reservation still open")]
fn audited(w: &mut World) -> Result<()> {
    let status: Value = serde_json::from_str(&cli(w, &["status", "village"])?)?;
    assert!(status["archive"]["dispatched_bytes"].as_u64().unwrap() > 0);
    assert_eq!(status["production"]["reserved"], 120);
    assert_eq!(status["production"]["postings"], 0);
    Ok(())
}
