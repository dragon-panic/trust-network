//! A lost public decision reply is independent of IDS submission and storage.
//! Checking it asks for a fresh proof and never sends a second change.
use super::*;
use serde::{Deserialize, Serialize};
use trust_network::public::Release;

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
struct Change {
    target: Link,
    expected: u64,
    release: Option<Release>,
}

impl Access<'_> {
    fn changes(&self) -> Result<Vec<Change>> {
        Ok(self.space.load("decisions")?.unwrap_or_default())
    }

    pub(super) fn decision_pending(&self) -> bool {
        self.changes().is_ok_and(|changes| !changes.is_empty())
    }

    pub(super) fn preview_check(&self, rows: &mut Vec<String>) -> Result<()> {
        let change = self.changes()?.pop().context("no pending decision")?;
        let subject = match change.release {
            Some(release) => format!("release of {}", self.uri(Link::Revision(release.pin))),
            None => format!("suspension of {}", self.uri(change.target)),
        };
        rows.push(format!(
            "Check {subject} after sequence {} at the public authorities? No new decision.",
            change.expected
        ));
        Ok(())
    }

    fn finish(&self, change: &Change, proof: &Proof) -> Result<()> {
        let digest = Address::of(&serde_json::to_vec(change)?);
        self.space
            .save(&format!("decision/{digest}"), &(change, proof))?;
        let mut pending = self.changes()?;
        pending.retain(|c| c != change);
        self.space.save("decisions", &pending)
    }

    pub(super) fn check_decision(&self) -> Result<Reply> {
        let change = self.changes()?.pop().context("no pending decision")?;
        let proof = self.observe(&change.target, None)?;
        let observed = &proof.observation.body;
        let sequence = observed.sequence;
        let status = if change.expected.checked_add(1) == Some(sequence)
            && change.release == observed.release
        {
            if change.release.is_some() {
                format!("Public release reconciled at sequence {sequence}")
            } else {
                format!("Suspension reconciled at sequence {sequence}")
            }
        } else {
            let current = match &observed.release {
                Some(r) => format!("public {}", self.uri(Link::Revision(r.pin.clone()))),
                None => "suspended".into(),
            };
            format!(
                "Requested decision unconfirmed. Current sequence {sequence} is {current}. Nothing resubmitted."
            )
        };
        self.finish(&change, &proof)?;
        Ok(Reply::Text(status))
    }

    pub(super) fn decide(
        &self,
        target: Link,
        expected: u64,
        release: Option<Release>,
    ) -> Result<u64> {
        ensure!(expected < u64::MAX, "invalid sequence");
        let change = Change {
            target,
            expected,
            release,
        };
        let mut pending = self.changes()?;
        if !pending.contains(&change) {
            pending.push(change.clone());
            self.space.save("decisions", &pending)?;
        } else if let Ok(proof) = self.observe(&change.target, None)
            && proof.observation.body.sequence > expected
        {
            self.finish(&change, &proof)?;
            ensure!(
                proof.observation.body.sequence == expected + 1
                    && proof.observation.body.release == change.release,
                "competing decision"
            );
            return Ok(expected + 1);
        }
        // Before the first release there may be no observation to fetch.
        // With renewed approval, replay only the identical conditional change.
        let proof = self.client.network.change_release(
            self.client.signer,
            &change.target,
            expected,
            change.release.clone(),
        )?;
        #[cfg(feature = "test-interrupt")]
        if std::env::var_os("TN_INTERRUPT_RELEASE").is_some() {
            std::process::exit(86);
        }
        self.finish(&change, &proof)?;
        Ok(proof.observation.body.sequence)
    }
}
