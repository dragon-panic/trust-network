//! A publisher can entrust reissuance of a private share to a surviving service.
pub mod community;
use anyhow::{Result, ensure};
use protocol::authorization::RevocationReceipt;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};
use {
    circuit::{Caller, Pattern},
    crypto::{Address, Credential, Id, Signed, Statement},
    objects::Share,
    store::install_or_compare,
    store::{Aggregate, Stream},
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

    pub fn withdraw(
        &self,
        service: &crypto::Wallet,
        caller: &Caller,
        grant: &Signed<Membership>,
    ) -> Result<Signed<RevocationReceipt>> {
        ensure!(
            service.credential() == self.service,
            "wrong key desk signer"
        );
        ensure!(
            caller.for_service(self.service, Pattern::Command)? == self.publisher,
            "publisher required"
        );
        grant.verify(self.publisher)?;
        ensure!(grant.body.service == self.service, "wrong key service");
        let reference = grant.reference()?;
        self.withdrawals()
            .decide(|state, _| Ok(((!state.0.contains(&reference)).then_some(reference), ())))?;
        RevocationReceipt::sign(service, "keydesk/1", reference)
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
