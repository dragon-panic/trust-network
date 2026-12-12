//! Independently signed observations of archive traffic under a bounded member offer.
use super::Playback;
use crate::{
    archive::Archive,
    circuit::{Caller, Pattern},
    crypto::{self, Address, Id, Signed, Statement, Wallet},
    lab::{Attachment, Lab},
    reader::{Reader, with_channel},
    screening::{
        Batch, BlockProfile, Entry, Report, Screening, Side, Terms, access::Membership, list_digest,
    },
    sharing::{Request, install_or_compare, now},
    transport::Channel,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{ChildStdin, ChildStdout},
};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pass {
    pub access: Signed<Membership>,
    pub terms: Signed<Terms>,
}
#[derive(Serialize)]
pub struct Quote {
    pub byte_limit: u64,
    pub picodollars_per_byte: u32,
    pub maximum_picodollars: u64,
    pub through: u64,
}
pub fn quote(attachment: &Attachment, pass: &Pass) -> Result<Quote> {
    let t = &pass.terms.body;
    pass.terms.verify(attachment.role("clearer")?)?;
    let publisher = pass.access.issuer;
    ensure!(
        attachment.roles.values().any(|p| *p == publisher),
        "unrecognized pass issuer"
    );
    pass.access.verify(publisher)?;
    let member = &pass.access.body;
    ensure!(
        t.payee == publisher.id
            && pass.access.reference()? == t.release
            && member.member == t.viewer.id
            && member.service == attachment.role("collection")?
            && t.providers.len() == 1
            && ["archive", "archive-b"]
                .iter()
                .any(|role| attachment.roles.get(*role) == t.providers.first())
            && t.block_profile == BlockProfile::LabArchive
            && t.royalty == 0
            && t.referral_bps == 0,
        "incompatible screening terms"
    );
    Ok(Quote {
        byte_limit: t.allowance,
        picodollars_per_byte: t.delivery_picodollars_per_byte,
        maximum_picodollars: t
            .allowance
            .checked_mul(u64::from(t.delivery_picodollars_per_byte))
            .context("fee ceiling overflow")?,
        through: member.through,
    })
}
#[derive(Serialize, Deserialize)]
pub struct Get {
    pub root: Address,
    pub terms: Signed<Terms>,
    pub order: Signed<Batch>,
    pub salt: [u8; 32],
    pub addresses: Vec<Address>,
}
#[derive(Serialize, Deserialize)]
pub struct DispatchTiming {
    pub history_events: u64,
    pub decision_us: u64,
    pub blocks: usize,
    pub bytes: usize,
}
#[derive(Serialize, Deserialize)]
pub struct Delivery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    decision: Option<DispatchTiming>,
    blocks: Vec<Vec<u8>>,
    sent: Signed<Report>,
}
#[derive(Serialize, Deserialize)]
pub struct Evidence {
    order: Signed<Batch>,
    sent: Signed<Report>,
    received: Signed<Report>,
}

#[derive(Serialize, Deserialize)]
pub struct Account {
    pub authorization: Address,
    pub matched_bytes: u64,
    pub remaining_bytes: u64,
    pub accrued_picodollars: u64,
}
impl Statement for Account {
    const SCHEMA: &'static str = "kerux/stream-account/1";
}
pub const BATCH_SIZE: usize = 3;

fn archived_terms(lab: &Lab, host: &Wallet, authorization: Address) -> PathBuf {
    lab.providers
        .join(host.id().to_string())
        .join("screening-terms")
        .join(authorization.to_string())
}

