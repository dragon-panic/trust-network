use super::*;
use protocol::federation::Terms;
use std::{fs, thread};

fn recognition(peer: &Wallet, user: &Wallet, revision: u64) -> Result<Signed<Recognition>> {
    peer.sign(Recognition::Key {
        credential: user.credential(),
        revision,
    })
}

fn incoming(admin: &Wallet, peer: &Wallet, user: &Wallet) -> Result<Signed<Agreement>> {
    peer.sign(Agreement {
        terms: Terms {
            recipient: admin.credential(),
            subject: user.id(),
            collection: None,
            revision: 1,
            through: u64::MAX,
            withdraw: false,
        },
        record: Some(recognition(peer, user, 1)?),
    })
}

#[test]
fn concurrent_first_imports_choose_one_key_across_subjects() -> Result<()> {
    let root = std::env::temp_dir().join(format!("irs-{}", Id::new()?));
    let admin = Wallet::new()?;
    let open = || Directory::attach(&root, admin.credential());
    let a = Wallet::new()?;
    let b = Wallet::for_id(a.id())?;
    let jo = Wallet::new()?;
    let lee = Wallet::new()?;
    let import = |peer: &Wallet, user: &Wallet, n| {
        open().recognize(&admin, peer.credential(), recognition(peer, user, n)?)
    };
    let selection = || open().peer_selection(&admin, a.id());
    assert!(import(&a, &jo, 0).is_err());
    assert!(open().approve_peer(&jo, a.credential()).is_err());
    assert!(
        open()
            .approve_peer(&admin, Wallet::for_id(admin.id())?.credential())
            .is_err()
    );
    assert_eq!(selection()?, (0, None, None));
    let barrier = std::sync::Barrier::new(2);
    let (x, y) = thread::scope(|s| {
        let first = s.spawn(|| {
            barrier.wait();
            import(&a, &jo, 1)
        });
        barrier.wait();
        let other = import(&b, &lee, 1);
        (first.join().unwrap(), other)
    });
    assert_ne!(x.is_ok(), y.is_ok());
    let (winner, loser, subject) = if x.is_ok() {
        (&a, &b, &jo)
    } else {
        (&b, &a, &lee)
    };
    assert_eq!(selection()?, (1, Some(winner.credential()), None));
    assert!(import(loser, subject, 2).is_err());
    assert!(
        open()
            .consider(
                &admin,
                loser.credential(),
                incoming(&admin, loser, &admin)?,
                false
            )
            .is_err()
    );
    assert!(
        open()
            .peer_evidence(&admin, loser.credential(), subject.id(), None)
            .is_err()
    );
    assert_eq!(
        open()
            .peer_evidence(&admin, winner.credential(), subject.id(), None)?
            .body
            .revision(),
        1
    );
    assert!(open().credential(subject.id()).is_err());
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn replacing_one_peer_separates_both_directions_and_preserves_local_stops() -> Result<()> {
    let root = std::env::temp_dir().join(format!("irs-{}", Id::new()?));
    let admin = Wallet::new()?;
    let open = || Directory::attach(&root, admin.credential());
    let a = Wallet::new()?;
    let b = Wallet::for_id(a.id())?;
    let jo = Wallet::new()?;
    let lee = Wallet::new()?;
    let pa = a.credential();
    let pb = b.credential();
    let first = incoming(&admin, &a, &jo)?;
    let second = incoming(&admin, &b, &jo)?;
    let local = lee.sign(Registration {
        network: admin.id(),
        recovery: admin.credential(),
    })?;
    open().register(&admin, local, None)?;
    let send = |recipient, revision| {
        let terms = Terms {
            recipient,
            subject: lee.id(),
            collection: None,
            revision,
            through: u64::MAX,
            withdraw: false,
        };
        let expected = open().preview_offer(&admin, &terms)?.unwrap().reference()?;
        open().offer(&admin, terms, Some(expected))
    };
    assert!(send(pb, 2).is_err());
    let mut expired = first.body.clone();
    expired.terms.through = 0;
    assert!(
        open()
            .consider(&admin, pa, a.sign(expired)?, false)
            .is_err()
    );
    assert_eq!(open().peer_authority(&admin, a.id())?, None);
    let original = open().consider(&admin, pa, first.clone(), false)?;
    let offer = send(pa, 1)?;
    assert!(send(pb, 1).is_err());
    assert!(open().consider(&admin, pb, second.clone(), false).is_err());
    let sponsor = |destination| {
        open().sponsor(
            &admin,
            Sponsorship {
                destination,
                subject: lee.id(),
                purpose: Address::of(b"seat"),
                application: Address::of(b"application"),
                revision: 1,
                through: u64::MAX,
                withdraw: false,
            },
        )
    };
    assert!(sponsor(pb).is_err());
    sponsor(pa)?;
    let switch = |old, new, n| open().replace_peer(&admin, old, new, n);
    assert!(switch(pa, pb, 0).is_err());
    assert!(switch(pa, lee.credential(), 1).is_err());
    switch(pa, pb, 1)?;
    switch(pa, pb, 1)?;
    assert_eq!(
        open().peer_selection(&admin, a.id())?,
        (2, Some(pb), Some(pa))
    );
    assert!(send(pa, 1).is_err());
    assert!(sponsor(pa).is_err());
    assert!(open().consider(&admin, pa, first.clone(), false).is_err());
    let evidence = |peer| open().peer_evidence(&admin, peer, jo.id(), None);
    assert!(evidence(pa).is_err() && evidence(pb).is_err());
    send(pb, 1)?;
    sponsor(pb)?;
    open().consider(&admin, pb, second.clone(), false)?;
    assert_eq!(evidence(pb)?.issuer, pb);
    // The restore path must stop evidence for historical keys as well.
    open().suspend_imports(&admin, jo.id())?;
    assert!(evidence(pb).is_err());
    switch(pb, pa, 2)?;
    assert!(switch(pa, pb, 1).is_err());
    assert!(evidence(pa).is_err());
    assert!(open().consider(&admin, pa, first, false)? == original);
    assert!(evidence(pa).is_err());
    assert!(send(pa, 1)? == offer);
    assert_eq!(open().credential(lee.id())?, lee.credential());
    open().audit_subject(jo.id())?;
    open().audit_subject(lee.id())?;
    fs::remove_dir_all(root)?;
    Ok(())
}
