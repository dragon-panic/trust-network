//! Independently signed observations of archive traffic under a bounded member offer.
mod ledger;
use anyhow::{Context, Result, ensure};
pub use ledger::{DeliveryBalance, balance, traffic};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use {
    crate::Request,
    archive::Archive,
    circuit::{Caller, Pattern},
    crypto::{self, Address, Signed, Statement, Wallet},
    screening::{Batch, BlockProfile, Entry, Report, Screening, Side, Terms},
    service_host::Network,
    store::install_or_compare,
    transport::with_channel,
    types::now,
};

#[derive(Serialize, Deserialize)]
pub struct Get {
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
    pub decision: Option<DispatchTiming>,
    pub blocks: Vec<Vec<u8>>,
    pub sent: Signed<Report>,
}
#[derive(Serialize, Deserialize)]
pub struct Evidence {
    pub order: Signed<Batch>,
    pub sent: Signed<Report>,
    pub received: Signed<Report>,
}

#[derive(Serialize, Deserialize)]
pub struct Account {
    pub authorization: Address,
    pub matched_bytes: u64,
    pub remaining_bytes: u64,
    pub accrued_picodollars: u64,
}
impl Statement for Account {
    const SCHEMA: &'static str = "metering/stream-account/1";
}
pub const BATCH_SIZE: usize = 3;

fn archived_terms(lab: &Network, host: &Wallet, authorization: Address) -> PathBuf {
    lab.providers
        .join(host.id().to_string())
        .join("screening-terms")
        .join(authorization.to_string())
}

pub fn dispatch(lab: &Network, host: &Wallet, caller: &Caller, get: Get) -> Result<Delivery> {
    dispatch_with_telemetry(lab, host, caller, get, false)
}
pub fn dispatch_with_telemetry(
    lab: &Network,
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
    let market = archive.market();
    let at = now()?;
    let blocks = get
        .addresses
        .iter()
        .map(|&hash| market.local_block(hash, at))
        .collect::<Result<Vec<_>>>()?;
    let entries = blocks
        .iter()
        .enumerate()
        .map(|(i, b)| Entry {
            position: i as u32,
            bytes: b.len() as u32,
            coverage: None,
        })
        .collect();
    let sent = host.sign(Report {
        request: reference,
        side: Side::Sent,
        entries,
    })?;
    let history_events = ledger::commit(lab, host, terms.allowance, get.order, &sent)?;
    let decision = DispatchTiming {
        history_events,
        decision_us: u64::try_from(start.elapsed().as_micros())?,
        blocks: blocks.len(),
        bytes: blocks.iter().map(Vec::len).sum(),
    };
    Ok(Delivery {
        decision: measure.then_some(decision),
        blocks,
        sent,
    })
}

pub fn file(
    lab: &Network,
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
    const SCHEMA: &'static str = "metering/dispatch-filing/1";
}

pub fn file_dispatch(
    lab: &Network,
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
}

pub fn file_dispatches(
    lab: &Network,
    host: &Wallet,
    authorization: Option<Address>,
    peer: &[std::ffi::OsString],
) -> Result<DispatchFilings> {
    let rows = ledger::reports(lab, host, authorization)?;
    let clearer = lab.attachment.role("clearer")?;
    let filed = with_channel(
        peer,
        lab.attachment.role("network")?.id,
        host,
        clearer,
        "clearing/1",
        |c| {
            rows.into_iter()
                .map(|(order, sent)| {
                    let auth = order.body.authorization;
                    let terms: Signed<Terms> = store::load(&archived_terms(lab, host, auth))?;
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
    Ok(DispatchFilings { filed })
}

/// The metered screening subset shared by the general lab endpoint and
/// the local screening adapter. Each caller is still bound to its circuit.
pub fn handle(
    lab: &Network,
    role: &str,
    service: &Wallet,
    caller: &Caller,
    request: Request,
    measure_archive: bool,
) -> Result<serde_json::Value> {
    Ok(match (role, request) {
        ("archive" | "archive-b", Request::StreamBalance { terms }) => {
            serde_json::to_value(balance(lab, service, caller, &terms)?)?
        }
        ("clearer", Request::ClearDelivery(e)) => {
            let viewer = caller.for_service(service.credential(), Pattern::Command)?;
            ensure!(
                viewer.id == e.order.request.issuer.id,
                "filing for another viewer"
            );
            serde_json::to_value(e.clear_as(lab, service)?)?
        }
        ("clearer", Request::FileDispatch(data)) => {
            let (terms, order, report) = *data;
            serde_json::to_value(file_dispatch(lab, service, caller, terms, order, report)?)?
        }
        ("archive" | "archive-b", Request::StreamGet(get)) => serde_json::to_value(
            dispatch_with_telemetry(lab, service, caller, *get, measure_archive)?,
        )?,
        ("clearer", Request::StreamAccount(data)) => {
            let (terms, evidence) = *data;
            serde_json::to_value(file(lab, service, caller, terms, evidence)?)?
        }
        ("collection", Request::StreamShare { root, grant }) => {
            let publisher = lab.directory()?.credential(grant.issuer.id)?;
            serde_json::to_value(
                screening::access::KeyDesk::at(&lab.providers, service.credential(), publisher)
                    .issue(caller, root, &grant, now()?)?,
            )?
        }
        _ => anyhow::bail!("operation outside selected service"),
    })
}
