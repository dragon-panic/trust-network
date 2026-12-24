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
    crate::sharing::{Ticket, now},
    archive::Inventory,
    crypto::{Address, Credential, Signed, Wallet},
    objects::unpack,
    service_host::Network,
    store::atomic_write,
    transfer::archive_client::ArchiveClient,
    transport::Channel,
    transport::with_channel,
};

/// Trusted local configuration. A custody receipt cannot choose an executable or a trust anchor.
#[derive(Deserialize)]
pub struct Replica {
    network: Credential,
    host: Credential,
    command: Vec<String>,
    retention: Signed<Inventory>,
}

#[derive(Default, Serialize)]
pub struct Transfer {
    circuits: u64,
    block_requests: u64,
    ciphertext_bytes: u64,
    verified_us: u128,
}
type Connection = Channel<ChildStdout, ChildStdin>;

impl Replica {
    pub fn check(&self, ticket: &Ticket) -> Result<()> {
        self.retention.verify(self.host)?;
        let new = &self.retention.body;
        let old = &ticket.inventory.body;
        ensure!(
            new.inventory.block(ticket.share.root).is_ok()
                && new.inventory.customer == old.inventory.customer
                && new.inventory.blocks == old.inventory.blocks
                && new.bytes == old.bytes
                && new.inventory.through >= now()?,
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
        with_channel(
            &command,
            self.network,
            wallet,
            self.host,
            "content-archive/3",
            op,
        )
    }
    pub fn read(&self, wallet: &Wallet, ticket: &Ticket) -> Result<Vec<u8>> {
        self.check(ticket)?;
        self.connect(wallet, |channel| {
            let mut buyer = market::channel(wallet.id(), self.host, channel);
            unpack(&ticket.share, |address| buyer.buy(address))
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
        let mut fetch = |channel: &mut Connection, address| -> Result<Vec<u8>> {
            let block = market::channel(wallet.id(), self.host, channel).buy(address)?;
            counts.block_requests += 1;
            counts.ciphertext_bytes += block.len() as u64;
            Ok(block)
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
    let blocks = client.read(reader, now()?, |get| {
        ticket
            .inventory
            .body
            .inventory
            .blocks
            .iter()
            .map(|b| b.hash)
            .map(get)
            .collect::<Result<Vec<_>>>()
    })?;
    let package = serde_json::json!({"inventory":ticket.inventory,"blocks":blocks});
    atomic_write(path, &serde_json::to_vec(&package)?)
}
