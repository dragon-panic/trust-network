use super::*;
use protocol::resolution::{KeyHistory, KeyHistoryRequest, MAX_KEY_CHANGES};

impl Directory {
    pub fn key_history(
        &self,
        admin: &Wallet,
        caller: Credential,
        request: &KeyHistoryRequest,
    ) -> Result<Signed<KeyHistory>> {
        self.authorize(admin)?;
        ensure!(caller.id == request.subject, "owner required");
        let state = self.stream(caller.id).state()?;
        let (key, revision) = state.key(self.authority)?;
        ensure!(key == caller, "current owner required");
        ensure!(
            revision <= MAX_KEY_CHANGES as u64 + 1,
            "key history too long"
        );
        let Some(Evidence::Registration(registration)) =
            state.enrollment.as_ref().map(|e| &e.evidence)
        else {
            anyhow::bail!("local signed registration required")
        };
        let recovered = state
            .changes
            .iter()
            .any(|proof| proof.approval.issuer != proof.approval.body.previous);
        let answer = admin.sign(KeyHistory {
            challenge: request.challenge,
            initial: registration.issuer,
            registration: registration.reference()?,
            recovery: recovered.then(|| registration.clone()),
            changes: state.changes,
        })?;
        ensure!(
            request.verify(&answer, self.authority, caller)? == revision,
            "incomplete key history"
        );
        Ok(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_current_owner_can_export_history_and_only_recovery_opens_registration() -> Result<()> {
        let admin = Wallet::new()?;
        let first = Wallet::new()?;
        let recovery = Wallet::new()?;
        let second = Wallet::for_id(first.id())?;
        let third = Wallet::for_id(first.id())?;
        let root = std::env::temp_dir().join(format!("irs-{}", Id::new()?));
        let open = || Directory::attach(&root, admin.credential());
        let registration = first.sign(Registration {
            network: admin.id(),
            recovery: recovery.credential(),
        })?;
        open().register(&admin, registration.clone(), None)?;
        let request = KeyHistoryRequest {
            subject: first.id(),
            challenge: Id::new()?,
        };
        let read = |owner: &Wallet| open().key_history(&admin, owner.credential(), &request);
        let initial = read(&first)?;
        assert!(initial.body.recovery.is_none());
        assert!(read(&recovery).is_err());
        let change = |old: &Wallet, approval: &Wallet, next: &Wallet, revision| -> Result<()> {
            let proposal = KeyChange {
                network: admin.id(),
                previous: old.credential(),
                next: next.credential(),
                expected_revision: revision,
            };
            open().change(
                &admin,
                ChangeProof {
                    approval: approval.sign(proposal.clone())?,
                    possession: next.sign(proposal)?,
                },
            )?;
            Ok(())
        };
        change(&first, &first, &second, 1)?;
        assert!(read(&first).is_err());
        assert!(read(&second)?.body.recovery.is_none());
        change(&second, &recovery, &third, 2)?;
        let recovered = read(&third)?;
        assert_eq!(recovered.body.registration, initial.body.registration);
        assert_eq!(recovered.body.recovery, Some(registration));
        assert_eq!(
            request.verify(&recovered, admin.credential(), third.credential())?,
            3
        );
        let other = KeyHistoryRequest {
            challenge: Id::new()?,
            ..request
        };
        assert!(
            other
                .verify(&recovered, admin.credential(), third.credential())
                .is_err()
        );
        fs::remove_dir_all(root)?;
        Ok(())
    }
}
