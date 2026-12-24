//! Public descriptors share the conditional record store with private collections.
pub mod collections;
pub mod group;

use anyhow::{Context, Result, ensure};
use collections::Collections;
use crypto::{Credential, Id, Signed, Statement, Wallet};
pub use protocol::Descriptor;
use protocol::{
    resolution::{Lookup, Resolution},
    resources::{Request, Stored, Submission},
};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Publication {
    pub stored: Stored,
    pub descriptor: Signed<Descriptor>,
}

impl Publication {
    pub fn verify(&self, network: Credential, provider: Credential, subject: Id) -> Result<()> {
        let profile = &self.descriptor.body.profile;
        self.stored.verify(
            network,
            provider,
            Descriptor::item(subject, profile),
            Descriptor::SCHEMA,
        )?;
        let descriptor = Descriptor::open(
            &self.stored.record,
            self.stored.resolution.body.credential,
            profile,
        )?;
        ensure!(descriptor == self.descriptor, "unrelated descriptor");
        Ok(())
    }
}

pub struct IdentityData {
    root: PathBuf,
    pub authority: Credential,
    network: Credential,
}

impl IdentityData {
    pub fn at(root: &Path, authority: Credential, network: Credential) -> Self {
        Self {
            root: root.into(),
            authority,
            network,
        }
    }

    pub fn publish(
        &self,
        provider: &Wallet,
        submission: Submission,
        resolve: impl FnOnce(&Lookup) -> Result<Signed<Resolution>>,
    ) -> Result<()> {
        ensure!(
            provider.credential() == self.authority,
            "wrong IDS authority"
        );
        let subject = submission.record.issuer;
        ensure!(
            submission.record.body.item.collection.collection == subject.id,
            "expected public collection"
        );
        Collections::new(&self.root, provider, self.network).handle(
            subject,
            Request::Submit(Box::new(submission)),
            resolve,
        )?;
        Ok(())
    }

    pub fn find(&self, id: Id, profile: &str) -> Result<Option<Stored>> {
        collections::public_record(
            &self.root,
            self.authority,
            self.network,
            Descriptor::item(id, profile),
        )
    }

    pub fn publication(&self, id: Id, profile: &str) -> Result<Publication> {
        let stored = self.find(id, profile)?.context("no service descriptor")?;
        let descriptor =
            Descriptor::open(&stored.record, stored.resolution.body.credential, profile)?;
        Ok(Publication { stored, descriptor })
    }
}
