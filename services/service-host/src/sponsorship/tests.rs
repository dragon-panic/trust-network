use super::*;
use directory::{ChangeProof, KeyChange, Participation, SubjectStatus};

#[test]
fn withdrawal_delivered_first_closes_the_private_mapping_without_enrollment() -> Result<()> {
    let root = std::env::temp_dir().join(format!("tn-visit-{}", Id::new()?));
    let local = Wallet::new()?;
    let foreign = Wallet::new()?;
    let sync = Wallet::new()?;
    let group = Wallet::new()?;
    let provider = Wallet::new()?;
    let guest = Wallet::new()?;
    let source = Wallet::new()?;
    let directory = Directory::attach(&root, local.credential());
    let sponsor = Directory::attach(&root, foreign.credential());
    let application = |signer: &Wallet, authority: &Wallet| {
        signer.sign(Registration {
            network: authority.id(),
            recovery: authority.credential(),
        })
    };
    for signer in [&sync, &group, &provider] {
        directory.register(&local, application(signer, &local)?, None)?;
    }
    let locator = Locator {
        ids: provider.credential(),
        access_point: "local".into(),
    };
    directory.assign(
        &local,
        group.id(),
        group::collection(group.id()).collection,
        0,
        locator.clone(),
    )?;
    sponsor.register(&foreign, application(&source, &foreign)?, None)?;
    let app = application(&guest, &local)?;
    let mandate = local.sign(Mandate {
        sponsor: foreign.credential(),
        synchronizer: sync.credential(),
        group: group.credential(),
        provider: provider.credential(),
        purpose: Address::of(b"visit"),
        through: now()? + 3600,
    })?;
    let authority = Authority::local(local.credential(), &root.join("offline"))?;
    let office = Office {
        root: &root,
        directory: &directory,
        operator: &local,
        authority: &authority,
        group: &group,
        locator: &locator,
    };
    let terms = Sponsorship {
        destination: local.credential(),
        subject: source.id(),
        purpose: mandate.body.purpose,
        application: app.reference()?,
        revision: 1,
        through: mandate.body.through,
        withdraw: false,
    };
    let admission = sponsor.sponsor(&foreign, terms.clone())?;
    let mut update = Sponsorship {
        revision: 2,
        ..terms
    };
    update.application = Address::of(b"another");
    assert!(sponsor.sponsor(&foreign, update.clone()).is_err());
    update.application = app.reference()?;
    sponsor.set_status(
        &foreign,
        SubjectStatus {
            subject: source.id(),
            revision: 1,
            status: Participation::Suspended,
        },
    )?;
    assert!(sponsor.sponsor(&foreign, update.clone()).is_err());
    update.withdraw = true;
    let closure = sponsor.sponsor(&foreign, update.clone())?;
    assert_eq!(closure, sponsor.sponsor(&foreign, update.clone())?);
    update.withdraw = false;
    update.revision = 3;
    assert!(sponsor.sponsor(&foreign, update).is_err());
    sponsor.audit_subject(source.id())?;
    let send = |evidence: &Signed<Sponsorship>| {
        let request = sync.sign(Synchronize {
            mandate: mandate.reference()?,
            evidence: evidence.reference()?,
        })?;
        office.synchronize(
            &mandate,
            evidence,
            &request,
            (!evidence.body.withdraw).then_some(&app),
        )
    };
    assert_eq!(send(&closure)?, None);
    assert_eq!(send(&closure)?, None);
    assert_eq!(
        send(&admission).unwrap_err().to_string(),
        "withdrawn sponsorship"
    );
    assert!(!directory.visitor_enrolled(&app)?);
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn local_credential_rotation_preserves_the_original_application_but_never_revives_it() -> Result<()>
{
    let root = std::env::temp_dir().join(format!("tn-visit-{}", Id::new()?));
    let admin = Wallet::new()?;
    let first = Wallet::new()?;
    let next = Wallet::for_id(first.id())?;
    let directory = Directory::attach(&root, admin.credential());
    let application = |signer: &Wallet| {
        signer.sign(Registration {
            network: admin.id(),
            recovery: admin.credential(),
        })
    };
    let proof = application(&first)?;
    directory.register(&admin, proof.clone(), None)?;
    let change = KeyChange {
        network: admin.id(),
        previous: first.credential(),
        next: next.credential(),
        expected_revision: 1,
    };
    directory.change(
        &admin,
        ChangeProof {
            approval: first.sign(change.clone())?,
            possession: next.sign(change)?,
        },
    )?;
    assert!(directory.visitor_enrolled(&proof)?);
    assert!(directory.visitor_enrolled(&application(&next)?).is_err());
    assert!(directory.registered(&proof).is_err());
    assert_eq!(
        directory.admission_credential(first.id())?,
        next.credential()
    );
    directory.set_status(
        &admin,
        SubjectStatus {
            subject: first.id(),
            revision: 1,
            status: Participation::Suspended,
        },
    )?;
    assert!(directory.visitor_enrolled(&proof).is_err());
    std::fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn sponsor_choice_spans_subjects_and_mandates_until_explicit_replacement() -> Result<()> {
    let root = std::env::temp_dir().join(format!("tn-visit-{}", Id::new()?));
    let local = Wallet::new()?;
    let sponsor = Wallet::new()?;
    let changed = Wallet::for_id(sponsor.id())?;
    let sync = Wallet::new()?;
    let group = Wallet::new()?;
    let provider = Wallet::new()?;
    let directory = Directory::attach(&root, local.credential());
    let apply = |actor: &Wallet| {
        actor.sign(Registration {
            network: local.id(),
            recovery: local.credential(),
        })
    };
    for actor in [&sync, &group, &provider] {
        directory.register(&local, apply(actor)?, None)?;
    }
    let locator = Locator {
        ids: provider.credential(),
        access_point: "local".into(),
    };
    directory.assign(
        &local,
        group.id(),
        group::collection(group.id()).collection,
        0,
        locator.clone(),
    )?;
    let authority = Authority::local(local.credential(), &root.join("offline"))?;
    let office = Office {
        root: &root,
        directory: &directory,
        operator: &local,
        authority: &authority,
        group: &group,
        locator: &locator,
    };
    let deadline = now()? + 3600;
    let guest = apply(&Wallet::new()?)?;
    // A withdrawal delivered first is itself a durable decision. It needs
    // no roster I/O, even when the destination's IDS is offline.
    let send = |peer: &Wallet, subject, purpose, withdraw, app: Option<&Signed<Registration>>| {
        let mandate = local.sign(Mandate {
            sponsor: peer.credential(),
            synchronizer: sync.credential(),
            group: group.credential(),
            provider: provider.credential(),
            purpose,
            through: deadline,
        })?;
        let proof = peer.sign(Sponsorship {
            destination: local.credential(),
            subject,
            purpose,
            application: guest.reference()?,
            revision: if withdraw { 2 } else { 1 },
            through: deadline,
            withdraw,
        })?;
        let request = sync.sign(Synchronize {
            mandate: mandate.reference()?,
            evidence: proof.reference()?,
        })?;
        office.synchronize(&mandate, &proof, &request, app)
    };
    let lee = Id::new()?;
    let jo = Id::new()?;
    let class = Address::of(b"workshop");
    let reading = Address::of(b"reading");
    let same_guid = Wallet::for_id(local.id())?;
    assert!(send(&same_guid, lee, class, true, None).is_err());
    let wrong = apply(&Wallet::new()?)?;
    assert!(send(&changed, lee, class, true, Some(&wrong)).is_err());
    assert_eq!(directory.peer_authority(&local, sponsor.id())?, None);
    assert_eq!(send(&sponsor, lee, class, true, None)?, None);
    assert_eq!(
        directory.peer_authority(&local, sponsor.id())?,
        Some(sponsor.credential())
    );
    for (subject, purpose) in [(lee, class), (jo, class), (lee, reading), (jo, reading)] {
        assert!(send(&changed, subject, purpose, true, None).is_err());
    }
    directory.replace_peer(&local, sponsor.credential(), changed.credential(), 1)?;
    // Old proofs, including exact retries and instructions about a new
    // local purpose, cannot change authority after replacement.
    assert!(send(&sponsor, lee, class, true, None).is_err());
    assert!(send(&sponsor, jo, reading, true, None).is_err());
    assert_eq!(send(&changed, jo, reading, true, None)?, None);
    assert_eq!(send(&changed, jo, reading, true, None)?, None);
    assert_eq!(
        directory.peer_authority(&local, sponsor.id())?,
        Some(changed.credential())
    );
    directory.replace_peer(&local, changed.credential(), sponsor.credential(), 2)?;
    assert_eq!(send(&sponsor, lee, class, true, None)?, None);
    assert_eq!(
        send(&sponsor, lee, class, false, Some(&guest))
            .unwrap_err()
            .to_string(),
        "withdrawn sponsorship"
    );
    assert!(!directory.visitor_enrolled(&guest)?);
    std::fs::remove_dir_all(root)?;
    Ok(())
}
