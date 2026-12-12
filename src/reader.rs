//! Independent reader. Its inputs are a wallet, public attachment, private
//! ticket and a transport command. It never opens the provider event store.
use crate::{
    archive::unpack,
    circuit::Pattern,
    clearing::{Evidence, Pickup, ReceiptBundle},
    crypto::{Address, Credential, Id, Signed, Wallet},
    lab::Attachment,
    orders::Completion,
    sharing::{Request, Ticket, install_or_compare, read_source},
    transport::Channel,
};
use anyhow::{Context, Result, ensure};
use serde::de::DeserializeOwned;
use std::{
    ffi::OsString,
    fs::File,
    path::Path,
    process::{ChildStdin, ChildStdout, Command, Stdio},
};

pub fn load<T: DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_reader(
        File::open(path).with_context(|| format!("opening {}", path.display()))?,
    )
    .with_context(|| format!("reading {}", path.display()))
}

pub struct Reader<'a> {
    pub attachment: &'a Attachment,
    pub wallet: &'a Wallet,
    pub peer: &'a [OsString],
}

impl Reader<'_> {
    pub(crate) fn with_service<T>(
        &self,
        role: &str,
        operation: impl FnOnce(&mut Channel<ChildStdout, ChildStdin>) -> Result<T>,
    ) -> Result<T> {
        with_channel(
            self.peer,
            self.attachment.role("network")?.id,
            self.wallet,
            self.attachment.role(role)?,
            operation,
        )
    }
    pub fn collect(
        &self,
        ticket: &Ticket,
        destination: &Path,
        receipt_path: &Path,
    ) -> Result<ReceiptBundle> {
        self.collect_at(ticket, destination, receipt_path, None)
    }
    pub fn collect_at(
        &self,
        ticket: &Ticket,
        destination: &Path,
        receipt_path: &Path,
        replica: Option<&crate::replica::Replica>,
    ) -> Result<ReceiptBundle> {
        ensure!(
            destination != receipt_path,
            "destination and receipt require different paths"
        );
        ticket.verify(self.attachment)?;
        let terms = &ticket.order.offer.body;
        let result: Signed<Completion> = self.with_service("runner", |channel| {
            channel.call(Pattern::Query, &Request::Collect(terms.order))
        })?;
        result.verify(self.attachment.role("runner")?)?;
        ensure!(
            result.body.order == terms.order
                && result.body.input == ticket.share.root
                && result.body.terms == ticket.order.offer.reference()?,
            "runner returned another order"
        );
        let bytes = if destination.try_exists()? {
            read_source(destination)?
        } else if let Some(replica) = replica {
            replica.read(self.wallet, ticket)?
        } else {
            self.with_service("archive", |channel| {
                unpack(&ticket.share, |address| {
                    channel.call(
                        Pattern::Command,
                        &Request::ReadBlock {
                            root: ticket.share.root,
                            address,
                        },
                    )
                })
            })?
        };
        ensure!(
            bytes.len() as u64 == result.body.output.bytes
                && Address::of(&bytes) == result.body.output.digest,
            "destination conflict or incorrect file"
        );
        install_or_compare(destination, &bytes)?;
        let pickup = Pickup::after_reading(self.wallet, &result, &bytes)?;
        let evidence = Evidence {
            order: ticket.order.clone(),
            reservation: ticket.reservation.clone(),
            completion: result,
            pickup,
        };
        let bundle: ReceiptBundle = self.with_service("clearer", |channel| {
            channel.call(
                Pattern::Command,
                &Request::Settle(Box::new(evidence.clone())),
            )
        })?;
        ensure!(
            bundle.evidence == evidence,
            "returned receipt identifies different evidence"
        );
        bundle.verify(self.attachment.parties()?)?;
        install_or_compare(receipt_path, &serde_json::to_vec_pretty(&bundle)?)?;
        Ok(bundle)
    }
}

pub(crate) fn with_channel<T>(
    peer: &[OsString],
    network: Id,
    wallet: &Wallet,
    service: Credential,
    operation: impl FnOnce(&mut Channel<ChildStdout, ChildStdin>) -> Result<T>,
) -> Result<T> {
    let (program, args) = peer
        .split_first()
        .context("missing provider transport command")?;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("starting provider transport")?;
    let result = (|| {
        let mut channel = Channel::connect(
            child.stdout.take().context("no provider output")?,
            child.stdin.take().context("no provider input")?,
            network,
            wallet,
            service,
        )?;
        operation(&mut channel)
    })();
    // Closing the pipes ends this session. Always reap the transport process.
    drop(child.stdin.take());
    drop(child.stdout.take());
    let status = child.wait()?;
    let value = result?;
    ensure!(status.success(), "provider transport exited with {status}");
    Ok(value)
}

/// Bound the entire probe, including introduction, stalled pipes and child exit.
/// GNU timeout supervises the transport's process group, including relay children.
pub(crate) fn probe<T>(
    reader: &Reader<'_>,
    service: Credential,
    request: &crate::sharing::Request,
) -> Result<T>
where
    T: DeserializeOwned,
{
    ensure!(!reader.peer.is_empty(), "missing transport command");
    let mut timed = vec![
        OsString::from("timeout"),
        "--kill-after=1s".into(),
        "3s".into(),
    ];
    timed.extend_from_slice(reader.peer);
    with_channel(
        &timed,
        reader.attachment.role("network")?.id,
        reader.wallet,
        service,
        |channel| channel.call(Pattern::Query, request),
    )
}
