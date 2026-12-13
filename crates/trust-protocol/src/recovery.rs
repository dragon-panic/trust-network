//! Opaque snapshot retention. The enrollment fixes policy and the exact
//! credential for each right. No statement gives a provider signing custody.
use crate::authorization::{Permission, Scope};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use serde::{Deserialize, Serialize};
pub const PROFILE: &str = "recovery/1";
pub const BASE: &str = "possession/1";
pub const REVIEW: &str = "possession-and-review/1";
/// JSON byte arrays take at most four bytes per octet in a 1 MiB frame.
pub const LIMIT: usize = 240 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Terms {
    pub method: String,
    pub seconds: u64,
    pub retention: u64,
    pub limit: u64,
    pub capacity: u64,
    pub fee: u64,
}
impl Terms {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (1..=900).contains(&self.seconds)
                && (1..=315360000).contains(&self.retention)
                && (1..=LIMIT as u64).contains(&self.limit)
                && self.capacity >= self.limit
                && self.fee == 0,
            "unsupported recovery terms"
        );
        Ok(())
    }
    pub fn unattended(&self) -> Result<()> {
        self.validate()?;
        ensure!(
            self.method == BASE,
            "additional or unsupported recovery evidence"
        );
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Enrollment {
    pub terms: Terms,
    pub writer: Credential,
    pub authorities: Vec<Credential>,
}
impl Enrollment {
    pub fn validate(&self, admin: Credential) -> Result<()> {
        self.terms.validate()?;
        ensure!(
            (1..=8).contains(&self.authorities.len()),
            "invalid authority count"
        );
        let mut seen = vec![];
        for cred in self.authorities.iter().copied().chain([self.writer, admin]) {
            ensure!(
                !seen
                    .iter()
                    .any(|prior: &Credential| prior.id == cred.id || prior.key == cred.key),
                "independent credentials required"
            );
            seen.push(cred);
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub enum Action {
    DescribeRecovery,
    EnrollRecovery(Enrollment),
    StoreSnapshot {
        version: u64,
        predecessor: Option<Address>,
        digest: Address,
        length: u64,
        data: Vec<u8>,
    },
    GetStatus,
    BeginRecovery {
        version: u64,
        recipient: Credential,
    },
    SubmitEvidence {
        challenge: Address,
    },
    RetrieveSnapshot {
        attempt: Id,
    },
    RevokeRecovery {
        authority: Credential,
    },
    TerminateAgreement,
}
impl Action {
    pub fn store(version: u64, predecessor: Option<Address>, bytes: &[u8]) -> Self {
        Self::StoreSnapshot {
            version,
            predecessor,
            digest: Address::of(bytes),
            length: bytes.len() as u64,
            data: bytes.to_vec(),
        }
    }
    pub fn permission(&self) -> Permission {
        use Action::*;
        use Permission::*;
        match self {
            DescribeRecovery => Query("DescribeRecovery".into()),
            EnrollRecovery(_) => Command("EnrollRecovery".into()),
            StoreSnapshot { .. } => Command("StoreSnapshot".into()),
            GetStatus => Query("GetStatus".into()),
            BeginRecovery { .. } => Command("BeginRecovery".into()),
            SubmitEvidence { .. } => Command("SubmitEvidence".into()),
            RetrieveSnapshot { .. } => Query("RetrieveSnapshot".into()),
            RevokeRecovery { .. } => Command("RevokeRecovery".into()),
            TerminateAgreement => Command("TerminateAgreement".into()),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub id: Id,
    pub provider: Credential,
    pub agreement: Option<Id>,
    pub action: Action,
}
impl Statement for Request {
    const SCHEMA: &'static str = "recovery/request/1";
}
impl Request {
    pub fn scope(&self) -> Result<Scope> {
        ensure!(
            self.agreement.is_none() == matches!(self.action, Action::DescribeRecovery),
            "wrong agreement scope"
        );
        Ok(match (&self.action, self.agreement) {
            (Action::EnrollRecovery(_), _) | (_, None) => Scope::Service,
            (_, Some(id)) => Scope::Id("RecoveryAgreement".into(), id),
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub agreement: Id,
    pub version: u64,
    pub predecessor: Option<Address>,
    pub digest: Address,
    pub length: u64,
    pub retain_through: u64,
}
impl Statement for Receipt {
    const SCHEMA: &'static str = "recovery/receipt/1";
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Challenge {
    pub agreement: Id,
    pub attempt: Id,
    pub authority: Credential,
    pub method: String,
    pub version: u64,
    pub recipient: Credential,
    pub through: u64,
}
impl Statement for Challenge {
    const SCHEMA: &'static str = "recovery/challenge/1";
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Status {
    pub latest: Option<Signed<Receipt>>,
    pub available: bool,
    pub pending: Vec<Id>,
    pub revoked: Vec<Credential>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub enum Outcome {
    Offer(Terms),
    Enrolled(Enrollment),
    Stored(Signed<Receipt>),
    Current(Status),
    ChallengeIssued(Signed<Challenge>),
    Pending {
        attempt: Id,
        through: u64,
    },
    Approved {
        attempt: Id,
        through: u64,
    },
    Snapshot {
        receipt: Signed<Receipt>,
        data: Vec<u8>,
    },
    Revoked {
        authority: Credential,
    },
    Terminated {
        retain_through: u64,
    },
    Refused,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Reply {
    pub request: Address,
    pub agreement: Option<Id>,
    pub outcome: Outcome,
}
impl Statement for Reply {
    const SCHEMA: &'static str = "recovery/reply/1";
}
impl Reply {
    pub fn check(&self, request: &Signed<Request>) -> Result<()> {
        use Action::*;
        use Outcome::*;
        let q = &request.body;
        q.scope()?;
        ensure!(
            self.request == request.reference()? && self.agreement == q.agreement,
            "unrelated recovery reply"
        );
        let check = |r: &Signed<Receipt>| -> Result<()> {
            r.verify(q.provider)?;
            ensure!(
                Some(r.body.agreement) == q.agreement
                    && r.body.version > 0
                    && (r.body.version == 1) == r.body.predecessor.is_none()
                    && (1..=LIMIT as u64).contains(&r.body.length),
                "invalid receipt"
            );
            Ok(())
        };
        let correct = match (&q.action, &self.outcome) {
            (_, Refused) => true,
            (DescribeRecovery, Offer(t)) => {
                t.validate()?;
                true
            }
            (EnrollRecovery(e), Enrolled(a)) => {
                a.validate(request.issuer)?;
                a == e
            }
            (
                StoreSnapshot {
                    version,
                    predecessor,
                    digest,
                    length,
                    data,
                },
                Stored(r),
            ) => {
                check(r)?;
                r.body.version == *version
                    && r.body.predecessor == *predecessor
                    && *digest == Address::of(data)
                    && r.body.digest == *digest
                    && r.body.length == *length
                    && *length == data.len() as u64
            }
            (GetStatus, Current(s)) => {
                if let Some(r) = &s.latest {
                    check(r)?;
                }
                !s.available || s.latest.is_some()
            }
            (BeginRecovery { version, recipient }, ChallengeIssued(c)) => {
                c.verify(q.provider)?;
                Some(c.body.agreement) == q.agreement
                    && c.body.version == *version
                    && c.body.recipient == *recipient
                    && c.body.authority == request.issuer
            }
            (SubmitEvidence { .. }, Pending { .. } | Approved { .. }) => true,
            (RetrieveSnapshot { .. }, Snapshot { receipt: r, data }) => {
                check(r)?;
                r.body.digest == Address::of(data) && r.body.length == data.len() as u64
            }
            (RevokeRecovery { authority }, Revoked { authority: a }) => a == authority,
            (TerminateAgreement, Terminated { .. }) => true,
            _ => false,
        };
        ensure!(correct, "wrong recovery decision");
        Ok(())
    }
}
