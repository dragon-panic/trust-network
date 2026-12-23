//! A lost public decision reply is independent of IDS submission and storage.
//! Checking it asks for a fresh proof and never sends a second change.
use super::*;
use serde::{Deserialize, Serialize};
use trust_network::{public::Release, resolution::Assignment};

#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub(in crate::desktop) struct Change {
    target: Link,
    assignment: Assignment,
    expected: u64,
    previous: Option<Exact>,
    pub(super) release: Option<Release>,
}

/// This attempt did not reach the journal or the public IDS command.
#[derive(Debug)]
pub(super) struct PlacementUnavailable(pub bool);
impl std::fmt::Display for PlacementUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("public placement unavailable")
    }
}
impl std::error::Error for PlacementUnavailable {}

impl Change {
    pub(super) fn show_target(&self, a: &Access<'_>, rows: &mut Vec<String>) {
        if let Some(release) = &self.release {
            rows.push(a.uri(Link::Revision(release.pin.clone())));
        }
        rows.push(format!(
            "Server {} r{} after sequence {}",
            self.assignment.locator.ids.id, self.assignment.revision, self.expected
        ));
    }

    pub(super) fn show(&self, a: &Access<'_>, rows: &mut Vec<String>) {
        if let Some(release) = &self.release {
            let audience = match release.pin.schema.as_str() {
                sdk::SCHEMA if self.target == sdk::home(a.issuer().id, a.subject()).link => {
                    "Publish your home publication for everyone?"
                }
                sdk::SCHEMA => "Publish this edition for everyone?",
                sdk::work::POST => "Publish this post for everyone?",
                _ => "Publish this work for everyone?",
            };
            // Start with the effect even when the identifiers fill the screen.
            rows.insert(0, audience.into());
            if release.pin.schema != sdk::SCHEMA {
                rows.insert(1, "Your feed stays unchanged.".into());
            }
        }
        let ids = self.assignment.locator.ids;
        rows.push(format!(
            "Assignment r{} at IDS {} key {} via {:?}",
            self.assignment.revision,
            ids.id,
            Address::of(&ids.key),
            self.assignment.locator.access_point
        ));
        if let Some(pin) = &self.previous {
            rows.push(format!(
                "Current release {}",
                a.uri(Link::Revision(pin.clone()))
            ));
        }
        if let Some(r) = &self.release {
            rows.push(format!(
                "Publish Version {} to everyone after sequence {}?",
                a.uri(Link::Revision(r.pin.clone())),
                self.expected
            ));
            rows.push(
                "Anyone can keep a copy. Referenced works keep their own access rules.".into(),
            );
        } else {
            rows.push(format!(
                "Unpublish Version at {} after sequence {}?",
                a.uri(self.target.clone()),
                self.expected
            ));
            rows.push(
                "Suspend only this release. Mirrors, keys and downloaded copies may survive."
                    .into(),
            );
        }
    }

