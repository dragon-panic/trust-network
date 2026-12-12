//! Select a verified pickup acknowledgment from a witness the consumer recognizes.
use anyhow::Result;
use clearing::Pickup;
use crypto::{Credential, Signed};
/// This consumer credits observations only from its selected witnesses. The
/// original portable acknowledgment remains available for inspection.
pub fn reputation_reference(
    pickup: &Signed<Pickup>,
    witnesses: &[Credential],
) -> Result<Option<Signed<Pickup>>> {
    let Some(witness) = witnesses.iter().find(|c| **c == pickup.issuer) else {
        return Ok(None);
    };
    pickup.verify(*witness)?;
    Ok(Some(pickup.clone()))
}
