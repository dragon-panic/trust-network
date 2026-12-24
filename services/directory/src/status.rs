//! Status is independent of key and placement revisions. A signature can
//! remain attributable while its signer cannot open or use a circuit.
use super::*;

impl State {
    fn participation(&self) -> Participation {
        self.statuses
            .last()
            .map_or(Participation::Active, |r| r.body.status)
    }

    pub(super) fn require_active(&self) -> Result<()> {
        match self.participation() {
            Participation::Active => Ok(()),
            Participation::Suspended => anyhow::bail!("subject suspended"),
            Participation::Expelled => anyhow::bail!("subject expelled"),
        }
    }

    pub(super) fn check_transition(&self, request: SubjectStatus) -> Result<()> {
        use Participation::*;
        ensure!(
            self.statuses.len() as u64
                == request
                    .revision
                    .checked_sub(1)
                    .context("missing status revision")?,
            "status revision conflict"
        );
        ensure!(
            matches!(
                (self.participation(), request.status),
                (Active, Suspended | Expelled) | (Suspended, Active | Expelled)
            ),
            "invalid status transition"
        );
        Ok(())
    }

    fn local_subject(&self, authority: Credential, subject: Id) -> Result<()> {
        let enrolled = &self
            .enrollment
            .as_ref()
            .context("local enrollment required")?
            .key;
        enrolled.verify(authority)?;
        ensure!(enrolled.body.subject() == subject, "wrong enrolled subject");
        Ok(())
    }
}

impl Directory {
    /// Resolve both the current signing key and the right to act from one snapshot.
    /// Ordinary credential lookups still identify inactive authors.
    pub fn admission_credential(&self, subject: Id) -> Result<Credential> {
        let state = self.stream(subject).state()?;
        state.require_active()?;
        Ok(state.key(self.authority)?.0)
    }

    /// Operator view. An enrolled subject has no explicit status until the first decision.
    pub fn subject_status(&self, subject: Id) -> Result<Option<Signed<SubjectStatus>>> {
        let state = self.stream(subject).state()?;
        state.local_subject(self.authority, subject)?;
        Ok(state.statuses.last().cloned())
    }

    /// A retry recovers the receipt even if the current state has changed.
    pub fn set_status(
        &self,
        admin: &Wallet,
        request: SubjectStatus,
    ) -> Result<Signed<SubjectStatus>> {
        self.authorize(admin)?;
        ensure!(
            request.subject != admin.id(),
            "cannot suspend the network authority"
        );
        let index = usize::try_from(
            request
                .revision
                .checked_sub(1)
                .context("missing status revision")?,
        )?;
        self.stream(request.subject).decide(|state, _| {
            state.local_subject(self.authority, request.subject)?;
            if let Some(old) = state.statuses.get(index) {
                ensure!(old.body == request, "status revision conflict");
                return Ok((None, old.clone()));
            }
            state.check_transition(request)?;
            let receipt = admin.sign(request)?;
            Ok((Some(Event::Status(receipt.clone())), receipt))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Participation::*;

    #[test]
    fn only_a_fresh_operator_decision_can_restore_admission() -> Result<()> {
        let root = std::env::temp_dir().join(format!("irs-status-{}", Id::new()?));
        let admin = Wallet::new()?;
        let peer = Wallet::new()?;
        let jo = Wallet::new()?;
        let open = || Directory::attach(&root, admin.credential());
        let status = |revision, status| SubjectStatus {
            subject: jo.id(),
            revision,
            status,
        };
        let change = |revision, value| open().set_status(&admin, status(revision, value));
        let proof = jo.sign(Registration {
            network: admin.id(),
            recovery: admin.credential(),
        })?;
        assert!(change(1, Suspended).is_err());
        let site = open();
        site.register(&admin, proof.clone(), None)?;
        assert!(site.subject_status(jo.id())?.is_none());
        assert!(change(0, Suspended).is_err());
        assert!(change(2, Suspended).is_err());
        assert!(change(1, Active).is_err());
        assert!(site.set_status(&peer, status(1, Suspended)).is_err());

        let collection = Id::new()?;
        site.assign(
            &admin,
            jo.id(),
            collection,
            0,
            Locator {
                ids: peer.credential(),
                access_point: "local".into(),
            },
        )?;
        let original = site.placement(jo.id(), collection)?;
        let lost = change(1, Suspended)?;
        lost.verify(admin.credential())?;
        assert!(change(1, Expelled).is_err());
        assert!(site.register(&admin, proof.clone(), None).is_err());
        assert!(site.registered(&proof).is_err());
        assert!(site.admission_credential(jo.id()).is_err());
        assert_eq!(site.credential(jo.id())?, jo.credential());
        assert_eq!(site.placement(jo.id(), collection)?, original);
        let next = Wallet::for_id(jo.id())?;
        let body = KeyChange {
            network: admin.id(),
            previous: jo.credential(),
            next: next.credential(),
            expected_revision: 1,
        };
        assert!(
            site.change(
                &admin,
                ChangeProof {
                    approval: jo.sign(body.clone())?,
                    possession: next.sign(body)?,
                }
            )
            .is_err()
        );

        // Matching recognition from a peer cannot reinstate Jo.
        let sponsor = Directory::attach(&root, peer.credential());
        sponsor.register(
            &peer,
            jo.sign(Registration {
                network: peer.id(),
                recovery: peer.credential(),
            })?,
            None,
        )?;
        let recognition = sponsor.local_record(jo.id(), None)?;
        for _ in 0..2 {
            site.recognize(&admin, peer.credential(), recognition.clone())?;
            assert!(site.admission_credential(jo.id()).is_err());
            assert_eq!(sponsor.admission_credential(jo.id())?, jo.credential());
        }
        let restored = change(2, Active)?;
        std::thread::scope(|scope| -> Result<()> {
            let retry = scope.spawn(|| change(1, Suspended));
            assert_eq!(change(1, Suspended)?, lost);
            assert_eq!(retry.join().unwrap()?, lost);
            Ok(())
        })?;
        assert_eq!(open().subject_status(jo.id())?, Some(restored.clone()));
        assert_eq!(site.admission_credential(jo.id())?, jo.credential());

        let final_decision = change(3, Expelled)?;
        assert_eq!(change(2, Active)?, restored);
        assert!(change(4, Active).is_err());
        assert!(change(4, Suspended).is_err());
        assert!(open().register(&admin, proof, None).is_err());
        assert_eq!(open().subject_status(jo.id())?, Some(final_decision));
        assert!(open().admission_credential(jo.id()).is_err());
        open().audit_subject(jo.id())?;
        let other = Wallet::new()?;
        open().register(
            &admin,
            other.sign(Registration {
                network: admin.id(),
                recovery: admin.credential(),
            })?,
            None,
        )?;
        assert_eq!(open().admission_credential(other.id())?, other.credential());
        assert!(open().placement(other.id(), collection).is_err());
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
}
