//! The file-sharing application. A client outbox keeps the same order, exact
//! ciphertext and signed terms across retries of a partially completed share.
use crate::FileRoles;
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::{ffi::OsStrExt, fs::OpenOptionsExt},
    path::Path,
};
use {
    archive::{Archive, DeliveryGrant, Inventory, MAX_FILE, Parcel, Purpose, Share, pack},
    circuit::Pattern,
    clearing::{Clearinghouse, ReceiptBundle},
    collection::{Collection, Edition},
    crypto::{Address, Id, Signed},
    orders::{
        Acceptance, Grant, HistoricalAuthority, OrderId, OrderRecord, Price, Terms,
        historical_authority,
    },
    payment::{Funding, Payment},
    runner::Function,
    runtime::{Attachment, Network},
    store::atomic_write,
    transfer::archive_client::ArchiveClient,
};

pub use store::install_or_compare;
pub use transfer::Request;
pub use types::now;
pub fn read_source(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .with_context(|| format!("opening {}", path.display()))?
        .take(MAX_FILE as u64 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= MAX_FILE,
        "file exceeds the 16 MiB profile limit"
    );
    Ok(bytes)
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Ticket {
    pub network: Id,
    pub share: Share,
    pub source_digest: Address,
    pub inventory: Signed<Inventory>,
    pub order: OrderRecord,
    pub reservation: Signed<Funding>,
}

impl Ticket {
    pub fn verify(&self, attachment: &Attachment) -> Result<()> {
        let pins = attachment.parties()?;
        ensure!(
            self.network == attachment.role("network")?.id,
            "wrong network for ticket"
        );
        self.inventory.verify(attachment.role("archive")?)?;
        self.reservation.verify(pins.custodian)?;
        let record = &self.order;
        ensure!(
            historical_authority(
                &record.offer,
                &record.grant,
                &record.acceptance,
                Some(&record.recorded),
                pins.runner,
                pins.owner
            )? == HistoricalAuthority::Established,
            "missing order authority"
        );
        let terms = &record.offer.body;
        ensure!(
            terms.custodian == pins.custodian
                && terms.clearer == pins.clearer
                && self.inventory.body.owner == pins.owner.id
                && self.inventory.body.root == self.share.root
                && terms.input == self.share.root
                && self.inventory.body.blocks.contains(&self.share.root)
                && self.inventory.body.through >= terms.pickup_until
                && self.reservation.body == Funding::for_offer(&record.offer)?,
            "ticket refers to incompatible agreements"
        );
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Draft {
    network: Id,
    source_digest: Address,
    share: Share,
    parcel: Parcel,
    offer: Signed<Terms>,
    grant: Signed<Grant>,
    acceptance: Signed<Acceptance>,
}

impl Draft {
    fn prepare(lab: &Network, bytes: &[u8], recipient: &str, time: u64) -> Result<Self> {
        let owner = lab.wallet("mira")?;
        let delegate = lab.wallet("jo")?;
        let runner = lab.wallet("runner")?;
        let collector = lab.attachment.role(recipient)?;
        let (share, parcel) = pack(bytes)?;
        let terms = Terms {
            order: OrderId {
                production: owner.id(),
                reference: Id::new()?,
            },
            collection: Id::new()?,
            input: share.root,
            function: "file-inspection/1".into(),
            owner: owner.credential(),
            collector,
            clearer: lab.attachment.role("clearer")?,
            custodian: lab.attachment.role("payment")?,
            arbiter: lab.attachment.role("arbiter")?,
            price: Price::PerKiB(2),
            max_kib: (bytes.len() as u64).div_ceil(1024).max(60),
            retry_until: time + 86_400,
            pickup_until: time + 7 * 86_400,
        };
        let grant = owner.sign(Grant {
            runner: runner.id(),
            delegate: delegate.credential(),
            collection: terms.collection,
            input: Some(share.root),
            max_fee: terms.cap()?,
            total_budget: terms.cap()?,
            through: terms.retry_until,
        })?;
        let offer = Function::at(&lab.providers, &runner).offer(terms)?;
        let acceptance = delegate.sign(Acceptance {
            offer: offer.reference()?,
        })?;
        Ok(Self {
            network: lab.attachment.role("network")?.id,
            source_digest: Address::of(bytes),
            share,
            parcel,
            offer,
            grant,
            acceptance,
        })
    }

    fn commit(&self, lab: &Network, time: u64) -> Result<Ticket> {
        let owner = lab.wallet("mira")?;
        let delegate = lab.wallet("jo")?;
        let host = lab.wallet("archive")?;
        let runner = lab.wallet("runner")?;
        let archive = ArchiveClient {
            network: lab,
            host: &host,
        };
        let terms = &self.offer.body;
        ensure!(
            time <= terms.retry_until,
            "the saved upload retry period has expired"
        );

        let inventory = archive.retain(&owner, &self.parcel, terms.pickup_until, time)?;
        for (reader, purpose, budget) in [
            (runner.id(), Purpose::Retrieval, inventory.body.bytes * 3),
            (
                terms.collector.id,
                Purpose::Retrieval,
                inventory.body.bytes * 3,
            ),
            (owner.id(), Purpose::Audit, (archive::BLOCK + 40) as u64),
        ] {
            archive.grant(
                &owner,
                &DeliveryGrant {
                    reference: Some(terms.order.reference),
                    root: self.share.root,
                    reader,
                    purpose,
                    through: terms.pickup_until,
                    byte_limit: budget,
                },
            )?;
        }
        let release = owner.sign(Edition {
            collection: terms.collection,
            revision: 1,
            previous: None,
            root: self.share.root,
        })?;
        lab.call(
            &owner,
            "collection",
            Pattern::Command,
            &release,
            |s, c, edition| {
                Collection::at(
                    &lab.providers,
                    s.credential(),
                    owner.credential(),
                    terms.collection,
                )
                .publish(c, edition)
            },
        )?;
        let funding = Funding::for_offer(&self.offer)?;
        let reservation = lab.call(
            &owner,
            "payment",
            Pattern::Command,
            &funding,
            |s, c, req| Payment::at(&lab.providers, s).reserve(c, req, time),
        )?;
        let grant = lab.call(
            &owner,
            "runner",
            Pattern::Command,
            &self.grant,
            |s, c, g| Function::at(&lab.providers, s).grant(c, g),
        )?;
        let order = lab.call(
            &delegate,
            "runner",
            Pattern::Command,
            &(self.offer.clone(), self.acceptance.clone(), grant),
            |s, c, (offer, acceptance, grant)| {
                Function::at(&lab.providers, s).accept(c, offer, acceptance, grant, time)
            },
        )?;
        let completion = archive.read(
            &runner,
            self.share.root,
            Purpose::Retrieval,
            time,
            |fetch| Function::at(&lab.providers, &runner).execute(terms.order, &self.share, fetch),
        )?;
        ensure!(
            completion.body.output.digest == self.source_digest,
            "inspection disagrees with source"
        );
        Ok(Ticket {
            network: self.network,
            share: self.share.clone(),
            source_digest: self.source_digest,
            inventory,
            order,
            reservation,
        })
    }
}

pub fn publish(lab: &Network, input: &Path, ticket_path: &Path, recipient: &str) -> Result<Ticket> {
    ensure!(
        matches!(recipient, "mira" | "jo" | "reader" | "observer"),
        "choose an attached participant as recipient"
    );
    let bytes = read_source(input)?;
    let digest = Address::of(&bytes);
    let collector = lab.attachment.role(recipient)?;
    let parent = ticket_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let absolute = parent
        .canonicalize()?
        .join(ticket_path.file_name().context("ticket needs a filename")?);
    let key = Address::of(absolute.as_os_str().as_bytes());
    let outbox = lab.path.join("outbox");
    fs::create_dir_all(&outbox)?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .open(outbox.join(format!("{key}.lock")))?;
    lock.lock()?;
    let prepared = outbox.join(format!("{key}.json"));

    if ticket_path.try_exists()? {
        let ticket: Ticket = serde_json::from_reader(File::open(ticket_path)?)
            .context("ticket conflict with an existing file")?;
        ticket.verify(&lab.attachment)?;
        ensure!(
            ticket.source_digest == digest && ticket.order.offer.body.collector == collector,
            "ticket conflict"
        );
        if prepared.try_exists()? {
            fs::remove_file(prepared)?;
        }
        return Ok(ticket);
    }
    let time = now()?;
    let draft: Draft = if prepared.try_exists()? {
        serde_json::from_reader(File::open(&prepared)?)?
    } else {
        let draft = Draft::prepare(lab, &bytes, recipient, time)?;
        atomic_write(&prepared, &serde_json::to_vec(&draft)?)?;
        draft
    };
    ensure!(
        draft.network == lab.attachment.role("network")?.id
            && draft.source_digest == digest
            && draft.offer.body.collector == collector,
        "ticket conflict with an unfinished upload"
    );
    let ticket = draft.commit(lab, time)?;
    ticket.verify(&lab.attachment)?;
    atomic_write(ticket_path, &serde_json::to_vec_pretty(&ticket)?)?;
    fs::remove_file(prepared)?;
    Ok(ticket)
}

pub fn serve(lab: &Network, input: impl Read, output: impl Write) -> Result<()> {
    serve_with_telemetry(lab, input, output, false)
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Incoming {
    Transfer(Box<Request>),
    Resources(Box<protocol::resources::Request>),
}

pub fn serve_with_telemetry(
    lab: &Network,
    input: impl Read,
    output: impl Write,
    measure_archive: bool,
) -> Result<()> {
    runtime::endpoint::serve(
        lab,
        input,
        output,
        &[
            "archive",
            "archive-b",
            "runner",
            "clearer",
            "collection",
            "ids",
        ],
        |role, service, caller, request| {
            let request = match request {
                Incoming::Resources(message) if role == "ids" => {
                    let reply = runtime::endpoint::resources(lab, service, caller, *message)?;
                    return Ok(serde_json::to_value(reply)?);
                }
                Incoming::Transfer(request) => *request,
                _ => bail!("operation outside selected service"),
            };
            let time = now()?;
            let result: Value = match (role, request) {
                ("archive" | "archive-b", Request::StreamBalance { root, terms }) => {
                    terms.verify(lab.attachment.role("clearer")?)?;
                    ensure!(
                        terms.body.providers.contains(&service.credential()),
                        "archive outside screening"
                    );
                    serde_json::to_value(Archive::at(&lab.providers, service).balance(
                        caller,
                        root,
                        terms.reference()?,
                        terms.body.viewer,
                        now,
                    )?)?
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
                    serde_json::to_value(transfer::meter::file_dispatch(
                        lab, service, caller, terms, order, report,
                    )?)?
                }
                ("archive" | "archive-b", Request::StreamGet(get)) => {
                    serde_json::to_value(transfer::meter::dispatch_with_telemetry(
                        lab,
                        service,
                        caller,
                        *get,
                        measure_archive,
                    )?)?
                }
                ("clearer", Request::StreamAccount(data)) => {
                    let (terms, evidence) = *data;
                    serde_json::to_value(transfer::meter::file(
                        lab, service, caller, terms, evidence,
                    )?)?
                }
                ("collection", Request::StreamShare { root, grant }) => {
                    let publisher = lab.directory()?.credential(grant.issuer.id)?;
                    serde_json::to_value(
                        screening::access::KeyDesk::at(
                            &lab.providers,
                            service.credential(),
                            publisher,
                        )
                        .issue(caller, root, &grant, time)?,
                    )?
                }
                ("collection", Request::MemberShare { root, grant }) => serde_json::to_value(
                    screening::access::KeyDesk::at(
                        &lab.providers,
                        service.credential(),
                        lab.attachment.role("mira")?,
                    )
                    .issue(caller, root, &grant, time)?,
                )?,
                ("runner", Request::Collect(order)) => serde_json::to_value(
                    Function::at(&lab.providers, service).collect(caller, order, time)?,
                )?,
                ("archive" | "archive-b", Request::AuditBlock { root, address }) => {
                    serde_json::to_value(
                        Archive::at(&lab.providers, service)
                            .dispatch(caller, root, address, Purpose::Audit, now)?
                            .block,
                    )?
                }
                ("archive" | "archive-b", Request::ReadBlock { root, address }) => {
                    serde_json::to_value(
                        Archive::at(&lab.providers, service)
                            .dispatch(caller, root, address, Purpose::Retrieval, now)?
                            .block,
                    )?
                }
                ("archive" | "archive-b", Request::ReadBlockMeasured { root, address }) => {
                    serde_json::to_value(Archive::at(&lab.providers, service).dispatch(
                        caller,
                        root,
                        address,
                        Purpose::Retrieval,
                        now,
                    )?)?
                }
                ("archive" | "archive-b", Request::GrantDelivery(grant)) => {
                    Archive::at(&lab.providers, service).authorize(caller, grant)?;
                    Value::Null
                }
                ("archive" | "archive-b", Request::RevokeDelivery(grant)) => {
                    Archive::at(&lab.providers, service).revoke(caller, &grant)?;
                    Value::Null
                }
                ("clearer", Request::Settle(evidence)) => {
                    let settlement =
                        Clearinghouse::at(&lab.providers, service, lab.attachment.parties()?)
                            .assess(caller, (*evidence).clone())?;
                    let execution = lab.call(
                        service,
                        "payment",
                        Pattern::Command,
                        &settlement.instruction,
                        |s, c, instruction| {
                            Payment::at(&lab.providers, s).post(c, instruction, time)
                        },
                    )?;
                    serde_json::to_value(ReceiptBundle {
                        evidence: *evidence,
                        settlement,
                        execution,
                    })?
                }
                _ => bail!("operation outside selected service"),
            };
            Ok(result)
        },
    )
}

pub fn status(lab: &Network) -> Result<Value> {
    let cashier = lab.wallet("payment")?;
    let accounts = Payment::at(&lab.providers, &cashier);
    Ok(serde_json::json!({
        "production": accounts.balance(lab.attachment.role("mira")?.id)?,
        "runner": accounts.balance(lab.attachment.role("runner")?.id)?,
        "archive": Archive::at(&lab.providers, &lab.wallet("archive")?).traffic()?,
        "jobs": Function::at(&lab.providers, &lab.wallet("runner")?).count()?,
    }))
}

/// Mira's retention terms include a separate, bounded bandwidth allowance for audits.
pub fn audit(lab: &Network, ticket: &Ticket) -> Result<Signed<audit::Audit>> {
    use std::time::Instant;
    ticket.verify(&lab.attachment)?;
    let owner = lab.wallet("mira")?;
    let host = lab.wallet("archive")?;
    let start = now()?;
    let timer = Instant::now();
    ArchiveClient {
        network: lab,
        host: &host,
    }
    .read(&owner, ticket.share.root, Purpose::Audit, start, |fetch| {
        audit::sample_inventory(
            &owner,
            host.credential(),
            &ticket.inventory,
            1,
            start + 5,
            fetch,
            || start + timer.elapsed().as_secs(),
        )
    })
}
