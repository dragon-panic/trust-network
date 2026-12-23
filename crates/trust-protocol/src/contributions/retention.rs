//! Whole-batch retirement. The IDS attests to the inputs and replacement.
//! Only an authorized reader can interpret the contents.
use super::*;
pub const MAX_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_SUMMARIES: usize = 16;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Retention {
    pub bytes: u64,
    pub minimum_batches: u64,
    pub minimum_seconds: u64,
    pub expire_seconds: Option<u64>,
    pub require_summary: bool,
}
impl Retention {
    pub fn validate(&self, policy: &Policy) -> Result<()> {
        ensure!(
            (1..=MAX_BYTES).contains(&self.bytes)
                && self.minimum_batches < policy.capacity
                && self
                    .expire_seconds
                    .is_none_or(|s| s > 0 && s >= self.minimum_seconds),
            "invalid retention terms"
        );
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Range {
    pub revision: u64,
    pub through: u64,
    pub prior: Option<Address>,
    pub inputs: Address,
}
impl Range {
    pub fn new(revision: u64, prior: Option<Address>, entries: &[Entry]) -> Result<Self> {
        let mut positions = Vec::new();
        for e in entries {
            e.receipt.verify(e.batch.body.route.provider)?;
            ensure!(
                e.batch.reference()? == e.receipt.body.batch,
                "wrong input receipt"
            );
            positions.push((e.index, e.accepted_at, e.receipt.body.batch));
        }
        Self::positions(revision, prior, &positions)
    }
    pub fn positions(
        revision: u64,
        prior: Option<Address>,
        positions: &[(u64, u64, Address)],
    ) -> Result<Self> {
        ensure!(
            revision > 0
                && positions.first().is_some_and(|p| p.0 > 0)
                && positions.windows(2).all(|p| p[0].0 < p[1].0),
            "invalid retirement prefix"
        );
        Ok(Self {
            revision,
            prior,
            through: positions.last().unwrap().0,
            inputs: Address::of(&serde_json::to_vec(&(
                "ids-contributions/range/1",
                positions,
            ))?),
        })
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Summary {
    pub range: Range,
    pub method: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    pub terms: Retention,
    pub range: Option<Range>,
    pub earliest: Option<u64>,
    pub bytes: u64,
    pub available_batches: u64,
    pub available_bytes: u64,
}
