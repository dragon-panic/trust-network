//! A frozen, possibly compacted log. A checkpoint attests to retained
//! coverage and retry evidence only. Ordinary IDS backups use another schema.
use super::Batch;
use crate::{
    resolution::{Assignment, Locator},
    resources::Collection,
};
use anyhow::{Result, ensure};
use crypto::{Address, Id, Signed, Statement};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub network: Id,
    pub collection: Collection,
    pub source: Assignment,
    pub destination: Locator,
    /// The last source commit, including the owner's freeze.
    pub index: u64,
    /// Digest of the compact JSON snapshot. Each retained entry in that
    /// snapshot includes the accepting IDS's signed digest of its batch.
    pub state: Address,
}
impl Statement for Checkpoint {
    const SCHEMA: &'static str = "ids-contributions/checkpoint/1";
}

impl Checkpoint {
    pub fn verify(
        signed: &Signed<Self>,
        network: Id,
        collection: Collection,
        source: &Assignment,
    ) -> Result<()> {
        signed.verify(source.locator.ids)?;
        let body = &signed.body;
        ensure!(
            body.network == network
                && body.collection == collection
                && collection.collection != collection.subject
                && collection.collection == source.collection
                && &body.source == source
                && (1..u64::MAX).contains(&source.revision)
                && (1..=1024).contains(&source.locator.access_point.len())
                && body.destination.ids.id != source.locator.ids.id
                && (1..=1024).contains(&body.destination.access_point.len())
                && body.index >= 2,
            "invalid contribution checkpoint"
        );
        Ok(())
    }
}

/// Private operator interchange. Only the checkpoint and import go to the IRS.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub checkpoint: Signed<Checkpoint>,
    pub snapshot: Vec<u8>,
    pub batches: Vec<Signed<Batch>>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Import {
    pub checkpoint: Address,
    pub verified_index: u64,
}
impl Statement for Import {
    const SCHEMA: &'static str = "ids-contributions/import/1";
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Handoff {
    pub checkpoint: Signed<Checkpoint>,
    pub import: Signed<Import>,
}

impl Handoff {
    pub fn destination(&self, network: Id, source: &Assignment) -> Result<&Locator> {
        let proof = &self.checkpoint.body;
        Checkpoint::verify(&self.checkpoint, network, proof.collection, source)?;
        self.import.verify(proof.destination.ids)?;
        ensure!(
            self.import.body.checkpoint == self.checkpoint.reference()?
                && self.import.body.verified_index == proof.index,
            "unconfirmed contribution import"
        );
        Ok(&proof.destination)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_checkpoint_and_import_agree_on_one_frozen_index() -> Result<()> {
        let bytes = include_bytes!("../../../../interop/contribution_transfer.json");
        let proof: Handoff = serde_json::from_slice(bytes)?;
        assert_eq!(serde_json::to_vec(&proof)?, &bytes[..bytes.len() - 1]);
        let checkpoint = &proof.checkpoint.body;
        assert_eq!(
            proof.destination(checkpoint.network, &checkpoint.source)?,
            &checkpoint.destination
        );
        let mut moved = checkpoint.source.clone();
        moved.revision += 1;
        assert!(proof.destination(checkpoint.network, &moved).is_err());
        Ok(())
    }
}
