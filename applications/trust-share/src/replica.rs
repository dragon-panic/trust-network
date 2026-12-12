//! Operator-selected archive route. The ticket keeps its original issuer and share.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    ffi::OsString,
    path::Path,
    process::{ChildStdin, ChildStdout},
    time::Instant,
};
use {
    crate::sharing::{Request, Ticket, now},
    archive::{Inventory, MeasuredBlock, Purpose, unpack},
    circuit::Pattern,
    crypto::{Address, Credential, Id, Signed, Wallet},
    runtime::Network,
    store::atomic_write,
    transfer::archive_client::ArchiveClient,
    transport::Channel,
    transport::with_channel,
};

/// Trusted local configuration. A custody receipt cannot choose an executable or a trust anchor.
#[derive(Deserialize)]
pub struct Replica {
    network: Id,
    host: Credential,
    command: Vec<String>,
    retention: Signed<Inventory>,
}

#[derive(Default, Serialize)]
pub struct Transfer {
    circuits: u64,
    block_requests: u64,
    ciphertext_bytes: u64,
    archive_events_read: u64,
    archive_events_written: u64,
    verified_us: u128,
}
type Connection = Channel<ChildStdout, ChildStdin>;

impl Replica {
    pub fn check(&self, ticket: &Ticket) -> Result<()> {
        self.retention.verify(self.host)?;
        let new = &self.retention.body;
        let old = &ticket.inventory.body;
        ensure!(
            new.root == ticket.share.root
                && new.owner == old.owner
                && new.blocks == old.blocks
                && new.bytes == old.bytes
                && new.through >= now()?,
            "incompatible or expired archive custody"
        );
        Ok(())
    }
    fn connect<T>(
        &self,
        wallet: &Wallet,
        op: impl FnOnce(&mut Connection) -> Result<T>,
    ) -> Result<T> {
        let command: Vec<_> = self.command.iter().map(OsString::from).collect();
        with_channel(&command, self.network, wallet, self.host, op)
    }
    pub fn read(&self, wallet: &Wallet, ticket: &Ticket) -> Result<Vec<u8>> {
        self.check(ticket)?;
        let root = ticket.share.root;
        self.connect(wallet, |channel| {
            unpack(&ticket.share, |address| {
                channel.call(Pattern::Command, &Request::ReadBlock { root, address })
            })
        })
    }
    pub fn measure(
        &self,
        wallet: &Wallet,
        ticket: &Ticket,
        fresh: bool,
    ) -> Result<(Vec<u8>, Transfer)> {
        self.check(ticket)?;
        let start = Instant::now();
        let mut counts = Transfer::default();
        let root = ticket.share.root;
        let mut fetch = |channel: &mut Connection, address| -> Result<Vec<u8>> {
            let result: MeasuredBlock = channel.call(
                Pattern::Command,
                &Request::ReadBlockMeasured { root, address },
            )?;
            counts.block_requests += 1;
            counts.ciphertext_bytes += result.block.len() as u64;
            counts.archive_events_read += result.events_read;
            counts.archive_events_written += result.events_written;
            Ok(result.block)
        };
        let bytes = if fresh {
            unpack(&ticket.share, |address| {
                counts.circuits += 1;
                self.connect(wallet, |c| fetch(c, address))
            })?
        } else {
            counts.circuits = 1;
            self.connect(wallet, |c| {
                unpack(&ticket.share, |address| fetch(c, address))
            })?
        };
        ensure!(
            Address::of(&bytes) == ticket.source_digest,
            "source digest mismatch"
        );
        counts.verified_us = start.elapsed().as_micros();
        Ok((bytes, counts))
    }
}

pub fn export(lab: &Network, ticket: &Ticket, reader: &Wallet, path: &Path) -> Result<()> {
    ticket.verify(&lab.attachment)?;
    let host = lab.wallet("archive")?;
    let client = ArchiveClient {
        network: lab,
        host: &host,
    };
    let blocks = client.read(
        reader,
        ticket.share.root,
        Purpose::Retrieval,
        now()?,
        |get| {
            ticket
                .inventory
                .body
                .blocks
                .iter()
                .copied()
                .map(get)
                .collect::<Result<Vec<_>>>()
        },
    )?;
    let package = serde_json::json!({"inventory":ticket.inventory,"blocks":blocks});
    atomic_write(path, &serde_json::to_vec(&package)?)
}
