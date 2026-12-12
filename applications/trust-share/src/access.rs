use anyhow::{Result, ensure};
use archive::Share;
use circuit::Pattern;
use crypto::{Address, Signed, Statement};
use screening::access::{KeyDesk, Membership};
use serde::{Deserialize, Serialize};
use std::path::Path;
/// A catalog can carry these exact public bytes after the original studio exits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub root: Address,
}
impl Statement for Release {
    const SCHEMA: &'static str = "screening/release/1";
}

pub fn collect(
    reader: &crate::reader::Reader<'_>,
    release: &Signed<Release>,
    membership: &Signed<Membership>,
) -> Result<Vec<u8>> {
    use {crate::sharing::Request, archive::unpack, transport::with_channel};
    let network = reader.attachment.role("network")?.id;
    release.verify(reader.attachment.role("mira")?)?;
    let root = release.body.root;
    let share: Share = with_channel(
        reader.peer,
        network,
        reader.wallet,
        reader.attachment.role("collection")?,
        |channel| {
            channel.call(
                Pattern::Query,
                &Request::MemberShare {
                    root,
                    grant: membership.clone(),
                },
            )
        },
    )?;
    ensure!(
        share.root == root,
        "key service returned a different release"
    );
    with_channel(
        reader.peer,
        network,
        reader.wallet,
        reader.attachment.role("archive")?,
        |channel| {
            unpack(&share, |address| {
                channel.call(Pattern::Command, &Request::ReadBlock { root, address })
            })
        },
    )
}

/// Provision the member named in an existing private ticket. Retrying recovers the same signed files.
pub fn publish_pass(
    lab: &runtime::Network,
    ticket: &crate::sharing::Ticket,
    release_path: &Path,
    grant_path: &Path,
) -> Result<()> {
    use crate::sharing::install_or_compare;
    ensure!(
        release_path != grant_path,
        "release and membership require different destinations"
    );
    ticket.verify(&lab.attachment)?;
    let owner = lab.wallet("mira")?;
    let service = lab.attachment.role("collection")?;
    let root = ticket.share.root;
    let desk = KeyDesk::at(&lab.providers, service, owner.credential());
    lab.call(
        &owner,
        "collection",
        Pattern::Command,
        &ticket.share,
        |_, caller, share| desk.deposit(caller, &share),
    )?;
    let release = owner.sign(Release { root })?;
    let grant = owner.sign(Membership {
        service,
        member: ticket.order.offer.body.collector.id,
        release: root,
        through: ticket
            .order
            .offer
            .body
            .pickup_until
            .min(ticket.inventory.body.through),
    })?;
    install_or_compare(release_path, &serde_json::to_vec(&release)?)?;
    install_or_compare(grant_path, &serde_json::to_vec(&grant)?)
}
