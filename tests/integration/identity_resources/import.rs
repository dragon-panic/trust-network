use identity::collections::Collections;
use std::{fs, thread};
use trust_network::{
    Address, Id, Result,
    resolution::Locator,
    resources::{Collection, Content, Definition, Record, transfer::Status},
};

#[test]
fn handoff_recovery_requires_current_lookup_but_never_reinstalls_history() -> Result<()> {
    let root = std::env::temp_dir().join(format!("import-{}", Id::new()?));
    let lab = lab::Lab::initialize(&root, false)?;
    let admin = lab.wallet("network")?;
    let owner = lab.wallet("mira")?;
    let source = lab.wallet("ids")?;
    let replacement = lab.wallet("observer")?;
    let directory = lab.directory()?;
    let list = Collection::named(owner.id(), "media/watchlist/1");
    let assignment = directory.placement(list.subject, list.collection)?;
    let destination = Locator {
        ids: replacement.credential(),
        access_point: "replacement".into(),
    };
    let schema = "notes/plain/1";
    let item = list.item(Address::of(b"Friday"));
    let value = |revision| {
        owner.sign(Record {
            item,
            revision,
            schema: schema.into(),
            content: Content::Value(vec![revision as u8]),
        })
    };
    let (backup, package) = lab.session(&owner, &source, "ids/2", |c| {
        let mut client = service_host::resource_client(&lab, &source, c)?;
        client.define(Definition {
            collection: list,
            schemas: vec![schema.into()],
            metadata: Default::default(),
        })?;
        client.submit(1, value(1)?)?;
        let backup = client.export(list, &assignment, None)?;
        client.submit(1, value(2)?)?;
        Ok((backup, client.export(list, &assignment, Some(destination))?))
    })?;
    let lookup = |q: &directory::Lookup| directory.answer_for(&admin, replacement.credential(), q);
    let reopen = || Collections::new(&lab.providers, &replacement, admin.credential());
    let permit =
        |allowed| directory.permit_lookup(&admin, Id::new()?, list, replacement.id(), allowed);
    permit(true)?;
    assert!(reopen().recover_import(package.clone(), lookup).is_err());
    let partial = reopen().import(backup.clone(), lookup)?;
    assert_eq!(partial.import.body.status, Status::PendingReconciliation);
    let retry = || reopen().import(package.clone(), lookup);
    let final_receipt = thread::scope(|scope| -> Result<_> {
        let second = scope.spawn(retry);
        let receipt = retry()?;
        assert_eq!(second.join().unwrap()?, receipt);
        Ok(receipt)
    })?;
    assert_eq!(final_receipt.import.body.status, Status::ReadyForSwitch);
    assert_eq!(reopen().import(backup.clone(), lookup)?, partial);
    permit(false)?;
    assert_eq!(retry().unwrap_err().to_string(), "private assignment");
    directory.switch(&admin, final_receipt.clone())?;

    let ids = reopen();
    let mut client =
        client::ResourceClient::new(admin.credential(), replacement.credential(), |request| {
            ids.handle(owner.credential(), request, lookup)
        });
    client.submit(2, value(3)?)?;
    assert_eq!(retry()?, final_receipt);
    assert_eq!(
        reopen()
            .with_revision_limit(1)
            .recover_import(package.clone(), lookup)?,
        final_receipt
    );
    assert_eq!(reopen().import(backup, lookup)?, partial);
    assert_eq!(client.read(item, schema)?.record, value(3)?);

    let mut corrupt = package.clone();
    corrupt.records.pop();
    assert!(reopen().import(corrupt, lookup).is_err());
    let mut unrelated = package.clone();
    let mut checkpoint = unrelated.checkpoint.body.clone();
    checkpoint
        .destination
        .as_mut()
        .unwrap()
        .access_point
        .push('x');
    unrelated.checkpoint = source.sign(checkpoint)?;
    assert!(reopen().import(unrelated, lookup).is_err());
    let fresh = Collections::new(&root, &replacement, admin.credential());
    assert!(fresh.import(package, lookup).is_err());
    let stream = lab
        .providers
        .join(replacement.id().to_string())
        .join("collections")
        .join(admin.credential().storage_key().to_string())
        .join(list.subject.to_string())
        .join(list.collection.to_string());
    assert_eq!(
        stream
            .read_dir()?
            .filter_map(|p| p.ok())
            .filter(|p| p.path().extension().is_some_and(|e| e == "json"))
            .count(),
        3
    );
    fs::remove_dir_all(root)?;
    Ok(())
}