pub fn dispatch(lab: &Lab, host: &Wallet, caller: &Caller, get: Get) -> Result<Delivery> {
    dispatch_with_telemetry(lab, host, caller, get, false)
}
pub(crate) fn dispatch_with_telemetry(
    lab: &Lab,
    host: &Wallet,
    caller: &Caller,
    get: Get,
    measure: bool,
) -> Result<Delivery> {
    let actor = caller.for_service(host.credential(), Pattern::Command)?;
    get.terms.verify(lab.attachment.role("clearer")?)?;
    let terms = &get.terms.body;
    ensure!(
        actor == terms.viewer
            && terms.block_profile == BlockProfile::LabArchive
            && terms.providers.contains(&host.credential()),
        "screening does not cover caller and provider"
    );
    get.order.verify(actor)?;
    ensure!(
        get.order.body.authorization == get.terms.reference()? && get.addresses.len() <= BATCH_SIZE,
        "batch outside authorized screening"
    );
    get.order
        .body
        .check_list(host.credential(), get.salt, &get.addresses)?;
    // Keep the verified offer before committing a debit so a restarted archive
    // can file even when every viewer and publisher wallet is offline.
    let path = archived_terms(lab, host, get.order.body.authorization);
    if !path.try_exists()? {
        fs::create_dir_all(path.parent().context("terms directory")?)?;
        install_or_compare(&path, &serde_json::to_vec(&get.terms)?)?;
    }
    let archive = Archive::at(&lab.providers, host);
    let reference = get.order.reference()?;
    let start = std::time::Instant::now();
    let (blocks, history_events) =
        archive.dispatch_batch(caller, get.root, get.order, &get.addresses, now)?;
    let decision = DispatchTiming {
        history_events,
        decision_us: u64::try_from(start.elapsed().as_micros())?,
        blocks: blocks.len(),
        bytes: blocks.iter().map(Vec::len).sum(),
    };
    let entries = blocks
        .iter()
        .enumerate()
        .map(|(i, b)| Entry {
            position: i as u32,
            bytes: b.len() as u32,
            coverage: None,
        })
        .collect();
    Ok(Delivery {
        decision: measure.then_some(decision),
        blocks,
        sent: host.sign(Report {
            request: reference,
            side: Side::Sent,
            entries,
        })?,
    })
}

/// Serialize playback decisions for this viewer journal and this authorization.
pub struct ViewerJournal<'a> {
    receipts: &'a Path,
    pending: PathBuf,
    _lock: fs::File,
}
impl<'a> ViewerJournal<'a> {
    pub fn open(
        receipts: &'a Path,
        pass: &Pass,
        quote: &Quote,
        maximum: Option<u64>,
    ) -> Result<Self> {
        let pending = receipts
            .join("orders")
            .join(pass.terms.reference()?.to_string());
        fs::create_dir_all(&pending)?;
        let lock = fs::File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(pending.join("playback.lock"))?;
        lock.lock()?;
        if let Some(limit) = maximum {
            ensure!(
                quote.maximum_picodollars <= limit,
                "delivery offer exceeds authorized cost ceiling"
            );
        }
        for entry in fs::read_dir(&pending)? {
            let path = entry?.path();
            if path.extension().is_none_or(|x| x != "order") {
                continue;
            }
            let order: Signed<Batch> = crate::reader::load(&path)?;
            order.verify(pass.terms.body.viewer)?;
            let receipt = receipts.join(format!("{}.json", order.reference()?));
            if receipt.try_exists()? {
                let evidence: Evidence = crate::reader::load(&receipt)?;
                ensure!(
                    evidence.order == order
                        && evidence.received.body.request == order.reference()?
                        && evidence.received.body.side == Side::Received,
                    "wrong receipt for pending order"
                );
                evidence.received.verify(pass.terms.body.viewer)?;
                fs::remove_file(path)?;
            } else {
                ensure!(
                    quote.maximum_picodollars == 0 || maximum.is_some(),
                    "unacknowledged order {}; inspect status and authorize a fresh paid delivery with --max-picodollars (offer ceiling {})",
                    order.reference()?,
                    quote.maximum_picodollars
                );
            }
        }
        Ok(Self {
            receipts,
            pending,
            _lock: lock,
        })
    }
}

