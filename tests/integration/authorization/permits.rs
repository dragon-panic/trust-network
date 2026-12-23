//! Retry through independently opened providers. Count journal entries as
//! well as permission revisions, since a no-op has a receipt of its own.
use circuit::Ncs;
use directory::{Directory, Locator, Lookup, Registration};
use std::{fs, path::Path, sync::Barrier, thread};
use trust_network::{Id, Result, Wallet, resources::Collection};

fn race<T: Send + Eq + std::fmt::Debug>(attempt: impl Fn() -> Result<T> + Sync) -> Result<T> {
    let gate = Barrier::new(2);
    let run = || {
        gate.wait();
        attempt()
    };
    thread::scope(|threads| {
        let other = threads.spawn(run);
        let first = run()?;
        assert_eq!(first, other.join().unwrap()?);
        Ok(first)
    })
}

fn entries(path: &Path) -> Result<usize> {
    let mut count = 0;
    for entry in path.read_dir()? {
        if entry?.path().extension().is_some_and(|ext| ext == "json") {
            count += 1;
        }
    }
    Ok(count)
}

#[test]
fn circuit_permission_retries_preserve_the_later_decision() -> Result<()> {
    let admin = Wallet::new()?;
    let root = std::env::temp_dir().join(format!("ncs-{}", admin.id()));
    let path = root.join(admin.id().to_string()).join("ncs");
    let reopen = || Ncs::at(&root, admin.credential());
    let actor = Id::new()?;
    let service = Id::new()?;
    let permit = |id, allowed| reopen().permit(&admin, id, actor, service, allowed);

    let noop = Id::new()?;
    let original = permit(noop, false)?;
    assert_eq!(original.body.revision, 0);
    let allow = Id::new()?;
    let accepted = race(|| permit(allow, true))?;
    accepted.verify(admin.credential())?;
    assert_eq!(accepted.body.operation, allow);
    assert_eq!(accepted.body.revision, 1);
    assert_eq!(permit(noop, false)?, original);
    reopen().check(actor, service)?;
    assert_eq!(permit(Id::new()?, false)?.body.revision, 2);
    assert_eq!(race(|| permit(allow, true))?, accepted);
    assert!(permit(allow, false).is_err());
    assert!(
        reopen()
            .permit(&admin, allow, actor, Id::new()?, true)
            .is_err()
    );
    assert!(
        reopen()
            .permit(&Wallet::new()?, allow, actor, service, true)
            .is_err()
    );
    assert!(reopen().check(actor, service).is_err());
    assert_eq!(entries(&path)?, 3);
    assert_eq!(permit(Id::new()?, true)?.body.revision, 3);
    reopen().check(actor, service)?;

    let enrolled = Id::new()?;
    reopen().bootstrap(&admin, enrolled, service)?;
    reopen().permit(&admin, Id::new()?, enrolled, service, false)?;
    reopen().bootstrap(&admin, enrolled, service)?;
    assert!(reopen().check(enrolled, service).is_err());
    assert_eq!(entries(&path)?, 6);
    fs::remove_dir_all(root)?;
    Ok(())
}

#[test]
fn lookup_permission_retries_preserve_the_later_decision() -> Result<()> {
    let admin = Wallet::new()?;
    let owner = Wallet::new()?;
    let reader = Wallet::new()?;
    let root = std::env::temp_dir().join(format!("irs-{}", admin.id()));
    let path = root
        .join(admin.id().to_string())
        .join("irs")
        .join(owner.id().to_string());
    let reopen = || Directory::attach(&root, admin.credential());
    let collection = Collection::named(owner.id(), "studio");
    let request = Lookup::new(owner.id(), Some(collection.collection))?;
    let lookup = || reopen().answer_for(&admin, reader.credential(), &request);
    let permit = |id, allowed| reopen().permit_lookup(&admin, id, collection, reader.id(), allowed);
    let noop = Id::new()?;
    assert!(permit(noop, false).is_err());
    reopen().register(
        &admin,
        owner.sign(Registration {
            network: admin.id(),
            recovery: admin.credential(),
        })?,
        None,
    )?;
    reopen().assign(
        &admin,
        owner.id(),
        collection.collection,
        0,
        Locator {
            ids: owner.credential(),
            access_point: "local".into(),
        },
    )?;

    let original = permit(noop, false)?;
    assert_eq!(original.body.revision, 0);
    let allow = Id::new()?;
    let accepted = race(|| permit(allow, true))?;
    accepted.verify(admin.credential())?;
    assert_eq!(accepted.body.operation, allow);
    assert_eq!(accepted.body.revision, 1);
    assert_eq!(permit(noop, false)?, original);
    lookup()?;
    assert_eq!(permit(Id::new()?, false)?.body.revision, 2);
    assert_eq!(race(|| permit(allow, true))?, accepted);
    assert!(permit(allow, false).is_err());
    assert!(
        reopen()
            .permit_lookup(&admin, allow, collection, Id::new()?, true)
            .is_err()
    );
    assert!(
        reopen()
            .permit_lookup(&owner, allow, collection, reader.id(), true)
            .is_err()
    );
    assert_eq!(lookup().unwrap_err().to_string(), "private assignment");
    assert_eq!(entries(&path)?, 5);
    assert_eq!(permit(Id::new()?, true)?.body.revision, 3);
    lookup()?;
    fs::remove_dir_all(root)?;
    Ok(())
}
