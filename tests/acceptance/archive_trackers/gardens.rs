use super::releases::{follow, publish_release};
use super::*;
use crate::application_bundles as bundles;
use std::collections::BTreeSet;
use tn_app::{
    garden::{self, Entry, Review},
    kit,
};
use trust_network::{
    directory::TrackerHint,
    resources::{Link, Record},
};

#[then(
    "Jo compares a pinned review with a stable recommendation and follows Mira without either curator"
)]
fn browse(w: &mut World) -> Result<()> {
    let ops = Operators::new(&w.temp.0)?;
    let publisher = ops.mira.credential();
    let item = Collection::named(publisher.id, "applications").item(Address::of(b"crop"));
    ops.define(&ops.mira, item.collection, vec![kit::SCHEMA.into()], FIRST)?;
    let project = bundles::Project::sample()?;
    let tracker = TrackerHint {
        primary: Id::new()?,
        busy: None,
    };
    let first = project.build(&ops.mira, item, "1.3", None, tracker.clone())?;
    let pin = publish_release(&ops, &first)?;
    let current = Link::Address {
        item,
        schema: kit::SCHEMA.into(),
    };
    let exact = Link::Revision(pin.clone());
    let reviewer = Wallet::new()?;
    let advocate = Wallet::new()?;
    let annotation = |writer: &Wallet, text: &str, note: &str| -> Result<Entry> {
        Ok(Entry {
            note: note.into(),
            review: writer.sign(Review {
                edition: pin.clone(),
                text: text.into(),
            })?,
        })
    };
    let photo = annotation(
        &reviewer,
        "Keeps the editable rectangle",
        "For photographers",
    )?;
    let privacy = annotation(
        &advocate,
        "Only the dimensions leave the host with the selection",
        "Local processing",
    )?;
    let recognized = |id| {
        [reviewer.credential(), advocate.credential()]
            .into_iter()
            .find(|w| w.id == id)
    };
    let mut paths = vec![];
    // Both curators send ordinary signed directory documents. Neither gets
    // stream keys, a seed agreement or a reader grant from Mira.
    for (curator, entries) in [
        (&reviewer, vec![(exact.clone(), photo.clone())]),
        (
            &advocate,
            vec![(current.clone(), privacy), (exact.clone(), photo)],
        ),
    ] {
        let key = Collection::named(curator.id(), "reviews").item(Address::of(b"editors"));
        let publication = garden::publish(curator, key, 1, entries)?;
        let bytes = serde_json::to_vec(&publication)?;
        let offline: trust_network::Signed<Record> = serde_json::from_slice(&bytes)?;
        assert!(garden::browse(publisher, key, &offline, recognized).is_err());
        let found = garden::browse(curator.credential(), key, &offline, recognized)?;
        for path in &found {
            assert!(path.check(curator.credential(), &first.link).is_err());
            assert_eq!(path.check(publisher, &first.link)?, (pin.clone(), true));
            println!(
                "{}",
                json!({"curator":curator.id().to_string(),"reviewer":path.reviewer.to_string(),
                "review":path.review.to_string(),"directory_bytes":bytes.len(),"target":path.target,"note":path.entry.note})
            );
        }
        paths.extend(found);
    }
    assert_eq!(paths.len(), 3);
    assert_eq!(
        paths
            .iter()
            .map(|p| p.reviewer)
            .collect::<BTreeSet<_>>()
            .len(),
        2
    );
    assert_eq!(paths[0].review, paths[2].review);
    assert_ne!(paths[0].review, paths[1].review);
    assert!(
        ops.authority
            .open_collection(&ops.jo, item.collection)
            .is_err()
    );
    let issuer_header = serde_json::to_vec(&bundles::inspect(&first.file, publisher)?.signed)?;
    let manifest: trust_network::Signed<kit::Manifest> = serde_json::from_slice(&issuer_header)?;
    manifest.verify(publisher)?;
    assert_eq!(
        manifest.body.capabilities,
        ["dimensions", "prior-recipe", "manual-rectangle"]
    );

    // One separate supplier decision. No installation is possible from a
    // directory entry. Match the downloaded package to the inspected header.
    use trust_network::data::Blocks;
    let chosen = Wallet::new()?;
    provision_role(
        &ops,
        "chosen",
        "archive",
        &chosen,
        &[ops.jo.id(), ops.mira.id()],
    )?;
    let _service = start(&ops, "chosen", "archive", &[])?;
    archive::open(&ops.authority, &ops.mira, chosen.credential())?.deposit(
        Id::new()?,
        &first.objects,
        u64::MAX,
    )?;
    let pool = archive::Pool::connect(&ops.authority, &ops.jo, chosen.id(), &[chosen.id()], &())?;
    let file = first
        .link
        .recover(publisher, item, |hash| pool.fetch(chosen.id(), hash))?;
    let inspected = bundles::inspect(&file, publisher)?;
    assert_eq!(inspected.signed, manifest);
    assert!(inspected.approve(&[]).is_err());
    let installed = inspected.approve(&manifest.body.capabilities)?;
    let direct = paths[1].target.clone();
    paths.remove(0);
    let next = project.build(&ops.mira, item, "1.4", Some(&pin), tracker)?;
    let next_pin = publish_release(&ops, &next)?;
    assert_eq!(
        paths[0].check(publisher, &next.link)?,
        (next_pin.clone(), false)
    );
    assert!(paths[1].check(publisher, &next.link).is_err());
    drop(paths);
    assert!(direct.matches(&next_pin));
    ops.directory.permit_lookup(
        &ops.network,
        trust_network::Id::new()?,
        item.collection,
        ops.jo.id(),
        true,
    )?;
    let target = Target::Item(direct.item());
    let grant = ops.mira.sign(Grant {
        issuance: Id::new()?,
        subject: ops.jo.id(),
        service: ops.locator(FIRST).ids.id,
        profile: profiles::IDS.into(),
        scope: target.scope()?,
        rights: Rights::Direct(vec![target.read()]),
        through: u64::MAX,
    })?;
    ops.authority
        .open_collection(&ops.mira, item.collection)?
        .client()
        .grant(target, grant)?;
    follow(&ops, &next)?;
    assert!(!bundles::inspect(&next.file, publisher)?.authorized(&installed));
    Ok(())
}