pub fn fetch(
    channel: &mut Channel<ChildStdout, ChildStdin>,
    reader: &Reader<'_>,
    pass: &Pass,
    addresses: &[Address],
    journal: &ViewerJournal<'_>,
    stats: &mut Playback,
) -> Result<Vec<Vec<u8>>> {
    let salt = crypto::random()?;
    let host = pass.terms.body.providers[0];
    let order = reader.wallet.sign(Batch {
        authorization: pass.terms.reference()?,
        provider: host,
        nonce: Id::new()?,
        count: addresses.len() as u32,
        list_digest: list_digest(salt, addresses)?,
        introduction: None,
    })?;
    let reference = order.reference()?;
    let pending = journal.pending.join(format!("{reference}.order"));
    install_or_compare(&pending, &serde_json::to_vec(&order)?)?;
    let result: Delivery = channel.call(
        Pattern::Command,
        &Request::StreamGet(Box::new(Get {
            root: pass.access.body.release,
            terms: pass.terms.clone(),
            order: order.clone(),
            salt,
            addresses: addresses.to_vec(),
        })),
    )?;
    result.sent.verify(host)?;
    ensure!(
        result.blocks.len() == addresses.len(),
        "invalid dispatch count"
    );
    let mut entries = Vec::new();
    for (i, block) in result.blocks.iter().enumerate() {
        ensure!(
            Address::of(block) == addresses[i],
            "received wrong media block"
        );
        entries.push(Entry {
            position: i as u32,
            bytes: u32::try_from(block.len())?,
            coverage: None,
        });
    }
    ensure!(
        result.sent.body
            == (Report {
                request: reference,
                side: Side::Sent,
                entries: entries.clone()
            }),
        "host report differs from delivery"
    );
    let received = reader.wallet.sign(Report {
        request: reference,
        side: Side::Received,
        entries,
    })?;
    let evidence = Evidence {
        order,
        sent: result.sent,
        received,
    };
    install_or_compare(
        &journal.receipts.join(format!("{reference}.json")),
        &serde_json::to_vec(&evidence)?,
    )?;
    fs::remove_file(pending)?;
    if let (Some(measurements), Some(sample)) = (&mut stats.decisions, result.decision) {
        measurements.push(sample);
    }
    stats.block_requests += result.blocks.len() as u64;
    stats.batches += 1;
    stats.ciphertext_bytes += result.blocks.iter().map(|b| b.len() as u64).sum::<u64>();
    Ok(result.blocks)
}

pub fn file(
    lab: &Lab,
    clearer: &Wallet,
    caller: &Caller,
    terms: Signed<Terms>,
    evidence: Option<Evidence>,
) -> Result<Signed<Account>> {
    let pattern = if evidence.is_some() {
        Pattern::Command
    } else {
        Pattern::Query
    };
    ensure!(
        caller.for_service(clearer.credential(), pattern)?.id == terms.body.viewer.id,
        "viewer required"
    );
    terms.verify(clearer.credential())?;
    ensure!(
        terms.body.block_profile == BlockProfile::LabArchive,
        "wrong archive profile"
    );
    let service = Screening::existing(&lab.providers, clearer.credential(), &terms)?;
    if let Some(e) = evidence {
        ensure!(
            e.sent.body.side == Side::Sent
                && e.received.body.side == Side::Received
                && e.sent.body.request == e.order.reference()?
                && e.received.body.request == e.sent.body.request,
            "unrelated delivery evidence"
        );
        service.request(e.order)?;
        service.report(e.sent)?;
        service.report(e.received)?;
    }
    let state = service.state()?;
    let remaining = state.statement()?.remaining;
    let used = terms.body.allowance - remaining;
    clearer.sign(Account {
        authorization: terms.reference()?,
        matched_bytes: used,
        remaining_bytes: remaining,
        accrued_picodollars: used
            .checked_mul(u64::from(terms.body.delivery_picodollars_per_byte))
            .context("fee overflow")?,
    })
}

/// A filing receipt commits the clearer to the exact signed archive observation.
#[derive(Serialize, Deserialize)]
pub struct Filing {
    pub authorization: Address,
    pub report: Address,
}
impl Statement for Filing {
    const SCHEMA: &'static str = "kerux/dispatch-filing/1";
}

pub fn file_dispatch(
    lab: &Lab,
    clearer: &Wallet,
    caller: &Caller,
    terms: Signed<Terms>,
    order: Signed<Batch>,
    report: Signed<Report>,
) -> Result<Signed<Filing>> {
    let actor = caller.for_service(clearer.credential(), Pattern::Command)?;
    terms.verify(clearer.credential())?;
    ensure!(
        terms.body.block_profile == BlockProfile::LabArchive
            && terms.body.providers.contains(&actor)
            && order.body.provider == actor
            && report.body.side == Side::Sent
            && report.body.request == order.reference()?,
        "unrelated archive filing"
    );
    report.verify(actor)?;
    let receipt = Filing {
        authorization: terms.reference()?,
        report: report.reference()?,
    };
    let service = Screening::existing(&lab.providers, clearer.credential(), &terms)?;
    service.request(order)?;
    service.report(report)?;
    clearer.sign(receipt)
}

