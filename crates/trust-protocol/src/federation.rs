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

/// Local authorization for one synchronizer, group and provider. The
/// destination network signs the mandate and supplies it independently.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mandate {
    pub sponsor: Credential,
    pub synchronizer: Credential,
    pub group: Credential,
    pub provider: Credential,
    pub purpose: Address,
    pub through: u64,
}
impl Statement for Mandate {
    const SCHEMA: &'static str = "tn/visit-mandate/1";
}

/// A sponsor sees only the digest of the visitor's destination application.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sponsorship {
    pub destination: Credential,
    pub subject: Id,
    pub purpose: Address,
    pub application: Address,
    pub revision: u64,
    pub through: u64,
    pub withdraw: bool,
}
impl Statement for Sponsorship {
    const SCHEMA: &'static str = "tn/sponsorship/1";
}

/// A request to apply one piece of evidence under a particular mandate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Synchronize {
    pub mandate: Address,
    pub evidence: Address,
}
impl Statement for Synchronize {
    const SCHEMA: &'static str = "tn/synchronize/1";
}

impl Synchronize {
    pub fn verify(
        destination: Credential,
        mandate: &Signed<Mandate>,
        evidence: &Signed<Sponsorship>,
        request: &Signed<Self>,
        at: u64,
    ) -> Result<()> {
        mandate.verify(destination)?;
        let m = &mandate.body;
        evidence.verify(m.sponsor)?;
        request.verify(m.synchronizer)?;
        let s = &evidence.body;
        ensure!(
            destination.id != m.sponsor.id
                && s.destination == destination
                && s.purpose == m.purpose
                && s.revision > 0
                && s.through <= m.through
                && at <= m.through
                && (s.withdraw || at <= s.through)
                && request.body.mandate == mandate.reference()?
                && request.body.evidence == evidence.reference()?,
            "invalid sponsorship scope or expiry"
        );
        Ok(())
    }
}

/// A private statement of continuity. No directory or grant consumes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityLink {
    pub network: Credential,
    pub peer: Credential,
    pub counterpart: Credential,
    pub purpose: Address,
    pub through: u64,
}
impl Statement for IdentityLink {
    const SCHEMA: &'static str = "tn/identity-link/1";
}

#[test]
fn sponsorship_requires_two_distinct_network_guids() -> Result<()> {
    use crypto::Wallet;
    let destination = Wallet::new()?;
    let other_key = Wallet::for_id(destination.id())?;
    let sync = Wallet::new()?;
    let purpose = Address::of(b"visit");
    let verify = |source: &Wallet| {
        let mandate = destination.sign(Mandate {
            sponsor: source.credential(),
            synchronizer: sync.credential(),
            group: Wallet::new()?.credential(),
            provider: Wallet::new()?.credential(),
            purpose,
            through: 100,
        })?;
        let proof = source.sign(Sponsorship {
            destination: destination.credential(),
            subject: Id::new()?,
            purpose,
            application: Address::of(b"application"),
            revision: 1,
            through: 100,
            withdraw: false,
        })?;
        let request = sync.sign(Synchronize {
            mandate: mandate.reference()?,
            evidence: proof.reference()?,
        })?;
        Synchronize::verify(destination.credential(), &mandate, &proof, &request, 100)
    };
    verify(&Wallet::new()?)?;
    assert!(verify(&destination).is_err());
    assert!(verify(&other_key).is_err());
    Ok(())
}
