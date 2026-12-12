//! Local evidence and the two services have independent failure modes.
use super::*;
use crate::media::progress::{Checkpoint, checkpoints};
use crate::{
    archive::DeliveryBalance,
    crypto::Credential,
    reader::{load, probe},
};
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct Observation {
    source: Id,
    observed_at: u64,
    outcome: &'static str,
    detail: Option<String>,
}

#[derive(Serialize)]
pub struct RecoveryReport {
    checkpoints: Option<Vec<Checkpoint>>,
    pub archive: Option<Signed<DeliveryBalance>>,
    pub clearing: Option<Signed<Account>>,
    pub locally_acknowledged_bytes: Option<u64>,
    pending_orders: Option<Vec<Address>>,
    unconfirmed_filings: Option<Vec<Address>>,
    observations: BTreeMap<&'static str, Observation>,
    offer_expired: bool,
    offer_maximum_picodollars: u64,
    retry_upper_bound_picodollars: Option<u64>,
}

pub(super) fn filing_path(dir: &Path, auth: Address, order: Address) -> PathBuf {
    dir.join("filed")
        .join(auth.to_string())
        .join(order.to_string())
}

#[derive(Default)]
struct Local {
    bytes: u64,
    pending: Vec<Address>,
    unconfirmed: Vec<Address>,
}

fn local(pass: &Pass, dir: &Path, auth: Address) -> Result<Local> {
    let mut state = Local::default();
    if !dir.try_exists()? {
        return Ok(state);
    }
    let viewer = pass.terms.body.viewer;
    let host = pass.terms.body.providers[0];
    let mut receipts = BTreeMap::new();
    visit_receipts(dir, auth, |e| {
        e.order.verify(viewer)?;
        e.received.verify(viewer)?;
        e.sent.verify(host)?;
        let request = e.order.reference()?;
        ensure!(
            e.order.body.provider == host
                && e.received.body.request == request
                && e.sent.body.request == request
                && e.sent.body.side == Side::Sent
                && e.received.body.side == Side::Received
                && e.received.body.entries.len() == e.order.body.count as usize
                && e.received.body.entries == e.sent.body.entries,
            "unrelated viewer receipt"
        );
        let reference = e.received.reference()?;
        if let Some(previous) = receipts.insert(request, reference) {
            ensure!(previous == reference, "conflicting viewer receipts");
            return Ok(());
        }
        for (position, entry) in e.received.body.entries.iter().enumerate() {
            ensure!(
                entry.position as usize == position,
                "invalid viewer receipt position"
            );
            state.bytes = state
                .bytes
                .checked_add(entry.bytes.into())
                .context("receipt total overflow")?;
        }
        Ok(())
    })?;
    for order in receipts.keys() {
        if !filing_path(dir, auth, *order).try_exists()? {
            state.unconfirmed.push(*order);
        }
    }
    let pending = dir.join("orders").join(auth.to_string());
    if pending.try_exists()? {
        for entry in fs::read_dir(pending)? {
            let path = entry?.path();
            if path.extension().is_none_or(|ext| ext != "order") {
                continue;
            }
            let order: Signed<Batch> = load(&path)?;
            order.verify(viewer)?;
            ensure!(
                order.body.authorization == auth && order.body.provider == host,
                "unrelated pending order"
            );
            let id = order.reference()?;
            if !receipts.contains_key(&id) {
                state.pending.push(id);
            }
        }
        state.pending.sort();
    }
    Ok(state)
}

fn observe<T>(
    source: Credential,
    value: Result<T>,
    failure: &'static str,
) -> Result<(Option<T>, Observation)> {
    let (outcome, detail) = match &value {
        Ok(_) => ("verified", None),
        Err(e) => {
            let outcome = if e.is::<crate::transport::Refusal>() {
                "refused"
            } else if e.is::<serde_json::Error>() {
                "invalid"
            } else {
                failure
            };
            (outcome, Some(e.to_string()))
        }
    };
    Ok((
        value.ok(),
        Observation {
            source: source.id,
            observed_at: now()?,
            outcome,
            detail,
        },
    ))
}

