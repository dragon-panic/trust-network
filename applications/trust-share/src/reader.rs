//! Independent reader. Its inputs are a wallet, public attachment, private
//! ticket and a transport command. It never opens the provider event store.
use crate::FileRoles;
use anyhow::{Result, ensure};
use std::path::Path;
use {
    crate::sharing::{Request, Ticket, install_or_compare, read_source},
    archive::unpack,
    circuit::Pattern,
    clearing::{Evidence, Pickup, ReceiptBundle},
    crypto::{Address, Signed},
    orders::Completion,
};

pub use store::load;
pub use transfer::Reader;
pub trait Collect {
    fn collect(
        &self,
        ticket: &Ticket,
        destination: &Path,
        receipt_path: &Path,
    ) -> Result<ReceiptBundle>;
    fn collect_at(
        &self,
        ticket: &Ticket,
        destination: &Path,
        receipt_path: &Path,
        replica: Option<&crate::replica::Replica>,
    ) -> Result<ReceiptBundle>;
}
impl Collect for Reader<'_> {
    fn collect(
        &self,
        ticket: &Ticket,
        destination: &Path,
        receipt_path: &Path,
    ) -> Result<ReceiptBundle> {
        self.collect_at(ticket, destination, receipt_path, None)
    }
    fn collect_at(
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
