//! Publishing selects a current edition. A root always identifies its original
//! content. Readers can resume a subscription from the last observed revision.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use {
    circuit::Caller,
    crypto::{Address, Credential, Id, Signed, Statement},
    orders::Completion,
    protocol::{
        authorization::{Grant, Permission, RevocationReceipt, Revoke, Scope},
        profiles,
    },
    store::{Aggregate, Stream},
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edition {
    pub collection: Id,
    pub revision: u64,
    pub previous: Option<Address>,
    pub root: Address,
}
impl Statement for Edition {
    const SCHEMA: &'static str = "collection/release/1";
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadAccess {
    #[default]
    Admitted,
    Granted,
}

/// The owner's accepted decision. Revision counts changes to the mode,
/// starting at zero for the default, independently of edition revisions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReadAccessReceipt {
    pub owner: Id,
    pub collection: Id,
    pub operation: Id,
    pub access: ReadAccess,
    pub revision: u64,
}

#[derive(Serialize, Deserialize)]
enum PublicationEvent {
    EditionPublished(Signed<Edition>),
    InspectionAttached {
        revision: u64,
        completion: Address,
    },
    ReadAccessDecided(ReadAccessReceipt),
    Granted {
        reference: Address,
        grant: Box<Signed<Grant>>,
    },
    Revoked(Signed<Revoke>),
}
#[derive(Default)]
struct Publication {
    editions: Vec<Signed<Edition>>,
    inspections: BTreeSet<(u64, Address)>,
    read_access: ReadAccess,
    access_revision: u64,
    decisions: BTreeMap<Id, ReadAccessReceipt>,
    grants: BTreeMap<Address, Signed<Grant>>,
    revoked: BTreeSet<Address>,
}
impl Aggregate for Publication {
    type Event = PublicationEvent;
    fn apply(&mut self, event: &PublicationEvent) {
        match event {
            PublicationEvent::EditionPublished(edition) => self.editions.push(edition.clone()),
            PublicationEvent::InspectionAttached {
                revision,
                completion,
            } => {
                self.inspections.insert((*revision, *completion));
            }
            PublicationEvent::ReadAccessDecided(receipt) => {
                self.read_access = receipt.access;
                self.access_revision = receipt.revision;
                self.decisions.insert(receipt.operation, *receipt);
            }
            PublicationEvent::Granted { reference, grant } => {
                self.grants.insert(*reference, grant.as_ref().clone());
            }
            PublicationEvent::Revoked(claim) => {
                self.grants.remove(&claim.body.grant);
                self.revoked.insert(claim.body.grant);
            }
        }
    }
}
pub struct Collection {
    service: Credential,
    owner: Credential,
    id: Id,
    stream: Stream<Publication>,
}
impl Collection {
    pub fn at(root: &Path, service: Credential, owner: Credential, id: Id) -> Self {
        let path = root
            .join(service.id.to_string())
            .join("collections")
            .join(id.to_string());
        Self {
            service,
            owner,
            id,
            stream: Stream::new(path),
        }
    }
    fn scope(&self) -> Scope {
        Scope::Id("Collection".into(), self.id)
    }

    fn actor(&self, caller: &Caller, permission: &Permission) -> Result<Credential> {
        caller.for_capability(
            self.service,
            profiles::COLLECTION,
            permission,
            &self.scope(),
        )
    }

    fn owner_command(&self, caller: &Caller, command: &str) -> Result<()> {
        ensure!(
            self.actor(caller, &Permission::Command(command.into()))? == self.owner,
            "publisher authority required"
        );
        Ok(())
    }

    /// Choose one instruction ID per decision and keep it for every attempt.
    pub fn set_read_access(
        &self,
        caller: &Caller,
        operation: Id,
        access: ReadAccess,
    ) -> Result<ReadAccessReceipt> {
        self.owner_command(caller, "SetReadAccess")?;
        self.stream.decide(|s, _| {
            if let Some(receipt) = s.decisions.get(&operation) {
                ensure!(
                    receipt.owner == self.owner.id && receipt.access == access,
                    "read access instruction conflict"
                );
                return Ok((None, *receipt));
            }
            let receipt = ReadAccessReceipt {
                owner: self.owner.id,
                collection: self.id,
                operation,
                access,
                revision: s.access_revision + u64::from(s.read_access != access),
            };
            Ok((Some(PublicationEvent::ReadAccessDecided(receipt)), receipt))
        })
    }

