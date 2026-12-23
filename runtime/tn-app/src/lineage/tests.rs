use super::*;
use trust_network::{
    Address, Id, Wallet,
    public::{Observation, Release},
    resolution::{Assignment, ChangeProof, KeyChange, Locator, Registration, Resolution},
    resources::{Acceptance, Collection, Content, Record, Stored},
};

fn observation(admin: &Wallet, signer: &Wallet, revision: u64) -> Result<Signed<Recognition>> {
    admin.sign(Recognition {
        network: admin.id(),
        credential: signer.credential(),
        revision,
        assignment: None,
        observed: 1,
        expires: 2,
        challenge: Id::new()?,
    })
}

fn initial(admin: &Wallet, owner: &Wallet, registration: &Signed<Registration>) -> Result<Lineage> {
    Ok(Lineage {
        current: observation(admin, owner, 1)?,
        history: admin.sign(KeyHistory {
            challenge: Id::new()?,
            initial: owner.credential(),
            registration: registration.reference()?,
            recovery: None,
            changes: vec![],
        })?,
        accepted: None,
    })
}

fn successor(
    admin: &Wallet,
    prior: &Lineage,
    approver: &Wallet,
    next: &Wallet,
    enrollment: Option<Signed<Registration>>,
) -> Result<Lineage> {
    let mut body = prior.history.body.clone();
    let change = KeyChange {
        network: admin.id(),
        previous: prior.signer(),
        next: next.credential(),
        expected_revision: prior.current.body.revision,
    };
    body.changes.push(ChangeProof {
        approval: approver.sign(change.clone())?,
        possession: next.sign(change)?,
    });
    body.recovery = enrollment;
    Ok(Lineage {
        history: admin.sign(body)?,
        current: observation(admin, next, prior.current.body.revision + 1)?,
        accepted: None,
    })
}

#[test]
fn every_step_requires_recognition_possession_and_original_approval() -> Result<()> {
    let admin = Wallet::new()?;
    let owner = Wallet::new()?;
    let recovery = Wallet::new()?;
    let registration = owner.sign(Registration {
        network: admin.id(),
        recovery: recovery.credential(),
    })?;
    let first = initial(&admin, &owner, &registration)?;
    let next = Wallet::for_id(owner.id())?;
    let second = successor(&admin, &first, &owner, &next, None)?;
    let third = successor(
        &admin,
        &second,
        &recovery,
        &Wallet::for_id(owner.id())?,
        Some(registration),
    )?;
    let restored: Lineage = serde_json::from_slice(&serde_json::to_vec(&third)?)?;
    assert_eq!(
        restored.changes_since(&first)?,
        [Change::Rotation, Change::Recovery]
    );
    assert_eq!(restored.changes_since(&second)?, [Change::Recovery]);
    assert!(second.changes_since(&third).is_err());
    let fork = successor(&admin, &first, &owner, &Wallet::for_id(owner.id())?, None)?;
    assert!(third.changes_since(&fork).is_err());
    let mut invalid = third.clone();
    for edit in 0..4 {
        let mut history = third.history.body.clone();
        match edit {
            0 => history.recovery = None,
            1 => {
                history.changes.remove(0);
            }
            2 => history.changes[0].possession.signature[0] ^= 1,
            _ => history.registration = Address::of(b"different agreement"),
        }
        invalid.history = admin.sign(history)?;
        assert!(invalid.changes_since(&first).is_err());
    }
    assert!(
        second
            .verify(admin.credential(), owner.credential())
            .is_err()
    );
    assert!(second.verify(next.credential(), next.credential()).is_err());
    Ok(())
}

fn accepted(admin: &Wallet, signer: &Wallet) -> Result<Proof> {
    let ids = Wallet::new()?;
    let collection = Collection::named(signer.id(), "releases");
    let item = collection.item(Address::of(b"editor"));
    let schema = crate::releases::SCHEMA;
    let record = signer.sign(Record {
        item,
        schema: schema.into(),
        revision: 1,
        content: Content::Value(vec![42]),
    })?;
    let pin = Record::verify(&record, signer.credential(), item, schema)?;
    let lookup = Lookup::new(signer.id(), Some(collection.collection))?;
    let assignment = Some(Assignment {
        collection: collection.collection,
        locator: Locator {
            ids: ids.credential(),
            access_point: "local".into(),
        },
        revision: 1,
    });
    let resolution = admin.sign(Resolution {
        request: lookup.reference()?,
        credential: signer.credential(),
        credential_revision: 1,
        assignment: assignment.clone(),
        service_revision: 0,
        services: vec![],
    })?;
    let receipt = ids.sign(Acceptance {
        record: pin.digest,
        resolution: resolution.reference()?,
    })?;
    let route = admin.sign(Recognition {
        assignment,
        ..observation(admin, signer, 1)?.body
    })?;
    let observation = ids.sign(Observation {
        network: admin.id(),
        item,
        schema: schema.into(),
        assignment_revision: 1,
        sequence: 1,
        release: Some(Release {
            pin,
            material: None,
        }),
        observed: 1,
        expires: 2,
        challenge: route.body.challenge,
    })?;
    Ok(Proof {
        route,
        observation,
        accepted: Some(Stored {
            record,
            lookup,
            resolution,
            receipt,
        }),
    })
}

#[test]
fn former_key_requires_same_owner_acceptance_and_cannot_be_a_successor() -> Result<()> {
    let admin = Wallet::new()?;
    let owner = Wallet::new()?;
    let registration = owner.sign(Registration {
        network: admin.id(),
        recovery: admin.credential(),
    })?;
    let first = initial(&admin, &owner, &registration)?;
    let next = successor(&admin, &first, &owner, &Wallet::for_id(owner.id())?, None)?;
    let mut old = first.clone();
    old.current = next.current.clone();
    let verify = |proof: &Lineage| proof.verify(admin.credential(), owner.credential());
    assert!(verify(&old).is_err());
    old.accepted = Some(accepted(&admin, &Wallet::new()?)?);
    assert!(verify(&old).is_err());
    old.accepted = Some(accepted(&admin, &owner)?);
    assert_eq!(verify(&old)?, 1);
    assert!(old.changes_since(&first).is_err());
    assert_eq!(next.changes_since(&old)?, [Change::Rotation]);
    let mut proof = old.accepted.take().unwrap();
    proof.observation.body.release = None;
    proof.accepted = None;
    old.accepted = Some(proof);
    assert!(verify(&old).is_err());
    Ok(())
}
