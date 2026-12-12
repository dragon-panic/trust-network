//! Publishing selects a current edition. A root always identifies its original
//! content. Readers can resume a subscription from the last observed revision.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use {
    circuit::{Caller, Pattern},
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
#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadAccess {
    #[default]
    Admitted,
    Granted,
}

#[derive(Serialize, Deserialize)]
enum PublicationEvent {
    EditionPublished(Signed<Edition>),
    InspectionAttached {
        revision: u64,
        completion: Address,
    },
    ReadAccessSet(ReadAccess),
    Granted {
        reference: Address,
        grant: Box<Signed<Grant>>,
    },
    Revoked(Signed<Revoke>),
}
#[derive(Default)]
struct Publication {
    editions: Vec<Signed<Edition>>,
    read_access: ReadAccess,
    grants: BTreeMap<Address, Signed<Grant>>,
    revoked: BTreeSet<Address>,
}
impl Aggregate for Publication {
    type Event = PublicationEvent;
    fn apply(&mut self, event: &PublicationEvent) {
        match event {
            PublicationEvent::EditionPublished(edition) => self.editions.push(edition.clone()),
            PublicationEvent::InspectionAttached { .. } => {}
            PublicationEvent::ReadAccessSet(access) => self.read_access = *access,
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
    fn owner_command(&self, caller: &Caller) -> Result<()> {
        ensure!(
            caller.for_service(self.service, Pattern::Command)? == self.owner,
            "publisher authority required"
        );
        Ok(())
    }

    pub fn set_read_access(&self, caller: &Caller, access: ReadAccess) -> Result<()> {
        self.owner_command(caller)?;
        self.stream.decide(|s, _| {
            Ok((
                (s.read_access != access).then_some(PublicationEvent::ReadAccessSet(access)),
                (),
            ))
        })
    }

    pub fn grant(&self, caller: &Caller, grant: Signed<Grant>) -> Result<Address> {
        self.owner_command(caller)?;
        let profile = profiles::find(profiles::COLLECTION).context("missing collection profile")?;
        profile.verify_grant(
            &grant,
            self.owner,
            self.service.id,
            &Scope::Id("Collection".into(), self.id),
        )?;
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
        self.owner_command(caller)?;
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

    fn authorize(
        &self,
        state: &Publication,
        caller: &Caller,
        permission: Permission,
    ) -> Result<()> {
        let actor = caller.for_service(self.service, permission.pattern())?;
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
    }

    /// A delegate can submit a release. The owner's signature still identifies its author.
    pub fn publish(&self, caller: &Caller, edition: Signed<Edition>) -> Result<()> {
        edition.verify(self.owner)?;
        ensure!(edition.body.collection == self.id, "wrong collection");
        self.stream.decide(|s, _| {
            self.authorize(s, caller, Permission::Command(profiles::PUBLISH.into()))?;
            if s.editions.last() == Some(&edition) {
                return Ok((None, ()));
            }
            ensure!(
                edition.body.revision == s.editions.len() as u64 + 1
                    && edition.body.previous == s.editions.last().map(|e| e.body.root),
                "publication revision conflict"
            );
            Ok((Some(PublicationEvent::EditionPublished(edition)), ()))
        })
    }
    pub fn current(&self, caller: &Caller) -> Result<Option<Signed<Edition>>> {
        let mut state = self.stream.state()?;
        self.authorize(&state, caller, Permission::Query(profiles::CURRENT.into()))?;
        Ok(state.editions.pop())
    }
    /// Check subscription access against the same snapshot as the returned editions.
    pub fn since(&self, caller: &Caller, revision: u64) -> Result<Vec<Signed<Edition>>> {
        let state = self.stream.state()?;
        self.authorize(
            &state,
            caller,
            Permission::Subscribe(profiles::PUBLISHED.into()),
        )?;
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
        result.verify(runner)?;
        self.stream.decide(|s, _| {
            self.authorize(s, caller, Permission::Command(profiles::ATTACH.into()))?;
            let head = s.editions.last().context("unpublished collection")?;
            ensure!(
                expected == head.body.revision && result.body.input == head.body.root,
                "publication revision conflict"
            );
            Ok((
                Some(PublicationEvent::InspectionAttached {
                    revision: expected,
                    completion: result.reference()?,
                }),
                (),
            ))
        })
    }
}
