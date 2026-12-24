use super::*;
use protocol::{
    resolution::ServiceMethod,
    resources::{
        Collection,
        transfer::{Checkpoint, Import, Status},
    },
};
use std::{fs, thread};

fn register(admin: &Wallet, subject: &Wallet) -> Result<Signed<Registration>> {
    subject.sign(Registration {
        network: admin.id(),
        recovery: admin.credential(),
    })
}

fn rotate(directory: &Directory, admin: &Wallet, subject: &Wallet) -> Result<()> {
    let next = Wallet::for_id(subject.id())?;
    let change = KeyChange {
        network: admin.id(),
        previous: subject.credential(),
        next: next.credential(),
        expected_revision: 1,
    };
    directory.change(
        admin,
        ChangeProof {
            approval: subject.sign(change.clone())?,
            possession: next.sign(change)?,
        },
    )?;
    Ok(())
}

fn locator(host: &Wallet) -> Locator {
    Locator {
        ids: host.credential(),
        access_point: "offline".into(),
    }
}

fn events(directory: &Directory, subject: Id) -> Result<u64> {
    directory.stream(subject).decide(|_, n| Ok((None, n)))
}

#[test]
fn enrollment_and_service_retries_return_evidence_without_restoring_a_route() -> Result<()> {
    let admin = Wallet::new()?;
    let subject = Wallet::new()?;
    let root = std::env::temp_dir().join(format!("irs-{}", Id::new()?));
    let open = || Directory::attach(&root, admin.credential());
    let proof = register(&admin, &subject)?;
    let initial = locator(&Wallet::new()?);
    let enroll = || open().register(&admin, proof.clone(), initial.clone());
    let decisions = enroll()?;
    let service = |revision, endpoint: Option<&str>| {
        subject.sign(ServiceRegistration {
            network: admin.id(),
            subject: subject.id(),
            credential_revision: 1,
            profile: "calculator/1".into(),
            methods: endpoint
                .into_iter()
                .map(|endpoint| ServiceMethod {
                    method: "local-fifo/1".into(),
                    endpoint: endpoint.into(),
                })
                .collect(),
            revision,
        })
    };
    let publish = service(1, Some("first"))?;
    let withdraw = service(2, None)?;
    let retry = || open().register_service(&admin, publish.clone());
    let published = retry()?;
    let withdrawn = open().register_service(&admin, withdraw.clone())?;
    assert_eq!(enroll()?, decisions);
    assert!(open().register(&admin, proof.clone(), None).is_err());
    assert!(
        open()
            .register(&subject, proof.clone(), initial.clone())
            .is_err()
    );
    thread::scope(|s| -> Result<()> {
        let concurrent = s.spawn(retry);
        assert_eq!(retry()?, published);
        assert_eq!(concurrent.join().unwrap()?, published);
        Ok(())
    })?;
    assert!(
        open()
            .register_service(&admin, service(1, Some("other"))?)
            .is_err()
    );
    let routes = || -> Result<_> {
        Ok(open()
            .answer(&admin, &Lookup::new(subject.id(), None)?)?
            .body
            .services)
    };
    assert!(routes()?.is_empty());
    let next = service(3, Some("second"))?;
    open().register_service(&admin, next.clone())?;
    assert_eq!(open().register_service(&admin, withdraw)?, withdrawn);
    assert_eq!(routes()?, [next]);
    assert_eq!(events(&open(), subject.id())?, 4);
    rotate(&open(), &admin, &subject)?;
    assert!(retry().is_err());
    assert!(enroll().is_err());
    assert!(routes()?.is_empty());
    assert_eq!(events(&open(), subject.id())?, 5);
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn recover_two_moves_by_source_revision_and_exact_handoff() -> Result<()> {
    let admin = Wallet::new()?;
    let owner = Wallet::new()?;
    let a = Wallet::new()?;
    let b = Wallet::new()?;
    let root = std::env::temp_dir().join(format!("irs-{}", Id::new()?));
    let open = || Directory::attach(&root, admin.credential());
    for subject in [&owner, &a, &b] {
        open().register(&admin, register(&admin, subject)?, None)?;
    }
    let list = Collection::named(owner.id(), "studio");
    let current = || open().placement(owner.id(), list.collection);
    let assign =
        |host: &Wallet| open().assign(&admin, owner.id(), list.collection, 0, locator(host));
    let first = assign(&a)?;
    let handoff = |source, old: &Wallet, new: &Wallet, history: &[u8]| -> Result<Handoff> {
        let checkpoint = old.sign(Checkpoint {
            network: admin.id(),
            collection: list,
            definition: Address::of(b"studio"),
            source,
            destination: Some(locator(new)),
            revision: 1,
            history: Address::of(history),
        })?;
        let import = new.sign(Import {
            checkpoint: checkpoint.reference()?,
            verified_revision: 1,
            status: Status::ReadyForSwitch,
        })?;
        Ok(Handoff { checkpoint, import })
    };
    let out = handoff(current()?, &a, &b, b"Friday")?;
    let conflict = handoff(current()?, &a, &b, b"Saturday")?;
    let retry = || open().switch(&admin, out.clone());
    let moved = retry()?;
    assert_eq!(retry()?, moved);
    assert!(open().switch(&admin, conflict).is_err());
    let back = handoff(current()?, &b, &a, b"Friday")?;
    open().switch(&admin, back)?;
    assert_eq!(assign(&a)?, first);
    assert!(assign(&b).is_err());
    assert!(open().switch(&owner, out.clone()).is_err());
    thread::scope(|s| -> Result<()> {
        let concurrent = s.spawn(retry);
        assert_eq!(retry()?, moved);
        assert_eq!(concurrent.join().unwrap()?, moved);
        Ok(())
    })?;
    assert_eq!(current()?.revision, 3);
    assert_eq!(current()?.locator, locator(&a));
    rotate(&open(), &admin, &b)?;
    assert!(retry().is_err());
    assert_eq!(events(&open(), owner.id())?, 4);
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn recovery_suspension_survives_a_delayed_peer_import() -> Result<()> {
    let admin = Wallet::new()?;
    let peer = Wallet::new()?;
    let owner = Wallet::new()?;
    let root = std::env::temp_dir().join(format!("irs-{}", Id::new()?));
    let open = || Directory::attach(&root, admin.credential());
    let record = peer.sign(Recognition::Key {
        credential: owner.credential(),
        revision: 2,
    })?;
    let recognize = || open().recognize(&admin, peer.credential(), record.clone());
    recognize()?;
    assert!(open().credential(owner.id()).is_err());
    assert!(
        matches!(open().peer_evidence(&admin, peer.credential(), owner.id(), None)?.body, Recognition::Key {credential,..} if credential==owner.credential())
    );
    open().suspend_imports(&admin, owner.id())?;
    assert!(open().credential(owner.id()).is_err());
    recognize()?;
    assert!(open().credential(owner.id()).is_err());
    assert!(
        open()
            .peer_evidence(&admin, peer.credential(), owner.id(), None)
            .is_err()
    );
    assert_eq!(events(&open(), owner.id())?, 2);
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn withdrawal_targets_one_peer_revision_even_after_a_later_import() -> Result<()> {
    let admin = Wallet::new()?;
    let peer = Wallet::new()?;
    let owner = Wallet::new()?;
    let rotated = Wallet::for_id(owner.id())?;
    let root = std::env::temp_dir().join(format!("irs-{}", Id::new()?));
    let open = || Directory::attach(&root, admin.credential());
    let import = |credential, revision| {
        open().recognize(
            &admin,
            peer.credential(),
            peer.sign(Recognition::Key {
                credential,
                revision,
            })?,
        )
    };
    let withdraw =
        |revision| open().withdraw(&admin, peer.credential(), owner.id(), None, revision);
    import(owner.credential(), 2)?;
    assert!(withdraw(1).is_err());
    withdraw(2)?;
    assert!(import(owner.credential(), 1).is_err());
    assert!(import(rotated.credential(), 2).is_err());
    assert!(open().credential(owner.id()).is_err());
    import(rotated.credential(), 3)?;
    thread::scope(|s| -> Result<()> {
        let delayed = s.spawn(|| withdraw(2));
        import(owner.credential(), 2)?;
        delayed.join().unwrap()?;
        Ok(())
    })?;
    assert!(open().credential(owner.id()).is_err());
    assert!(
        matches!(open().peer_evidence(&admin, peer.credential(), owner.id(), None)?.body, Recognition::Key {credential,..} if credential==rotated.credential())
    );
    assert!(
        open()
            .withdraw(&owner, peer.credential(), owner.id(), None, 2)
            .is_err()
    );
    assert!(
        open()
            .withdraw(
                &admin,
                Wallet::for_id(peer.id())?.credential(),
                owner.id(),
                None,
                2
            )
            .is_err()
    );
    import(owner.credential(), 4)?;
    assert!(withdraw(3).is_err());
    assert!(open().credential(owner.id()).is_err());
    assert!(
        matches!(open().peer_evidence(&admin, peer.credential(), owner.id(), None)?.body, Recognition::Key {credential,..} if credential==owner.credential())
    );
    assert_eq!(events(&open(), owner.id())?, 4);
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn scoped_agreement_cannot_roll_back_a_withdrawn_direct_placement() -> Result<()> {
    let admin = Wallet::new()?;
    let peer = Wallet::new()?;
    let owner = Wallet::new()?;
    let root = std::env::temp_dir().join(format!("irs-{}", Id::new()?));
    let open = || Directory::attach(&root, admin.credential());
    let collection = Id::new()?;
    let placement = |revision| {
        peer.sign(Recognition::Placement {
            subject: owner.id(),
            assignment: Assignment {
                collection,
                locator: locator(&peer),
                revision,
            },
        })
    };
    let offer = |revision| {
        peer.sign(Agreement {
            terms: protocol::federation::Terms {
                recipient: admin.credential(),
                subject: owner.id(),
                collection: Some(collection),
                revision: 1,
                through: federation::now()? + 300,
                withdraw: false,
            },
            record: Some(placement(revision)?),
        })
    };
    let import = || open().recognize(&admin, peer.credential(), placement(2)?);
    let withdraw = || open().withdraw(&admin, peer.credential(), owner.id(), Some(collection), 2);
    let scoped = offer(2)?;
    let consider = |agreement| open().consider(&admin, peer.credential(), agreement, false);
    open().register(&admin, register(&admin, &owner)?, None)?;
    import()?;
    assert!(consider(scoped.clone()).is_err());
    withdraw()?;
    assert!(consider(offer(1)?).is_err());
    assert!(open().placement(owner.id(), collection).is_err());
    let original = consider(scoped.clone())?;
    assert!(withdraw().is_err());
    assert!(open().placement(owner.id(), collection).is_err());
    assert_eq!(
        open()
            .peer_evidence(&admin, peer.credential(), owner.id(), Some(collection))?
            .body
            .revision(),
        2
    );
    open().consider(&admin, peer.credential(), scoped.clone(), true)?;
    assert!(consider(scoped)? == original);
    assert!(import().is_err());
    assert!(
        open()
            .recognize(&admin, peer.credential(), placement(3)?)
            .is_err()
    );
    assert!(open().placement(owner.id(), collection).is_err());
    assert_eq!(events(&open(), owner.id())?, 5);
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn contribution_switch_requires_the_exact_pair_of_attestations() -> Result<()> {
    use protocol::contributions::transfer::{Checkpoint, Handoff, Import};
    let admin = Wallet::new()?;
    let owner = Wallet::new()?;
    let a = Wallet::new()?;
    let b = Wallet::new()?;
    let root = std::env::temp_dir().join(format!("irs-{}", Id::new()?));
    let open = || Directory::attach(&root, admin.credential());
    for subject in [&owner, &a, &b] {
        open().register(&admin, register(&admin, subject)?, None)?;
    }
    let collection = Collection::named(owner.id(), "activity");
    open().assign(&admin, owner.id(), collection.collection, 0, locator(&a))?;
    let current = || open().placement(owner.id(), collection.collection);
    let source = current()?;
    let attest = |state, verified_index| -> Result<_> {
        let checkpoint = a.sign(Checkpoint {
            network: admin.id(),
            collection,
            source: source.clone(),
            destination: locator(&b),
            index: 47,
            state: Address::of(state),
        })?;
        let import = b.sign(Import {
            checkpoint: checkpoint.reference()?,
            verified_index,
        })?;
        Ok(Handoff { checkpoint, import })
    };
    let accepted = attest(b"Sunday", 47)?;
    let other = attest(b"Monday", 47)?;
    let mixed = Handoff {
        checkpoint: accepted.checkpoint.clone(),
        import: other.import.clone(),
    };
    let switch = |proof| open().switch_contributions(&admin, proof);
    assert!(switch(mixed).is_err());
    assert!(switch(attest(b"Sunday", 46)?).is_err());
    assert_eq!(current()?, source);
    let record = switch(accepted.clone())?;
    assert_eq!(switch(accepted)?, record);
    assert!(switch(other).is_err());
    assert_eq!(current()?.locator, locator(&b));
    assert_eq!(current()?.revision, 2);
    assert_eq!(events(&open(), owner.id())?, 3);
    fs::remove_dir_all(root)?;
    Ok(())
}