    pub fn grant(&self, caller: &Caller, grant: Signed<Grant>) -> Result<Address> {
        self.owner_command(caller, "Grant")?;
        let profile = profiles::find(profiles::COLLECTION).context("missing collection profile")?;
        profile.verify_grant(&grant, self.owner, self.service.id, &self.scope())?;
        for permission in grant.body.rights.permissions() {
            if let Permission::Command(name) = permission {
                ensure!(
                    matches!(name.as_str(), profiles::PUBLISH | profiles::ATTACH),
                    "owner-only command"
                );
            }
        }
        let reference = grant.reference()?;
        self.stream.decide(|s, _| {
            ensure!(!s.revoked.contains(&reference), "grant revoked");
            ensure!(types::now()? <= grant.body.through, "grant expired");
            let event = (!s.grants.contains_key(&reference)).then(|| PublicationEvent::Granted {
                reference,
                grant: Box::new(grant),
            });
            Ok((event, reference))
        })
    }

    pub fn revoke(
        &self,
        service: &crypto::Wallet,
        caller: &Caller,
        claim: Signed<Revoke>,
    ) -> Result<Signed<RevocationReceipt>> {
        ensure!(
            service.credential() == self.service,
            "wrong collection signer"
        );
        let reference = claim.body.grant;
        self.owner_command(caller, "Revoke")?;
        claim.verify(self.owner)?;
        self.stream.decide(|s, _| {
            if s.revoked.contains(&claim.body.grant) {
                return Ok((None, ()));
            }
            ensure!(s.grants.contains_key(&claim.body.grant), "unknown grant");
            Ok((Some(PublicationEvent::Revoked(claim)), ()))
        })?;
        RevocationReceipt::sign(service, profiles::COLLECTION, reference)
    }

    /// Bind the circuit check to the same permission we check against the
    /// live publication snapshot, before returning data or retry receipts.
    fn authorization(
        &self,
        caller: &Caller,
        permission: Permission,
    ) -> Result<impl FnOnce(&Publication) -> Result<()>> {
        let actor = self.actor(caller, &permission)?;
        Ok(move |state: &Publication| {
            if actor == self.owner
                || (state.read_access == ReadAccess::Admitted
                    && matches!(permission, Permission::Query(_) | Permission::Subscribe(_)))
            {
                return Ok(());
            }
            let now = types::now()?;
            ensure!(
                state
                    .grants
                    .values()
                    .any(|g| g.issuer == self.owner && g.body.covers(actor.id, &permission, now)),
                "collection permission denied"
            );
            Ok(())
        })
    }

    /// A delegate can submit a release. The owner's signature still identifies its author.
    pub fn publish(&self, caller: &Caller, edition: Signed<Edition>) -> Result<()> {
        let authorize =
            self.authorization(caller, Permission::Command(profiles::PUBLISH.into()))?;
        edition.verify(self.owner)?;
        ensure!(edition.body.collection == self.id, "wrong collection");
        self.stream.decide(|s, _| {
            authorize(s)?;
            let index = usize::try_from(edition.body.revision)
                .ok()
                .and_then(|revision| revision.checked_sub(1))
                .context("publication revision conflict")?;
            if s.editions.get(index) == Some(&edition) {
                return Ok((None, ()));
            }
            ensure!(
                index == s.editions.len()
                    && edition.body.previous == s.editions.last().map(|e| e.body.root),
                "publication revision conflict"
            );
            Ok((Some(PublicationEvent::EditionPublished(edition)), ()))
        })
    }
    pub fn current(&self, caller: &Caller) -> Result<Option<Signed<Edition>>> {
        let authorize = self.authorization(caller, Permission::Query(profiles::CURRENT.into()))?;
        let mut state = self.stream.state()?;
        authorize(&state)?;
        Ok(state.editions.pop())
    }
    /// Check subscription access against the same snapshot as the returned editions.
    pub fn since(&self, caller: &Caller, revision: u64) -> Result<Vec<Signed<Edition>>> {
        let authorize =
            self.authorization(caller, Permission::Subscribe(profiles::PUBLISHED.into()))?;
        let state = self.stream.state()?;
        authorize(&state)?;
        let editions = state.editions;
        ensure!(
            revision <= editions.len() as u64,
            "subscription cursor beyond head"
        );
        Ok(editions.into_iter().skip(revision as usize).collect())
    }
    pub fn attach(
        &self,
        caller: &Caller,
        expected: u64,
        runner: Credential,
        result: Signed<Completion>,
    ) -> Result<()> {
        let authorize = self.authorization(caller, Permission::Command(profiles::ATTACH.into()))?;
        result.verify(runner)?;
        self.stream.decide(|s, _| {
            authorize(s)?;
            let completion = result.reference()?;
            if s.inspections.contains(&(expected, completion)) {
                return Ok((None, ()));
            }
            let head = s.editions.last().context("unpublished collection")?;
            ensure!(
                expected == head.body.revision && result.body.input == head.body.root,
                "publication revision conflict"
            );
            Ok((
                Some(PublicationEvent::InspectionAttached {
                    revision: expected,
                    completion,
                }),
                (),
            ))
        })
    }
}
