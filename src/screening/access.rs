//! A publisher can entrust reissuance of a private share to a surviving service.
use crate::{
    archive::Share,
    circuit::{Caller, Pattern},
    crypto::{Address, Credential, Id, Signed, Statement},
    sharing::install_or_compare,
    store::{Aggregate, Stream},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Membership {
    pub service: Credential,
    pub member: Id,
    pub release: Address,
    pub through: u64,
}
impl Statement for Membership {
    const SCHEMA: &'static str = "screening/issue-member-share/1";
}

#[derive(Default)]
struct Withdrawals(std::collections::BTreeSet<Address>);
impl Aggregate for Withdrawals {
    type Event = Address;
    fn apply(&mut self, withdrawn: &Address) {
        self.0.insert(*withdrawn);
    }
}

pub struct KeyDesk {
    service: Credential,
    publisher: Credential,
    directory: PathBuf,
}
impl KeyDesk {
    pub fn at(root: &Path, service: Credential, publisher: Credential) -> Self {
        Self {
            service,
            publisher,
            directory: root
                .join(service.id.to_string())
                .join("member-shares")
                .join(publisher.id.to_string()),
        }
    }
    pub fn deposit(&self, caller: &Caller, share: &Share) -> Result<()> {
        ensure!(
            caller.for_service(self.service, Pattern::Command)? == self.publisher,
            "publisher required"
        );
        fs::create_dir_all(&self.directory)?;
        let path = self.directory.join(share.root.to_string());
        let bytes = serde_json::to_vec(share)?;
        install_or_compare(&path, &bytes)
    }
    fn withdrawals(&self) -> Stream<Withdrawals> {
        Stream::new(self.directory.join("withdrawals"))
    }

    pub fn withdraw(&self, caller: &Caller, grant: &Signed<Membership>) -> Result<()> {
        ensure!(
            caller.for_service(self.service, Pattern::Command)? == self.publisher,
            "publisher required"
        );
        grant.verify(self.publisher)?;
        ensure!(grant.body.service == self.service, "wrong key service");
        let reference = grant.reference()?;
        self.withdrawals()
            .decide(|state, _| Ok(((!state.0.contains(&reference)).then_some(reference), ())))
    }

    pub fn issue(
        &self,
        caller: &Caller,
        root: Address,
        grant: &Signed<Membership>,
        now: u64,
    ) -> Result<Share> {
        let actor = caller.for_service(self.service, Pattern::Query)?;
        grant.verify(self.publisher)?;
        let g = &grant.body;
        ensure!(
            g.member == actor.id
                && g.release == root
                && g.service == self.service
                && now <= g.through,
            "membership does not cover this request"
        );
        ensure!(
            !self.withdrawals().state()?.0.contains(&grant.reference()?),
            "key authority withdrawn"
        );
        let share: Share =
            serde_json::from_slice(&fs::read(self.directory.join(root.to_string()))?)?;
        ensure!(share.root == root, "key desk inventory mismatch");
        Ok(share)
    }
}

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
    use crate::{archive::unpack, reader::with_channel, sharing::Request};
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
    lab: &crate::lab::Lab,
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
