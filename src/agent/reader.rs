//! Derive the actual IDS scope and exact read rights
//! from the selected collection, with no generic authority-signing API.
use super::{AgentSigner, Request, verified};
use crate::{
    Credential, Id, Signed, Signer,
    authorization::{Grant, Revoke, Rights},
    resources::{Collection, Target},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

/// These are the only rights the agent can issue through a reader request.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Item(crate::Address),
    List,
    Subscribe,
    ListAndSubscribe,
}

impl Access {
    pub fn item(self) -> Option<crate::Address> {
        match self {
            Self::Item(key) => Some(key),
            _ => None,
        }
    }

    pub fn can_list(self) -> bool {
        matches!(self, Self::List | Self::ListAndSubscribe)
    }

    pub fn target(self, collection: Collection) -> Target {
        match self {
            Self::Item(key) => Target::Item(collection.item(key)),
            _ => Target::Collection(collection),
        }
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Reader {
    pub network: Credential,
    pub collection: Collection,
    pub access: Access,
    pub provider: Credential,
    pub reader: Id,
    pub issuance: Id,
    pub through: u64,
}

impl Reader {
    pub fn grant(&self) -> Result<Grant> {
        let target = self.access.target(self.collection);
        ensure!(
            self.reader != self.collection.subject,
            "use a separate reader identity"
        );
        Ok(Grant {
            issuance: self.issuance,
            network: self.network,
            subject: self.reader.into(),
            service: self.provider.id,
            profile: "ids/2".into(),
            scope: target.scope()?,
            rights: Rights::Direct(match self.access {
                Access::Item(_) | Access::List => vec![target.read()],
                Access::Subscribe => vec![target.subscribe()],
                Access::ListAndSubscribe => vec![target.read(), target.subscribe()],
            }),
            through: self.through,
        })
    }
}

impl AgentSigner {
    pub fn grant_reader(&self, details: Reader) -> Result<Signed<Grant>> {
        let grant = details.grant()?;
        self.agent.request(
            Request::Reader {
                key: self.key.clone(),
                details: Box::new(details),
                previous: None,
            },
            |reply| verified(self.credential(), grant, reply),
        )
    }
    pub fn withdraw_reader(&self, details: Reader, grant: Signed<Grant>) -> Result<Signed<Revoke>> {
        ensure!(details.grant()? == grant.body, "wrong grant details");
        let revoke = Revoke {
            grant: grant.reference()?,
        };
        self.agent.request(
            Request::Reader {
                key: self.key.clone(),
                details: Box::new(details),
                previous: Some(Box::new(grant)),
            },
            |reply| verified(self.credential(), revoke, reply),
        )
    }
}

impl super::Persona {
    /// Sign an item-only grant after the agent verifies ownership and scope.
    pub fn grant_reader(&self, details: Reader) -> Result<Signed<Grant>> {
        ensure!(details.access.item().is_some(), "item required");
        let grant = details.grant()?;
        self.request(
            Request::ReaderAs {
                handle: self.handle,
                details: Box::new(details),
                previous: None,
            },
            |reply| verified(self.credential(), grant, reply),
        )
    }

    pub fn withdraw_reader(&self, details: Reader, grant: Signed<Grant>) -> Result<Signed<Revoke>> {
        ensure!(
            details.access.item().is_some() && details.grant()? == grant.body,
            "wrong item grant"
        );
        let revoke = Revoke {
            grant: grant.reference()?,
        };
        self.request(
            Request::ReaderAs {
                handle: self.handle,
                details: Box::new(details),
                previous: Some(Box::new(grant)),
            },
            |reply| verified(self.credential(), revoke, reply),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Address, Wallet, profiles};

    #[test]
    fn only_the_selected_reader_rights_are_signed() -> Result<()> {
        let owner = Wallet::new()?;
        let collection = Collection {
            subject: owner.credential().id,
            collection: Id::new()?,
        };
        let target = Target::Collection(collection);
        let key = Address::of(b"friday");
        let item = Target::Item(collection.item(key));
        let mut request = Reader {
            network: Wallet::new()?.credential(),
            access: Access::List,
            collection,
            reader: Id::new()?,
            provider: Wallet::new()?.credential(),
            issuance: Id::new()?,
            through: 2_100_000_000,
        };
        for (access, scope, rights) in [
            (Access::List, target, vec![target.read()]),
            (Access::Subscribe, target, vec![target.subscribe()]),
            (
                Access::ListAndSubscribe,
                target,
                vec![target.read(), target.subscribe()],
            ),
            (Access::Item(key), item, vec![item.read()]),
        ] {
            request.access = access;
            let grant = owner.sign(request.grant()?)?;
            profiles::find("ids/2").unwrap().verify_grant(
                &grant,
                owner.credential(),
                request.network,
                request.provider.id,
                &scope.scope()?,
            )?;
            assert_eq!(grant.body.rights, Rights::Direct(rights));
            assert_eq!(
                request.access.can_list(),
                matches!(access, Access::List | Access::ListAndSubscribe)
            );
        }
        let mut value = serde_json::to_value(&request)?;
        value.as_object_mut().unwrap().remove("access");
        assert!(serde_json::from_value::<Reader>(value.clone()).is_err());
        value["access"] = "Submit".into();
        assert!(serde_json::from_value::<Reader>(value).is_err());
        request.reader = collection.subject;
        assert!(request.grant().is_err());
        Ok(())
    }
}