fn remote<T: crate::crypto::Statement + serde::de::DeserializeOwned>(
    reader: &Reader<'_>,
    source: Credential,
    request: Request,
    validate: impl FnOnce(&T) -> Result<()>,
) -> Result<(Option<Signed<T>>, Observation)> {
    match probe::<Signed<T>>(reader, source, &request) {
        Err(e) => observe(source, Err(e), "unavailable"),
        Ok(signed) => observe(
            source,
            (|| {
                signed.verify(source)?;
                validate(&signed.body)?;
                Ok(signed)
            })(),
            "invalid",
        ),
    }
}

pub fn recovery_report(reader: &Reader<'_>, pass: &Pass, dir: &Path) -> Result<RecoveryReport> {
    let quote = quote(reader.attachment, pass)?;
    let auth = pass.terms.reference()?;
    let viewer = pass.terms.body.viewer;
    ensure!(viewer.id == reader.wallet.id(), "wrong member");
    let host = pass.terms.body.providers[0];
    let root = pass.access.body.release;
    let clearer = reader.attachment.role("clearer")?;
    let (local, local_status) = observe(viewer, local(pass, dir, auth), "invalid")?;
    let (checkpoints, cursor_status) =
        observe(viewer, checkpoints(dir, viewer.id, root), "invalid")?;
    let (archive, clearing) = std::thread::scope(|scope| {
        let archive = scope.spawn(|| {
            remote(
                reader,
                host,
                Request::StreamBalance {
                    root,
                    terms: Box::new(pass.terms.clone()),
                },
                |b: &DeliveryBalance| {
                    ensure!(
                        b.root == root
                            && b.authorization == auth
                            && b.viewer == viewer.id
                            && b.dispatched_bytes <= quote.byte_limit
                            && b.spendable_bytes <= quote.byte_limit - b.dispatched_bytes,
                        "wrong archive balance"
                    );
                    Ok(())
                },
            )
        });
        let clearing = remote(
            reader,
            clearer,
            Request::StreamAccount(Box::new((pass.terms.clone(), None))),
            |b: &Account| {
                ensure!(
                    b.authorization == auth
                        && b.matched_bytes <= quote.byte_limit
                        && b.remaining_bytes == quote.byte_limit - b.matched_bytes
                        && b.accrued_picodollars
                            == b.matched_bytes * u64::from(quote.picodollars_per_byte),
                    "wrong screening account"
                );
                Ok(())
            },
        );
        (archive.join().expect("archive probe"), clearing)
    });
    let (mut archive, mut archive_status) = archive?;
    let (clearing, clearing_status) = clearing?;
    // This lab runs on a shared clock. Never present a stale amount as spendable.
    if archive
        .as_ref()
        .is_some_and(|s| s.body.observed_at.abs_diff(archive_status.observed_at) > 5)
    {
        archive_status.outcome = "stale";
        archive_status.detail = Some("archive observation outside five-second window".into());
        archive = None;
    }
    let retry_upper_bound_picodollars = archive
        .as_ref()
        .map(|s| s.body.spendable_bytes * u64::from(quote.picodollars_per_byte));
    Ok(RecoveryReport {
        checkpoints,
        archive,
        clearing,
        locally_acknowledged_bytes: local.as_ref().map(|l| l.bytes),
        pending_orders: local.as_ref().map(|l| l.pending.clone()),
        unconfirmed_filings: local.map(|l| l.unconfirmed),
        observations: BTreeMap::from([
            ("local", local_status),
            ("checkpoints", cursor_status),
            ("archive", archive_status),
            ("clearing", clearing_status),
        ]),
        offer_expired: now()? > quote.through,
        offer_maximum_picodollars: quote.maximum_picodollars,
        retry_upper_bound_picodollars,
    })
}
