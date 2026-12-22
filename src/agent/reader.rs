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

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Reader {
    pub collection: Collection,
    #[serde(default)]
    pub item: Option<crate::Address>,
    pub provider: Credential,
    pub reader: Id,
    pub issuance: Id,
    pub through: u64,
}

impl Reader {
    pub fn grant(&self) -> Result<Grant> {
        let target = self.item.map_or(Target::Collection(self.collection), |k| {
            Target::Item(self.collection.item(k))
        });
        ensure!(
            self.reader != self.collection.subject,
            "use a separate reader identity"
        );
        Ok(Grant {
            issuance: self.issuance,
            subject: self.reader,
            service: self.provider.id,
            profile: "ids/2".into(),
            scope: target.scope()?,
            rights: Rights::Direct(if self.item.is_some() {
                vec![target.read()]
            } else {
                vec![target.read(), target.subscribe()]
            }),
            through: self.through,
        })
    }
}

impl AgentSigner {
    pub fn grant_reader(&self, details: Reader) -> Result<Signed<Grant>> {
        let grant = details.grant()?;
        let reply = self.agent.request(Request::Reader {
            key: self.key.clone(),
            details: Box::new(details),
            previous: None,
        })?;
        verified(self.credential(), grant, reply)
    }
    pub fn withdraw_reader(&self, details: Reader, grant: Signed<Grant>) -> Result<Signed<Revoke>> {
        ensure!(details.grant()? == grant.body, "wrong grant details");
        let revoke = Revoke {
            grant: grant.reference()?,
        };
        let reply = self.agent.request(Request::Reader {
            key: self.key.clone(),
            details: Box::new(details),
            previous: Some(Box::new(grant)),
        })?;
        verified(self.credential(), revoke, reply)
    }
}

impl super::Persona {
    /// Sign an item-only grant after the agent verifies ownership and scope.
    pub fn grant_reader(&self, details: Reader) -> Result<Signed<Grant>> {
        ensure!(details.item.is_some(), "item required");
        let grant = details.grant()?;
        let reply = self.request(Request::ReaderAs {
            handle: self.handle,
            details: Box::new(details),
            previous: None,
        })?;
        verified(self.credential(), grant, reply)
    }

    pub fn withdraw_reader(&self, details: Reader, grant: Signed<Grant>) -> Result<Signed<Revoke>> {
        ensure!(
            details.item.is_some() && details.grant()? == grant.body,
            "wrong item grant"
        );
        let revoke = Revoke {
            grant: grant.reference()?,
        };
        let reply = self.request(Request::ReaderAs {
            handle: self.handle,
            details: Box::new(details),
            previous: Some(Box::new(grant)),
        })?;
        verified(self.credential(), revoke, reply)
    }
}
