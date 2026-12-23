//! A subject can obtain and publish its own key history. Keep the signed
//! enrollment private until a recovery actually relies on that designation.
use super::*;
use anyhow::Context;

pub const MAX_KEY_CHANGES: usize = 16;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyHistoryRequest {
    pub challenge: Id,
    pub subject: Id,
}

impl KeyHistoryRequest {
    pub fn verify(
        &self,
        answer: &Signed<KeyHistory>,
        network: Credential,
        owner: Credential,
    ) -> Result<u64> {
        ensure!(
            owner.id == self.subject && answer.body.challenge == self.challenge,
            "unrelated key history"
        );
        KeyHistory::verify(answer, network, owner)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyHistory {
    pub challenge: Id,
    pub initial: Credential,
    pub registration: Address,
    pub recovery: Option<Signed<Registration>>,
    pub changes: Vec<ChangeProof>,
}

impl Statement for KeyHistory {
    const SCHEMA: &'static str = "irs/key-history/1";
}

impl KeyHistory {
    /// Check every change from enrollment through the named signer. Return
    /// its revision. Current recognition requires a separate fresh lookup.
    pub fn verify(signed: &Signed<Self>, network: Credential, signer: Credential) -> Result<u64> {
        let history = &signed.body;
        ensure!(
            history.changes.len() <= MAX_KEY_CHANGES,
            "key history too long"
        );
        signed.verify(network)?;
        let mut key = history.initial;
        let mut revision = 1;
        let mut recovered = false;
        for change in &history.changes {
            let recovery = if change.approval.issuer == key {
                key
            } else {
                let opening = history
                    .recovery
                    .as_ref()
                    .context("missing recovery evidence")?;
                if !recovered {
                    opening.verify(history.initial)?;
                    ensure!(
                        opening.body.network == network.id
                            && opening.reference()? == history.registration,
                        "wrong recovery registration"
                    );
                    recovered = true;
                }
                opening.body.recovery
            };
            key = change.verify(network.id, key, revision, recovery)?;
            revision += 1;
        }
        ensure!(
            history.recovery.is_some() == recovered,
            "unexpected recovery evidence"
        );
        ensure!(key == signer, "wrong key at end of history");
        Ok(revision)
    }
}
