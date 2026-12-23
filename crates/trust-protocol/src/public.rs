//! Evidence for public copies. An observation can travel, its deadline cannot.
use crate::{
    resolution::Assignment,
    resources::{Collection, Content, Exact, Item, Link, Stored, versioned},
};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use serde::{Deserialize, Serialize};

pub const WINDOW: u64 = 300;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Disclosure {
    pub collection: Collection,
    pub assignment: Assignment,
    pub challenge: Id,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recognition {
    pub network: Id,
    pub credential: Credential,
    pub revision: u64,
    pub assignment: Option<Assignment>,
    pub observed: u64,
    pub expires: u64,
    pub challenge: Id,
}
impl Statement for Recognition {
    const SCHEMA: &'static str = "irs/public-observation/1";
}

pub fn credential_key(network: Id, subject: Id) -> Result<Address> {
    Ok(Address::of(&serde_json::to_vec(&(
        "directory/public-credential/1",
        network,
        subject,
    ))?))
}
pub fn edition_key(network: Id, item: Item, schema: &str) -> Result<Address> {
    ensure!(versioned(schema), "invalid public schema");
    Ok(Address::of(&serde_json::to_vec(&(
        "directory/public-edition/1",
        network,
        item,
        schema,
    ))?))
}

#[derive(Clone, Copy, Debug)]
pub enum Reliance {
    Historical,
    Cached { now: u64, max_age: u64 },
    Fresh { now: u64, challenge: Id },
}
impl Reliance {
    fn check(self, observed: u64, expires: u64, challenge: Id) -> Result<()> {
        ensure!(
            expires > observed && expires - observed <= WINDOW,
            "invalid observation window"
        );
        let (now, age) = match self {
            Self::Historical => return Ok(()),
            Self::Fresh {
                now,
                challenge: expected,
            } => {
                ensure!(challenge == expected, "unrelated public challenge");
                (now, WINDOW)
            }
            Self::Cached { now, max_age } => (now, max_age),
        };
        ensure!(
            observed <= now && now < expires && now - observed <= age,
            "stale observation"
        );
        Ok(())
    }
}

impl Recognition {
    pub fn verify(
        signed: &Signed<Self>,
        network: Credential,
        subject: Id,
        collection: Option<Id>,
        policy: Reliance,
    ) -> Result<()> {
        signed.verify(network)?;
        let r = &signed.body;
        ensure!(
            r.network == network.id
                && r.credential.id == subject
                && r.revision > 0
                && r.assignment.as_ref().map(|a| a.collection) == collection
                && r.assignment.as_ref().is_none_or(|a| a.collection != subject
                    && a.revision > 0
                    && (1..=1024).contains(&a.locator.access_point.len())),
            "wrong public recognition"
        );
        policy.check(r.observed, r.expires, r.challenge)
    }
}

/// Only a Merkle stream's root-bound reader material belongs here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    pub pin: Exact,
    pub material: Option<layout::Share>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub route: Signed<Recognition>,
    pub item: Item,
    pub schema: String,
    pub expected: u64,
    /// None suspends release without retiring the IDS item.
    pub release: Option<Release>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub network: Id,
    pub item: Item,
    pub schema: String,
    pub assignment_revision: u64,
    pub sequence: u64,
    pub release: Option<Release>,
    pub observed: u64,
    pub expires: u64,
    pub challenge: Id,
}
impl Statement for Observation {
    const SCHEMA: &'static str = "ids/public-observation/1";
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Query {
    pub item: Item,
    pub schema: String,
    pub route: Signed<Recognition>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proof {
    pub route: Signed<Recognition>,
    pub observation: Signed<Observation>,
    pub accepted: Option<Stored>,
}

impl Release {
    pub fn check(
        &self,
        stored: &Stored,
        network: Credential,
        assignment: &Assignment,
        item: Item,
        schema: &str,
    ) -> Result<()> {
        ensure!(
            stored.resolution.body.assignment.as_ref() == Some(assignment),
            "acceptance uses another placement"
        );
        let pin = stored.verify(network, assignment.locator.ids, item, schema)?;
        ensure!(self.pin == pin, "wrong public edition");
        match (&stored.record.body.content, &self.material) {
            (Content::MerkleV1 { root, .. }, Some(share)) if *root == share.root => Ok(()),
            (Content::Value(_) | Content::Document { .. }, None)
                if schema != crate::resources::private::SCHEMA =>
            {
                Ok(())
            }
            _ => anyhow::bail!("expected inline public value or matching Merkle material"),
        }
    }
}

impl Proof {
    /// Historical verification requires a saved exact address. No mirror
    /// signature or publication date can substitute for the original receipt.
    pub fn verify(
        &self,
        network: Credential,
        target: &Link,
        policy: Reliance,
    ) -> Result<Option<Exact>> {
        ensure!(
            !matches!(policy, Reliance::Historical) || matches!(target, Link::Revision(_)),
            "historical read needs an exact pin"
        );
        self.verify_evidence(network, target, policy)
    }

    /// Verify the original result of an owner's conditional change. The signed
    /// challenge and validity window belong to that decision, even on a retry.
    pub fn verify_change(&self, network: Credential, change: &Change) -> Result<()> {
        let observed = &self.observation.body;
        ensure!(
            self.route.body.assignment == change.route.body.assignment
                && change.expected.checked_add(1) == Some(observed.sequence)
                && observed.release == change.release,
            "wrong public decision"
        );
        let target = Link::Address {
            item: change.item,
            schema: change.schema.clone(),
        };
        self.verify_evidence(network, &target, Reliance::Historical)?;
        Ok(())
    }

    fn verify_evidence(
        &self,
        network: Credential,
        target: &Link,
        policy: Reliance,
    ) -> Result<Option<Exact>> {
        let item = target.item();
        let c = item.collection;
        Recognition::verify(&self.route, network, c.subject, Some(c.collection), policy)?;
        let route = &self.route.body;
        let assignment = route
            .assignment
            .as_ref()
            .context("missing public placement")?;
        self.observation.verify(assignment.locator.ids)?;
        let o = &self.observation.body;
        ensure!(
            o.item == item
                && o.network == network.id
                && o.schema == target.schema()
                && o.assignment_revision == assignment.revision
                && o.sequence > 0
                && o.challenge == route.challenge,
            "wrong public observation"
        );
        o.validate_time(policy)?;
        match (&o.release, &self.accepted) {
            (None, None) if matches!(target, Link::Address { .. }) => Ok(None),
            (Some(release), Some(stored)) => {
                release.check(stored, network, assignment, item, target.schema())?;
                let recognized = &stored.resolution.body;
                ensure!(
                    recognized.credential_revision < route.revision
                        || (recognized.credential_revision == route.revision
                            && recognized.credential == route.credential),
                    "acceptance conflicts with observed credential"
                );
                ensure!(target.matches(&release.pin), "different public edition");
                Ok(Some(release.pin.clone()))
            }
            _ => anyhow::bail!("missing or unexpected public evidence"),
        }
    }
}
impl Observation {
    fn validate_time(&self, policy: Reliance) -> Result<()> {
        policy.check(self.observed, self.expires, self.challenge)
    }
}

/// Stable scopes are compared in full even if a truncated record ID collides.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scope {
    Credential(Id),
    Edition(Item, String),
}

impl Scope {
    pub fn key(&self, network: Id) -> Result<Address> {
        match self {
            Self::Credential(subject) => credential_key(network, *subject),
            Self::Edition(item, schema) => edition_key(network, *item, schema),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Evidence {
    Credential(Box<Signed<Recognition>>),
    Edition(Box<Proof>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum MirrorRequest {
    Discover { scope: Scope, max_age: u64 },
    Replica { scope: Scope, max_age: u64 },
    Seed(Box<Evidence>),
    Bundle(Address),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum MirrorReply {
    Inline(Box<Evidence>),
    Digest(Address),
    Missing,
}

impl Evidence {
    /// A time check only. Use on immutable evidence verified at admission.
    pub fn within(&self, now: u64, max_age: u64) -> bool {
        let policy = Reliance::Cached { now, max_age };
        let r = match self {
            Self::Credential(r) => &r.body,
            Self::Edition(p) => {
                if p.observation.body.validate_time(policy).is_err() {
                    return false;
                }
                &p.route.body
            }
        };
        policy.check(r.observed, r.expires, r.challenge).is_ok()
    }
    pub fn scope(&self) -> Scope {
        match self {
            Self::Credential(r) => Scope::Credential(r.body.credential.id),
            Self::Edition(proof) => {
                let o = &proof.observation.body;
                Scope::Edition(o.item, o.schema.clone())
            }
        }
    }
    pub fn digest(&self) -> Result<Address> {
        Ok(Address::of(&serde_json::to_vec(self)?))
    }
    pub fn verify(&self, network: Credential, scope: &Scope, now: u64, max_age: u64) -> Result<()> {
        ensure!(self.scope() == *scope, "wrong evidence scope");
        let policy = Reliance::Cached { now, max_age };
        match self {
            Self::Credential(r) => {
                Recognition::verify(r, network, r.body.credential.id, None, policy)
            }
            Self::Edition(proof) => {
                let o = &proof.observation.body;
                proof.verify(
                    network,
                    &Link::Address {
                        item: o.item,
                        schema: o.schema.clone(),
                    },
                    policy,
                )?;
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Mark {
    generation: u64,
    revision: u64,
    digest: Address,
}

/// Persist one set per network pin. Changes to recognition and publication
/// sequence are independent. A mirror renewal cannot advance either counter.
#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    marks: std::collections::BTreeMap<String, Mark>,
}

impl History {
    /// Import checkpoints from another private history for this network.
    /// Keep the newer mark for each authority. Equal versions must agree.
    pub fn merge(&mut self, other: &Self) -> Result<()> {
        let mut merged = self.clone();
        for (key, mark) in &other.marks {
            if let Some(local) = merged.marks.get(key)
                && (local.generation, local.revision) > (mark.generation, mark.revision)
            {
                continue;
            }
            merged.record(key.parse()?, mark.clone())?;
        }
        *self = merged;
        Ok(())
    }

    fn record(&mut self, key: Address, mark: Mark) -> Result<()> {
        let key = key.to_string();
        if let Some(old) = self.marks.get(&key) {
            let before = (old.generation, old.revision);
            let after = (mark.generation, mark.revision);
            ensure!(after >= before, "public rollback");
            ensure!(
                after != before || old.digest == mark.digest,
                "conflicting public observations"
            );
            if before == after {
                return Ok(());
            }
        }
        self.marks.insert(key, mark);
        Ok(())
    }

    /// Supply intervening accepted Merkle revisions in increasing order.
    /// This updates only edition continuity and never refreshes a public decision.
    pub fn remember_edition(
        &mut self,
        network: Credential,
        pin: &Exact,
        proof: &Proof,
    ) -> Result<()> {
        proof.verify(network, &Link::Revision(pin.clone()), Reliance::Historical)?;
        self.record_edition(network.id, pin, proof)
    }

    fn record_edition(&mut self, network: Id, pin: &Exact, proof: &Proof) -> Result<()> {
        let key = Address::of(&serde_json::to_vec(&(
            "public/accepted/1",
            network,
            pin.item,
            &pin.schema,
        ))?);
        let stored = proof
            .accepted
            .as_ref()
            .context("missing public acceptance")?;
        if let Some(old) = self.marks.get(&key.to_string())
            && old.revision < pin.revision
            && let Content::MerkleV1 { previous, .. } = stored.record.body.content
        {
            ensure!(
                old.revision.checked_add(1) == Some(pin.revision),
                "Merkle history gap awaiting intervening evidence"
            );
            ensure!(previous == Some(old.digest), "broken public edition chain");
        }
        self.record(
            key,
            Mark {
                generation: 0,
                revision: pin.revision,
                digest: pin.digest,
            },
        )
    }

    pub fn accept(
        &mut self,
        network: Credential,
        scope: &Scope,
        evidence: &Evidence,
        now: u64,
        max_age: u64,
    ) -> Result<()> {
        evidence.verify(network, scope, now, max_age)?;
        let mut next = self.clone();
        let r = match evidence {
            Evidence::Credential(r) => &r.body,
            Evidence::Edition(p) => {
                let o = &p.observation.body;
                if let Some(release) = &o.release {
                    next.record_edition(network.id, &release.pin, p)?;
                }
                let key = scope.key(network.id)?;
                next.record(
                    key,
                    Mark {
                        generation: o.assignment_revision,
                        revision: o.sequence,
                        digest: Address::of(&serde_json::to_vec(&o.release)?),
                    },
                )?;
                let route = &p.route.body;
                next.record(
                    Address::of(&serde_json::to_vec(&(
                        "directory/public-placement/1",
                        network.id,
                        o.item.collection,
                    ))?),
                    Mark {
                        generation: 0,
                        revision: o.assignment_revision,
                        digest: Address::of(&serde_json::to_vec(&route.assignment)?),
                    },
                )?;
                &p.route.body
            }
        };
        next.record(
            credential_key(network.id, r.credential.id)?,
            Mark {
                generation: 0,
                revision: r.revision,
                digest: Address::of(&r.credential.key),
            },
        )?;
        *self = next;
        Ok(())
    }
}

/// A refusal to refresh public evidence. This has no effect on unrelated
/// authentication, writes, private reads or Archive delivery.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Busy {
    pub network: Id,
    pub key: Option<Address>,
    pub issued: u64,
    pub retry: u64,
}
impl Statement for Busy {
    const SCHEMA: &'static str = "public/overload/1";
}
impl Busy {
    pub fn verify(
        value: &Signed<Self>,
        issuer: Credential,
        network: Id,
        key: Address,
        now: u64,
    ) -> Result<()> {
        value.verify(issuer)?;
        let busy = &value.body;
        ensure!(
            busy.network == network
                && busy.key.is_none_or(|k| k == key)
                && busy.issued <= now
                && now < busy.retry
                && busy.retry - busy.issued <= 60,
            "unrelated or expired overload"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_a_reader_preserves_newer_marks_and_rejects_conflicts_atomically() -> Result<()> {
        let checkpoint = |generation, revision, bytes: &[u8]| Mark {
            generation,
            revision,
            digest: Address::of(bytes),
        };
        let release = Address::of(b"release");
        let credential = Address::of(b"credential");
        let mut local = History::default();
        local.record(release, checkpoint(1, 5, b"suspended"))?;
        local.record(credential, checkpoint(1, 3, b"old"))?;
        let mut other = History::default();
        other.record(release, checkpoint(1, 4, b"public"))?;
        other.record(credential, checkpoint(2, 1, b"rotated"))?;
        local.merge(&other)?;
        assert_eq!(local.marks[&release.to_string()].revision, 5);
        assert_eq!(local.marks[&credential.to_string()].generation, 2);
        other.record(release, checkpoint(1, 5, b"restored"))?;
        other.record(credential, checkpoint(2, 2, b"another"))?;
        let before = local.clone();
        assert!(local.merge(&other).is_err());
        assert_eq!(local, before);
        Ok(())
    }
}
