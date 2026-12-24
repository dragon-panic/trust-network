//! The publisher files a receipt and grants access to one item.
//! The observer uses its own wallet and only the selected inventory.
use crate::sharing::Ticket;
use anyhow::{Result, ensure};
use archive::Inventory;
use audit::{Audit, sample_inventory};
use crypto::{Address, Id, Signed, Statement};
use protocol::{
    authorization::{Grant, Rights},
    resources::{Collection, Content, Definition, Record, Target},
};
use service_host::Network;
use std::{path::Path, time::Instant};
use transfer::Reader;

fn inventories(owner: Id) -> Collection {
    Collection::named(owner, "cas/inventories/1")
}

pub fn prepare(lab: &Network, ticket: &Ticket, path: &Path) -> Result<Address> {
    ticket.verify(&lab.attachment)?;
    let signed = &ticket.inventory;
    let digest = signed.reference()?;
    let owner = lab.wallet("mira")?;
    let auditor = lab.attachment.role("auditor")?.id;
    let ids = lab.wallet("ids")?;
    let collection = inventories(owner.id());
    let placement = lab
        .directory()?
        .placement(owner.id(), collection.collection)?;
    ensure!(
        placement.locator.ids == ids.credential(),
        "wrong inventory provider"
    );
    let item = collection.item(digest);
    let target = Target::Item(item);
    let issuance = Id::for_obligation(digest);
    let through = signed.body.inventory.through;
    let bytes = serde_json::to_vec(signed)?;
    let filing = owner.sign(Record {
        item,
        schema: Inventory::SCHEMA.into(),
        revision: 1,
        content: Content::Value(bytes.clone()),
    })?;
    Record::verify(&filing, owner.credential(), item, Inventory::SCHEMA)?;
    store::install_or_compare(path, &bytes)?;
    lab.session(&owner, &ids, "ids/2", |c| {
        let mut client = service_host::resource_client(lab, &ids, c)?;
        client.define(Definition {
            metadata: Default::default(),
            collection,
            schemas: vec![Inventory::SCHEMA.into()],
        })?;
        client.submit(placement.revision, filing)?;
        client.grant(
            target,
            owner.sign(Grant {
                issuance,
                network: lab.attachment.role("network")?,
                subject: auditor.into(),
                service: ids.id(),
                profile: "ids/2".into(),
                scope: target.scope()?,
                rights: Rights::Direct(vec![target.read()]),
                through,
            })?,
        )?;
        Ok(())
    })?;
    Ok(digest)
}

pub fn from_ids(reader: &Reader<'_>, digest: Address) -> Result<Signed<Inventory>> {
    let network = reader.attachment.role("network")?;
    let ids = reader.attachment.role("ids")?;
    let owner = reader.attachment.role("mira")?.id;
    let item = inventories(owner).item(digest);
    let stored = reader.with_service("ids", |channel| {
        client::resource_channel(network, ids, channel).read(item, Inventory::SCHEMA)
    })?;
    let Content::Value(bytes) = &stored.record.body.content else {
        anyhow::bail!("missing inventory bytes")
    };
    let signed: Signed<Inventory> = serde_json::from_slice(bytes)?;
    signed.verify(reader.attachment.role("archive")?)?;
    ensure!(
        signed.body.inventory.customer == owner && signed.reference()? == digest,
        "wrong filed inventory"
    );
    Ok(signed)
}

pub fn sample(
    reader: &Reader<'_>,
    signed: &Signed<Inventory>,
    count: usize,
    deadline: u64,
) -> Result<Signed<Audit>> {
    let host = reader.attachment.role("archive")?;
    signed.verify(host)?;
    ensure!(
        signed.body.inventory.bytes()? == signed.body.bytes
            && (1..=signed.body.inventory.blocks.len()).contains(&count),
        "invalid audit sample size"
    );
    let start = types::now()?;
    ensure!(
        start <= deadline && deadline <= signed.body.inventory.through,
        "deadline outside retention"
    );
    let timer = Instant::now();
    reader.with_service("archive", |channel| {
        let mut buyer = market::channel(reader.wallet.id(), host, channel);
        sample_inventory(
            reader.wallet,
            host,
            signed,
            count,
            deadline,
            |address| buyer.buy(address),
            || start + timer.elapsed().as_secs(),
        )
    })
}