#[derive(Serialize, Deserialize)]
pub struct DispatchFilings {
    pub filed: Vec<Signed<Filing>>,
    pub missing_legacy_orders: Vec<Address>,
}

pub fn file_dispatches(
    lab: &Lab,
    host: &Wallet,
    authorization: Option<Address>,
    peer: &[std::ffi::OsString],
) -> Result<DispatchFilings> {
    let rows = Archive::at(&lab.providers, host).dispatch_reports(authorization)?;
    let clearer = lab.attachment.role("clearer")?;
    let filed = with_channel(
        peer,
        lab.attachment.role("network")?.id,
        host,
        clearer,
        |c| {
            rows.reports
                .into_iter()
                .map(|(order, sent)| {
                    let auth = order.body.authorization;
                    let terms: Signed<Terms> =
                        crate::reader::load(&archived_terms(lab, host, auth))?;
                    terms.verify(clearer)?;
                    ensure!(
                        terms.reference()? == auth
                            && terms.body.providers.contains(&host.credential()),
                        "wrong archived terms"
                    );
                    let report = sent.reference()?;
                    let filed: Signed<Filing> = c.call(
                        Pattern::Command,
                        &Request::FileDispatch(Box::new((terms, order, sent))),
                    )?;
                    filed.verify(clearer)?;
                    ensure!(
                        filed.body.authorization == auth && filed.body.report == report,
                        "wrong dispatch filing"
                    );
                    Ok(filed)
                })
                .collect::<Result<Vec<_>>>()
        },
    )?;
    Ok(DispatchFilings {
        filed,
        missing_legacy_orders: rows.missing_orders,
    })
}

#[derive(Serialize, Deserialize)]
pub struct Status {
    pub archive: Signed<crate::archive::DeliveryBalance>,
    pub locally_acknowledged_bytes: u64,
    pub clearing: Signed<Account>,
}

fn visit_receipts(
    dir: &Path,
    auth: Address,
    mut visit: impl FnMut(Evidence) -> Result<()>,
) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let e: Evidence = crate::reader::load(&path)?;
        if e.order.body.authorization == auth {
            visit(e)?;
        }
    }
    Ok(())
}

mod recovery;
pub use recovery::{RecoveryReport, recovery_report};

/// Callers requiring both current balances can retain the original strict result.
pub fn status(reader: &Reader<'_>, pass: &Pass, dir: &Path) -> Result<Status> {
    let report = recovery_report(reader, pass, dir)?;
    Ok(Status {
        archive: report.archive.context("no verified archive balance")?,
        locally_acknowledged_bytes: report
            .locally_acknowledged_bytes
            .context("invalid local receipts")?,
        clearing: report.clearing.context("no verified clearing balance")?,
    })
}

pub fn reconcile(reader: &Reader<'_>, pass: &Pass, dir: &Path) -> Result<Signed<Account>> {
    let clearer = reader.attachment.role("clearer")?;
    pass.terms.verify(clearer)?;
    let auth = pass.terms.reference()?;
    with_channel(
        reader.peer,
        reader.attachment.role("network")?.id,
        reader.wallet,
        clearer,
        |c| {
            visit_receipts(dir, auth, |e| {
                let filing = recovery::filing_path(dir, auth, e.order.reference()?);
                let result: Signed<Account> = c.call(
                    Pattern::Command,
                    &Request::StreamAccount(Box::new((pass.terms.clone(), Some(e)))),
                )?;
                result.verify(clearer)?;
                ensure!(result.body.authorization == auth, "wrong screening account");
                fs::create_dir_all(filing.parent().context("filing directory")?)?;
                install_or_compare(&filing, b"confirmed")
            })?;
            let result: Signed<Account> = c.call(
                Pattern::Query,
                &Request::StreamAccount(Box::new((pass.terms.clone(), None))),
            )?;
            result.verify(clearer)?;
            ensure!(result.body.authorization == auth, "wrong screening account");
            Ok(result)
        },
    )
}
