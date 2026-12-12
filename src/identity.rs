//! Two authorities. A network selects a locator. Its selected IDS associates
//! credentials with a GUID and hosts claims under their original signatures.
use crate::{
    crypto::{Credential, Id, Signed, Statement, Wallet},
    store::{Aggregate, Stream},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Locator {
    pub ids: Credential,
    pub access_point: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub subject: Id,
    pub locator: Locator,
    pub revision: u64,
}
impl Statement for Binding {
    const SCHEMA: &'static str = "irs/binding/1";
}

#[derive(Serialize, Deserialize)]
pub enum DirectoryEvent {
    Assigned(Signed<Binding>),
    Recognized(Signed<Binding>),
    RecognitionWithdrawn { source: Id, subject: Id },
}
#[derive(Default)]
struct DirectoryState {
    local: BTreeMap<Id, Signed<Binding>>,
    foreign: BTreeMap<(Id, Id), Signed<Binding>>,
}
impl Aggregate for DirectoryState {
    type Event = DirectoryEvent;
    fn apply(&mut self, event: &DirectoryEvent) {
        match event {
            DirectoryEvent::Assigned(record) => {
                self.local.insert(record.body.subject, record.clone());
            }
            DirectoryEvent::Recognized(record) => {
                self.foreign
                    .insert((record.issuer.id, record.body.subject), record.clone());
            }
            DirectoryEvent::RecognitionWithdrawn { source, subject } => {
                self.foreign.remove(&(*source, *subject));
            }
        }
    }
}

pub struct Directory {
    pub authority: Credential,
    stream: Stream<DirectoryState>,
}
impl Directory {
    pub fn attach(root: &Path, anchor: Credential) -> Self {
        Self {
            authority: anchor,
            stream: Stream::new(root.join(anchor.id.to_string()).join("irs")),
        }
    }
    pub fn assign(
        &self,
        admin: &Wallet,
        subject: Id,
        previous: Option<&Locator>,
        locator: Locator,
    ) -> Result<Signed<Binding>> {
        ensure!(
            admin.credential() == self.authority,
            "directory authority required"
        );
        self.stream.decide(|state, revision| {
            let current = state.local.get(&subject).map(|r| &r.body.locator);
            ensure!(current == previous, "directory reassignment conflict");
            let record = admin.sign(Binding {
                subject,
                locator,
                revision: revision + 1,
            })?;
            Ok((Some(DirectoryEvent::Assigned(record.clone())), record))
        })
    }

    /// Recognition is an explicit local decision about one signed record.
    pub fn recognize(
        &self,
        admin: &Wallet,
        peer: Credential,
        record: Signed<Binding>,
    ) -> Result<()> {
        ensure!(
            admin.credential() == self.authority && peer.id != self.authority.id,
            "directory authority required"
        );
        record.verify(peer)?;
        self.stream.decide(|state, _| {
            if let Some(old) = state.foreign.get(&(peer.id, record.body.subject)) {
                if old == &record {
                    return Ok((None, ()));
                }
                ensure!(
                    old.body.revision < record.body.revision,
                    "stale or contradictory peer record"
                );
            }
            Ok((Some(DirectoryEvent::Recognized(record)), ()))
        })
    }
    pub fn withdraw(&self, admin: &Wallet, peer: Id, subject: Id) -> Result<()> {
        ensure!(
            admin.credential() == self.authority,
            "directory authority required"
        );
        self.stream.decide(|_, _| {
            Ok((
                Some(DirectoryEvent::RecognitionWithdrawn {
                    source: peer,
                    subject,
                }),
                (),
            ))
        })
    }
    pub fn local_record(&self, subject: Id) -> Result<Signed<Binding>> {
        let record = self
            .stream
            .state()?
            .local
            .remove(&subject)
            .context("no local directory record")?;
        record.verify(self.authority)?;
        Ok(record)
    }
    pub fn resolve(&self, subject: Id) -> Result<Locator> {
        let state = self.stream.state()?;
        let mut candidates = Vec::new();
        if let Some(record) = state.local.get(&subject) {
            record.verify(self.authority)?;
            candidates.push(&record.body.locator);
        }
        for ((_, id), record) in &state.foreign {
            if *id == subject {
                candidates.push(&record.body.locator);
            }
        }
        let first = candidates
            .first()
            .context("identity outside this directory's recognition")?;
        ensure!(
            candidates.iter().all(|item| item == first),
            "conflicting directory records"
        );
        Ok((*first).clone())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Descriptor {
    pub profile: String,
    pub description: String,
}
impl Statement for Descriptor {
    const SCHEMA: &'static str = "ids/descriptor/1";
}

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

pub fn resolve_credential(root: &Path, directory: &Directory, id: Id) -> Result<Credential> {
    let locator = directory.resolve(id)?;
    ensure!(
        locator.access_point == "local",
        "unavailable IDS access point"
    );
    IdentityData::at(root, locator.ids).credential(id)
}
