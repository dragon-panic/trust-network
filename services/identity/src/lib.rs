//! Two authorities. A network selects a locator. Its selected IDS associates
//! credentials with a GUID and hosts claims under their original signatures.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};
use {
    crypto::{Credential, Id, Signed, Wallet},
    store::{Aggregate, Stream},
};

pub use protocol::Descriptor;
#[derive(Serialize, Deserialize)]
pub enum IdentityEvent {
    CredentialAssociated(Credential),
    DescriptorPublished(Signed<Descriptor>),
}
#[derive(Default)]
struct IdentityState {
    current: BTreeMap<Id, Credential>,
    descriptors: BTreeMap<Id, Signed<Descriptor>>,
}
impl Aggregate for IdentityState {
    type Event = IdentityEvent;
    fn apply(&mut self, event: &IdentityEvent) {
        match event {
            IdentityEvent::CredentialAssociated(credential) => {
                self.current.insert(credential.id, *credential);
            }
            IdentityEvent::DescriptorPublished(claim) => {
                self.descriptors.insert(claim.issuer.id, claim.clone());
            }
        }
    }
}
pub struct IdentityData {
    pub authority: Credential,
    stream: Stream<IdentityState>,
}
impl IdentityData {
    pub fn at(root: &Path, authority: Credential) -> Self {
        Self {
            authority,
            stream: Stream::new(root.join(authority.id.to_string()).join("ids")),
        }
    }
    /// This provider's recovery rule requires its administrator and the
    /// expected current association. Other IDS operators may choose differently.
    pub fn associate(
        &self,
        admin: &Wallet,
        previous: Option<Credential>,
        next: Credential,
    ) -> Result<()> {
        ensure!(
            admin.credential() == self.authority,
            "IDS authority required"
        );
        self.stream.decide(|state, _| {
            ensure!(
                state.current.get(&next.id).copied() == previous,
                "credential association conflict"
            );
            Ok((Some(IdentityEvent::CredentialAssociated(next)), ()))
        })
    }
    pub fn credential(&self, id: Id) -> Result<Credential> {
        self.stream
            .state()?
            .current
            .get(&id)
            .copied()
            .context("unrecognized credential")
    }
    pub fn publish(&self, claim: Signed<Descriptor>) -> Result<()> {
        self.stream.decide(|state, _| {
            let credential = state
                .current
                .get(&claim.issuer.id)
                .context("unknown descriptor issuer")?;
            claim.verify(*credential)?;
            Ok((Some(IdentityEvent::DescriptorPublished(claim)), ()))
        })
    }
    pub fn descriptor(&self, id: Id) -> Result<Signed<Descriptor>> {
        self.stream
            .state()?
            .descriptors
            .remove(&id)
            .context("no service descriptor")
    }
}
