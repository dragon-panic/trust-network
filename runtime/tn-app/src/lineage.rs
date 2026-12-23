//! Authenticate a release key independently of the catalog or IDS publisher.
//! Retained observations establish past recognition. Only an online lookup
//! with a new challenge can establish current recognition for admission.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use trust_network::{
    Authority, Credential, Signed,
    public::{Proof, Recognition, Reliance},
    resolution::{KeyHistory, Lookup},
    resources::Link,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    Rotation,
    Recovery,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lineage {
    pub history: Signed<KeyHistory>,
    pub current: Signed<Recognition>,
    pub accepted: Option<Proof>,
}

impl Lineage {
    pub fn observe(
        network: &Authority,
        history: &Signed<KeyHistory>,
        signer: Credential,
    ) -> Result<Self> {
        Self::lookup(network, history, signer, None)
    }

    /// For an older release the caller must also match the contents of the
    /// accepted record to the release being inspected, including its digest.
    pub fn observe_accepted(
        network: &Authority,
        history: &Signed<KeyHistory>,
        signer: Credential,
        proof: &Proof,
    ) -> Result<Self> {
        Self::lookup(network, history, signer, Some(proof.clone()))
    }

    fn lookup(
        network: &Authority,
        history: &Signed<KeyHistory>,
        signer: Credential,
        accepted: Option<Proof>,
    ) -> Result<Self> {
        KeyHistory::verify(history, network.issuer, signer)?;
        let current = network.public_recognition(Lookup::new(signer.id, None)?)?;
        let lineage = Self {
            history: history.clone(),
            current,
            accepted,
        };
        lineage.verify(network.issuer, signer)?;
        Ok(lineage)
    }

    /// Verify retained evidence against the attachment and declaration.
    /// Returns the revision of the release signer at publication.
    pub fn verify(&self, network: Credential, signer: Credential) -> Result<u64> {
        let revision = KeyHistory::verify(&self.history, network, signer)?;
        Recognition::verify(
            &self.current,
            network,
            signer.id,
            None,
            Reliance::Historical,
        )?;
        let observed = &self.current.body;
        ensure!(
            (revision == observed.revision && signer == observed.credential)
                || (revision < observed.revision && self.accepted.is_some()),
            "missing or contradictory application key evidence"
        );
        if let Some(proof) = &self.accepted {
            let release = proof
                .observation
                .body
                .release
                .as_ref()
                .context("release suspended")?;
            proof.verify(
                network,
                &Link::Revision(release.pin.clone()),
                Reliance::Historical,
            )?;
            let stored = proof
                .accepted
                .as_ref()
                .context("missing release acceptance")?;
            let route = &proof.route.body;
            ensure!(
                stored.record.issuer == signer
                    && stored.resolution.body.credential_revision == revision
                    && stored.record.body.schema == crate::releases::SCHEMA
                    && (route.revision < observed.revision
                        || (route.revision == observed.revision
                            && route.credential == observed.credential)),
                "wrong application release acceptance"
            );
        }
        Ok(revision)
    }

    fn signer(&self) -> Credential {
        let history = &self.history.body;
        history
            .changes
            .last()
            .map_or(history.initial, |change| change.possession.issuer)
    }

    /// Compare a newly observed candidate with a previously verified pin.
    /// Activation also requires fresh release status and local policy checks.
    pub fn changes_since(&self, prior: &Self) -> Result<Vec<Change>> {
        let network = prior.current.issuer;
        prior.verify(network, prior.signer())?;
        let revision = self.verify(network, self.signer())?;
        let old = &prior.history.body;
        let new = &self.history.body;
        ensure!(
            revision == self.current.body.revision
                && new.initial == old.initial
                && new.registration == old.registration
                && new.changes.starts_with(&old.changes),
            "conflicting or superseded application key history"
        );
        // An earlier admission of a historical release may also have seen
        // later keys. Those observations constrain the successor too.
        for seen in std::iter::once(&prior.current).chain(prior.accepted.iter().map(|p| &p.route)) {
            let known = std::iter::once(new.initial)
                .chain(new.changes.iter().map(|c| c.possession.issuer))
                .nth(usize::try_from(seen.body.revision - 1)?);
            ensure!(
                known == Some(seen.body.credential),
                "contradictory key observation"
            );
        }
        Ok(new.changes[old.changes.len()..]
            .iter()
            .map(|proof| {
                if proof.approval.issuer == proof.approval.body.previous {
                    Change::Rotation
                } else {
                    Change::Recovery
                }
            })
            .collect())
    }
}

#[cfg(test)]
mod tests;