    fn confirmed(
        &self,
        assignment: Option<&Assignment>,
        sequence: u64,
        release: &Option<Release>,
    ) -> bool {
        assignment == Some(&self.assignment)
            && self.expected.checked_add(1) == Some(sequence)
            && &self.release == release
    }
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
            None => format!(
                "suspension of {}",
                self.uri(Link::Revision(change.previous.context("missing version")?))
            ),
        };
        rows.push(format!(
            "Check {subject} after sequence {} at assignment r{} IDS {}? No new decision.",
            change.expected, change.assignment.revision, change.assignment.locator.ids.id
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

    fn status(&self, proof: &Proof) -> String {
        let observed = &proof.observation.body;
        let current = match &observed.release {
            Some(r) => format!("public {}", self.uri(Link::Revision(r.pin.clone()))),
            None => "suspended".into(),
        };
        format!(
            "Current sequence {} is {current} at assignment r{}.",
            observed.sequence, observed.assignment_revision
        )
    }

    pub(super) fn check_decision(&self) -> Result<Reply> {
        let change = self.changes()?.pop().context("no pending decision")?;
        let proof = self.observe(&change.target, None)?;
        let observed = &proof.observation.body;
        let sequence = observed.sequence;
        let status = if change.confirmed(
            proof.route.body.assignment.as_ref(),
            sequence,
            &observed.release,
        ) {
            if change.release.is_some() {
                format!("Public release reconciled at sequence {sequence}")
            } else {
                format!("Suspension reconciled at sequence {sequence}")
            }
        } else {
            format!(
                "Requested decision unconfirmed. {} Nothing resubmitted.",
                self.status(&proof)
            )
        };
        self.finish(&change, &proof)?;
        Ok(Reply::Text(status))
    }

    pub(super) fn inspect_suspension(&self, link: Link, expected: u64) -> Result<Reply> {
        let target = Link::Address {
            item: link.item(),
            schema: link.schema().into(),
        };
        let proof = self.observe(&target, None)?;
        let observed = &proof.observation.body;
        let pin = observed.release.as_ref().map(|r| &r.pin);
        if observed.sequence != expected || !pin.is_some_and(|p| link.matches(p)) {
            return Ok(Reply::Text(format!(
                "No suspension. {}",
                self.status(&proof)
            )));
        }
        Ok(Reply::Confirm(Request::Suspend(Box::new(Change {
            target,
            assignment: proof.route.body.assignment.context("missing assignment")?,
            expected,
            previous: pin.cloned(),
            release: None,
        }))))
    }

    pub(super) fn publication(
        &self,
        assignment: Assignment,
        expected: u64,
        release: Release,
    ) -> Result<Change> {
        let target = Link::Address {
            item: release.pin.item,
            schema: release.pin.schema.clone(),
        };
        // Before the first release there is no public observation. The IDS
        // checks sequence zero and the exact private head under its decision lock.
        let previous = if expected == 0 {
            None
        } else {
            let proof = self.observe(&target, None)?;
            ensure!(
                proof.route.body.assignment.as_ref() == Some(&assignment)
                    && proof.observation.body.sequence == expected,
                "changed public decision"
            );
            proof.observation.body.release.map(|r| r.pin)
        };
        Ok(Change {
            target,
            assignment,
            expected,
            previous,
            release: Some(release),
        })
    }

    pub(super) fn suspend(&self, change: Change) -> Result<Reply> {
        // Recheck after the user reads the prompt. A later race is settled by
        // the same placement and sequence at the IDS.
        let proof = self.observe(&change.target, None)?;
        let current = &proof.observation.body;
        if proof.route.body.assignment.as_ref() != Some(&change.assignment)
            || current.sequence != change.expected
            || current.release.as_ref().map(|r| &r.pin) != change.previous.as_ref()
        {
            return Ok(Reply::Text(format!(
                "No suspension. {}",
                self.status(&proof)
            )));
        }
        let sequence = self.decide(change)?;
        Ok(Reply::Text(format!(
            "Suspended at sequence {sequence}. Earlier copies may survive."
        )))
    }

    // Checking a lost reply can already have proved this precise release.
    // Never send it twice when resuming the rest of a post.
    pub(super) fn released(&self, change: &Change) -> Result<bool> {
        let digest = Address::of(&serde_json::to_vec(&change)?);
        if let Some((saved, proof)) = self
            .space
            .load::<(Change, Proof)>(&format!("decision/{digest}"))?
        {
            let observed = &proof.observation.body;
            ensure!(
                &saved == change
                    && change.confirmed(
                        proof.route.body.assignment.as_ref(),
                        observed.sequence,
                        &observed.release
                    ),
                "release not confirmed"
            );
            return Ok(true);
        }
        Ok(false)
    }

    pub(super) fn finish_release(&self, change: Change) -> Result<()> {
        if !self.released(&change)? {
            self.decide(change)?;
        }
        Ok(())
    }

    pub(super) fn decide(&self, change: Change) -> Result<u64> {
        ensure!(change.expected < u64::MAX, "invalid sequence");
        let mut pending = self.changes()?;
        let retry = pending.contains(&change);
        let mut resolved = false;
        // A lookup can fail before the work placement is public. Keep any
        // earlier pending decision even if a later lookup fails.
        let proof = self.client.network.change_release_journaled(
            self.client.signer,
            &change.target,
            change.expected,
            change.release.clone(),
            Some(&change.assignment),
            || {
                let guest = self.page.guest.as_ref().context("worker lost")?;
                ensure!(guest.live() && guest.waiting(), "worker lost");
                resolved = true;
                if !retry {
                    pending.push(change.clone());
                    self.space.save("decisions", &pending)?;
                }
                Ok(())
            },
        );
        if !resolved && !retry {
            return Err(PlacementUnavailable(change.target.schema() != sdk::SCHEMA).into());
        }
        let proof = proof?;
        #[cfg(feature = "test-interrupt")]
        if std::env::var_os("TN_INTERRUPT_RELEASE").is_some() {
            std::process::exit(86);
        }
        self.finish(&change, &proof)?;
        Ok(proof.observation.body.sequence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_network::{resolution::Locator, resources::Collection};

    #[test]
    fn reconcile_only_the_reviewed_decision_at_the_reviewed_assignment() -> Result<()> {
        let collection = Collection::named(Id::new()?, "tn-works");
        let item = collection.item(Address::of(b"picture"));
        let assignment = Assignment {
            collection: collection.collection,
            locator: Locator {
                ids: Credential {
                    id: Id::new()?,
                    key: [1; 32],
                },
                access_point: "first".into(),
            },
            revision: 7,
        };
        let pin = Exact {
            item,
            schema: sdk::work::PNG.into(),
            revision: 3,
            digest: Address::of(b"third"),
        };
        let release = Some(Release {
            pin: pin.clone(),
            material: None,
        });
        let mut change = Change {
            target: Link::Address {
                item,
                schema: pin.schema.clone(),
            },
            assignment: assignment.clone(),
            previous: None,
            expected: 9,
            release: release.clone(),
        };
        let mut replacement = assignment.clone();
        replacement.locator.ids.key = [2; 32];
        for decision in [release.clone(), None] {
            if decision.is_none() {
                change.previous = Some(pin.clone());
                change.release = None;
            }
            let saved = serde_json::to_vec(&change)?;
            let pending: Change = serde_json::from_slice(&saved)?;
            assert!(pending.confirmed(Some(&assignment), 10, &decision));
            assert!(!pending.confirmed(Some(&replacement), 10, &decision));
            assert!(!pending.confirmed(Some(&assignment), 11, &decision));
            assert!(!pending.confirmed(None, 10, &decision));
            let other = if decision.is_some() {
                None
            } else {
                release.clone()
            };
            assert!(!pending.confirmed(Some(&assignment), 10, &other));
        }
        Ok(())
    }
}
