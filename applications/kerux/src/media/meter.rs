//! Independently signed observations of archive traffic under a bounded member offer.
use super::Playback;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{ChildStdin, ChildStdout},
};
use {
    circuit::Pattern,
    crypto::{self, Address, Id, Signed},
    runtime::Attachment,
    screening::{Batch, BlockProfile, Entry, Report, Side, Terms, access::Membership, list_digest},
    store::install_or_compare,
    transfer::Reader,
    transfer::Request,
    transport::Channel,
    transport::with_channel,
    types::now,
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
pub use transfer::meter::*;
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
            let order: Signed<Batch> = store::load(&path)?;
            order.verify(pass.terms.body.viewer)?;
            let receipt = receipts.join(format!("{}.json", order.reference()?));
            if receipt.try_exists()? {
                let evidence: Evidence = store::load(&receipt)?;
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

#[derive(Serialize, Deserialize)]
pub struct Status {
    pub archive: Signed<archive::DeliveryBalance>,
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
        let e: Evidence = store::load(&path)?;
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
