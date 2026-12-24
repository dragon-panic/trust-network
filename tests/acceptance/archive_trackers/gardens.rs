use super::releases::{follow, publish_release};
use super::*;
use crate::application_bundles::{self as bundles, catalog};
use std::collections::BTreeSet;
use tn_app::{kit, releases};
use trust_network::{
    directory::TrackerHint,
    publications::{self, Review},
    resources::{Exact, Link, Record},
};

#[then(
    "Jo compares a pinned review with a stable recommendation and follows Mira without either curator"
)]
fn browse(w: &mut World) -> Result<()> {
    let ops = Operators::new(&w.temp.0)?;
    let network = ops.network.id();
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
    let photo = catalog::entry(
        network,
        "photography",
        exact.clone(),
        "For photographers",
        Some(
            Review {
                network,
                edition: pin.clone(),
                text: "Keeps the editable rectangle".into(),
            }
            .sign(&reviewer)?,
        ),
    );
    let privacy = catalog::entry(
        network,
        "privacy",
        current.clone(),
        "Local processing",
        Some(
            Review {
                network,
                edition: pin.clone(),
                text: "Only the dimensions leave the host with the selection".into(),
            }
            .sign(&advocate)?,
        ),
    );
    let recognized = |id| {
        [reviewer.credential(), advocate.credential()]
            .into_iter()
            .find(|w| w.id == id)
    };
    let mut paths = vec![];
    // Both curators send ordinary signed directory documents. Neither gets
    // stream keys, a seed agreement or a reader grant from Mira.
    for (curator, entries) in [
        (&reviewer, vec![photo.clone()]),
        (&advocate, vec![privacy, photo]),
    ] {
        let key = Collection::named(curator.id(), "reviews").item(Address::of(b"editors"));
        let publication = catalog::publish(network, curator, key, entries)?;
        assert_eq!(publication.body.schema, publications::SCHEMA);
        let bytes = serde_json::to_vec(&publication)?;
        let offline: trust_network::Signed<Record> = serde_json::from_slice(&bytes)?;
        assert!(catalog::browse(network, publisher, key, &offline, recognized).is_err());
        let found = catalog::browse(network, curator.credential(), key, &offline, recognized)?;
        for path in &found {
            assert!(path.check(curator.credential(), &first.link).is_err());
            assert_eq!(path.check(publisher, &first.link)?, (pin.clone(), true));
            let endorsement = path.review.as_ref().unwrap();
            println!(
                "{}",
                json!({"curator":curator.id().to_string(),"reviewer":endorsement.reviewer.to_string(),
                "review":endorsement.digest.to_string(),"directory_bytes":bytes.len(),"target":path.target,"note":path.summary.as_deref()})
            );
        }
        paths.extend(found);
    }
    assert_eq!(paths.len(), 3);
    assert_eq!(
        paths
            .iter()
            .map(|p| p.review.as_ref().unwrap().reviewer)
            .collect::<BTreeSet<_>>()
            .len(),
        2
    );
    let digests: Vec<_> = paths
        .iter()
        .map(|p| p.review.as_ref().unwrap().digest)
        .collect();
    assert_eq!(digests[0], digests[2]);
    assert_ne!(digests[0], digests[1]);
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
        network: ops.network.credential(),
        subject: ops.jo.id().into(),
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

#[then(
    "Lee sees which Notes revision the photographer reviewed even after the stable link changes"
)]
fn notes_listing(_: &mut World) -> Result<()> {
    let network = Id::new()?;
    let curator = Wallet::new()?;
    let photographer = Wallet::new()?;
    let source = Collection::named(curator.id(), "reviews").item(Address::of(b"tools"));
    let item = Collection::named(Id::new()?, "releases").item(Address::of(b"notes"));
    // Neither referenced release needs to be available to read the listing.
    let reviewed = Exact {
        item,
        schema: releases::SCHEMA.into(),
        revision: 8,
        digest: Address::of(b"reviewed record"),
    };
    let review = Review {
        network,
        edition: reviewed.clone(),
        text: "Kept my captions offline".into(),
    }
    .sign(&photographer)?;
    let stable = Link::Address {
        item,
        schema: releases::SCHEMA.into(),
    };
    let selection = catalog::publish(
        network,
        &curator,
        source,
        vec![
            catalog::entry(network, "notes", stable, "Latest", Some(review.clone())),
            catalog::entry(
                network,
                "pinned",
                Link::Revision(reviewed.clone()),
                "Earlier",
                None,
            ),
            catalog::entry(
                network,
                "other",
                publications::home(network, photographer.id()).link,
                "More",
                None,
            ),
        ],
    )?;
    let recognize = |id| (id == photographer.id()).then(|| photographer.credential());
    let reader = curator.credential();
    assert!(catalog::browse(network, reader, source, &selection, |_| Some(reader)).is_err());
    assert!(catalog::browse(Id::new()?, reader, source, &selection, recognize).is_err());
    let paths = catalog::browse(network, reader, source, &selection, recognize)?;
    assert_eq!(paths.len(), 2);
    let latest = &paths[0];
    assert_eq!(latest.directory.item, source);
    assert_eq!(latest.review.as_ref().unwrap().digest, review.reference()?);
    assert!(latest.covers(network, &reviewed)?);
    assert!(latest.covers(Id::new()?, &reviewed).is_err());
    assert!(!paths[1].covers(network, &reviewed)?);

    let changed = Exact {
        revision: 9,
        digest: Address::of(b"correction"),
        ..reviewed.clone()
    };
    assert!(!latest.covers(network, &changed)?);
    assert_eq!(latest.review.as_ref().unwrap().edition, reviewed);
    assert!(paths[1].covers(network, &changed).is_err());
    Ok(())
}
