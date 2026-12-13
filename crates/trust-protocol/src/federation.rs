//! One issuer, recipient, subject and record kind per decision.
use crate::resolution::Assignment;
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use serde::{Deserialize, Serialize};
/// Only locally issued records are available for export to another network.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Recognition {
    Key {
        credential: Credential,
        revision: u64,
    },
    Placement {
        subject: Id,
        assignment: Assignment,
    },
}
impl Statement for Recognition {
    const SCHEMA: &'static str = "irs/recognition/1";
}

impl Recognition {
    pub fn subject(&self) -> Id {
        match self {
            Self::Key { credential, .. } => credential.id,
            Self::Placement { subject, .. } => *subject,
        }
    }
    pub fn collection(&self) -> Option<Id> {
        match self {
            Self::Key { .. } => None,
            Self::Placement { assignment, .. } => Some(assignment.collection),
        }
    }
    pub fn revision(&self) -> u64 {
        match self {
            Self::Key { revision, .. } => *revision,
            Self::Placement { assignment, .. } => assignment.revision,
        }
    }
}

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Terms {
    pub recipient: Credential,
    pub subject: Id,
    /// None selects only the signing credential.
    pub collection: Option<Id>,
    pub revision: u64,
    pub through: u64,
    pub withdraw: bool,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Agreement {
    pub terms: Terms,
    pub record: Option<Signed<Recognition>>,
}
impl std::ops::Deref for Agreement {
    type Target = Terms;
    fn deref(&self) -> &Terms {
        &self.terms
    }
}
impl Statement for Agreement {
    const SCHEMA: &'static str = "irs/federation/1";
}
impl Agreement {
    pub fn verify(signed: &Signed<Self>, source: Credential, recipient: Credential) -> Result<()> {
        signed.verify(source)?;
        let body = &signed.body;
        ensure!(
            source.id != recipient.id
                && body.recipient == recipient
                && body.revision > 0
                && body.withdraw == body.record.is_none(),
            "wrong federation terms"
        );
        if let Some(record) = &body.record {
            record.verify(source)?;
            ensure!(
                record.body.subject() == body.subject
                    && record.body.collection() == body.collection
                    && record.body.revision() > 0,
                "unrelated recognition"
            );
            if let Recognition::Placement { assignment, .. } = &record.body {
                ensure!(
                    (1..=1024).contains(&assignment.locator.access_point.len()),
                    "invalid placement"
                );
            }
        }
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub agreement: Address,
    pub relied: bool,
}
impl Statement for Receipt {
    const SCHEMA: &'static str = "irs/federation-receipt/1";
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub agreement: Signed<Agreement>,
    pub receipt: Signed<Receipt>,
}
impl Decision {
    pub fn verify(&self, source: Credential, recipient: Credential) -> Result<()> {
        Agreement::verify(&self.agreement, source, recipient)?;
        self.receipt.verify(recipient)?;
        ensure!(
            self.receipt.body.agreement == self.agreement.reference()?
                && (!self.receipt.body.relied || !self.agreement.body.withdraw),
            "wrong federation receipt"
        );
        Ok(())
    }
}
