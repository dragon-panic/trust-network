use super::{World, orders};
use anyhow::Result;
use cucumber::{given, then, when};
use std::{
    fs,
    path::{Path, PathBuf},
};
use trust_tests::{lab::Lab, orders::Function, payment::Payment};

pub(super) fn provider_stream(w: &World, role: &str, domain: &str) -> Result<PathBuf> {
    let lab = w.lab()?;
    Ok(lab
        .providers
        .join(lab.attachment.role(role)?.id.to_string())
        .join(domain))
}

pub(super) fn concurrent_retries<T: Send>(
    attempt: impl Fn() -> Result<T> + Sync,
) -> Result<[T; 2]> {
    let barrier = std::sync::Barrier::new(2);
    let retry = || {
        barrier.wait();
        attempt()
    };
    std::thread::scope(|s| {
        let other = s.spawn(retry);
        Ok([retry()?, other.join().unwrap()?])
    })
}

pub(super) fn revisions(path: &Path) -> Result<usize> {
    let entries = path.read_dir()?.collect::<std::io::Result<Vec<_>>>()?;
    Ok(entries
        .iter()
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "json"))
        .count())
}
#[given("the runner accepted an order and the custodian reserved its fee")]
fn committed(w: &mut World) -> Result<()> {
    orders::prepare(w, false)?;
    orders::accept(w)?;
    w.history_fund = Some(w.orders.job.as_ref().unwrap().reserve(w.lab()?)?);
    Ok(())
}
#[when("the two providers restart with unfinished event files on disk")]
fn interrupted(w: &mut World) -> Result<()> {
    for (role, name) in [("runner", "function"), ("payment", "payment")] {
        fs::write(
            provider_stream(w, role, name)?.join(".interrupted.pending"),
            b"{",
        )?;
    }
    w.lab = Some(Lab::open(&w.lab()?.path)?);
    Ok(())
}
#[then("retries recover the original acceptance and reservation")]
fn recovered(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let job = w.orders.job.as_ref().unwrap();
    let orders = provider_stream(w, "runner", "function")?;
    let accounts = provider_stream(w, "payment", "payment")?;
    let counts = (revisions(&orders)?, revisions(&accounts)?);
    assert_eq!(job.submit(lab, &job.offer)?, job.record.clone().unwrap());
    assert_eq!(Some(job.reserve(lab)?), w.history_fund);
    assert_eq!(counts, (revisions(&orders)?, revisions(&accounts)?));
    Ok(())
}
#[then("querying the balances and job count appends no events")]
fn readonly(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let orders = provider_stream(w, "runner", "function")?;
    let accounts = provider_stream(w, "payment", "payment")?;
    let counts = (revisions(&orders)?, revisions(&accounts)?);
    assert_eq!(
        Function::at(&lab.providers, &lab.wallet("runner")?).count()?,
        1
    );
    assert_eq!(
        Payment::at(&lab.providers, &lab.wallet("payment")?)
            .balance(lab.attachment.role("mira")?.id)?
            .reserved,
        120
    );
    assert_eq!(counts, (revisions(&orders)?, revisions(&accounts)?));
    Ok(())
}
#[when("an earlier event disappears from the runner's stream")]
fn damage(w: &mut World) -> Result<()> {
    fs::rename(
        provider_stream(w, "runner", "function")?.join("00000000000000000001.json"),
        w.temp.0.join("detached-event.json"),
    )?;
    Ok(())
}
#[then("rebuilding the runner detects a revision gap")]
fn gap(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    assert!(
        Function::at(&lab.providers, &lab.wallet("runner")?)
            .count()
            .unwrap_err()
            .to_string()
            .contains("gap in stream")
    );
    Ok(())
}
#[then("the payment provider can still account for the reserved fee")]
fn unaffected(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    assert_eq!(
        Payment::at(&lab.providers, &lab.wallet("payment")?)
            .balance(lab.attachment.role("mira")?.id)?
            .reserved,
        120
    );
    Ok(())
}
