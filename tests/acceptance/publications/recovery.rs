//! The owner may lose the reply at each boundary. Reopen the journal with
//! the original terms and verify what an unrelated reader can actually get.
use super::releases::Studio;
use crate::{
    World, archive_trade::start, block_market::provision_role, personal_network::Node,
    resource_operators::Operators,
};
use anyhow::{Context, Result};
use cucumber::then;
use std::collections::BTreeMap;
use tn_app::{
    lineage::Change,
    releases::{
        Candidate, Target, feeds,
        publish::{Event, Publisher},
    },
};
use trust_network::{Address, Credential, Id, Wallet, archive, publications};

pub(super) fn dedicated(
    ops: &Operators,
    studio: &Studio,
    digest: Address,
) -> Result<(Node, Credential)> {
    let provider = Wallet::new()?;
    provision_role(
        ops,
        "dedicated",
        "archive",
        &provider,
        &[studio.owner.id(), ops.jo.id(), ops.mira.id()],
    )?;
    let node = start(ops, "dedicated", "archive", &[])?;
    let journal = studio.journal(ops)?;
    let publisher = studio.publisher(ops, &journal);
    let receipts = publisher.retain_at(digest, provider.credential(), studio.through)?;
    assert!(!receipts.is_empty());
    for receipt in &receipts {
        receipt.verify(provider.credential())?;
        assert_eq!(receipt.body.inventory.customer, studio.owner.id());
    }
    assert_eq!(
        publisher.retain_at(digest, provider.credential(), studio.through)?,
        receipts
    );
    Ok((node, provider.credential()))
}

#[then(
    "Notes can recover a lost submission, a lost public release and a lost listing independently"
)]
fn recover(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let mut studio = Studio::new(ops, &[])?;
    let bytes = studio.bundle(ops, 1)?;
    let options = studio.options(0);
    let digest = Address::of(&bytes);
    for (role, step) in [
        ("delivery", "submit"),
        ("delivery", "public"),
        ("latest", "public"),
        ("feed", "submit"),
    ] {
        let journal = studio.journal(ops)?;
        let publisher = studio.publisher(ops, &journal);
        let err = publisher
            .publish_with(&bytes, &options, |event| {
                if event == (Event { role, step }) {
                    anyhow::bail!("lost reply")
                }
                Ok(())
            })
            .unwrap_err();
        assert_eq!(err.to_string(), "lost reply");
    }
    let journal = studio.journal(ops)?;
    let publisher = studio.publisher(ops, &journal);
    let mut changed = options.clone();
    changed.through += 1;
    assert!(publisher.resume(digest, &changed).is_err());
    let published = publisher.resume(digest, &options)?;
    assert_eq!(published, studio.publish(ops, 1)?);
    let resolve = |uri: &str| {
        Candidate::resolve(
            &ops.authority,
            &ops.jo,
            &Target::parse(ops.network.id(), uri, None)?,
        )
    };
    let release = resolve(&published.exact_link())?;
    let latest = published.latest_link().context("missing latest link")?;
    assert_eq!(release.envelope.bundle.sha256, digest);
    assert_eq!(resolve(&latest)?.delivery, published.delivery);
    assert_eq!(
        release
            .fetch(&ops.authority, &ops.jo, studio.archive, &())?
            .0,
        bytes
    );
    assert_eq!(
        feeds::descriptor(&ops.authority, &ops.jo, release.application())?,
        studio.feed_link(ops)
    );
    assert!(
        ops.authority
            .resolve(studio.owner.id())?
            .services
            .is_empty()
    );
    assert!(ops.authority.public_provider(studio.owner.id()).is_err());
    let curator = studio.review(ops, &published, 0)?;
    let follows = local_storage::Installation::open(&ops.root.join("reader"))?.scope(
        ops.network.credential(),
        ops.jo.id(),
        "sources",
    )?;
    feeds::subscribe(
        &follows,
        ops.network.credential(),
        &studio.feed_link(ops),
        &[],
    )?;
    feeds::subscribe(
        &follows,
        ops.network.credential(),
        &curator,
        &[studio.owner.id()],
    )?;
    let report = feeds::check(&follows, &ops.authority, &ops.jo, false)?;
    assert_eq!(report.announcements.len(), 1);
    assert_eq!(report.announcements[0].recommendations.len(), 2);

    // Mira funds a copy entirely from her own public read. The cooperative
    // needs no agreement with Notes and never sees the release signing key.
    let cooperative = Wallet::new()?;
    provision_role(
        ops,
        "donated",
        "archive",
        &cooperative,
        &[ops.mira.id(), ops.jo.id()],
    )?;
    let donor = start(ops, "donated", "archive", &[])?;
    let mut blocks = BTreeMap::new();
    let mut source = archive::open(&ops.authority, &ops.mira, studio.archive)?;
    let delivery = ops.authority.public_copy(
        &ops.mira,
        &trust_network::resources::Link::Revision(published.delivery.clone()),
    )?;
    publications::copy_public(
        ops.network.credential(),
        &published.delivery,
        &delivery,
        |hash| {
            let block = source.buy(hash)?;
            blocks.insert(hash, block.clone());
            Ok(block)
        },
        std::io::sink(),
    )?;
    drop(source);
    let receipts = archive::open(&ops.authority, &ops.mira, cooperative.credential())?.deposit(
        Id::new()?,
        &blocks,
        studio.through,
    )?;
    assert!(!receipts.is_empty());
    for receipt in receipts {
        receipt.verify(cooperative.credential())?;
        assert_eq!(receipt.body.inventory.customer, ops.mira.id());
    }
    assert_eq!(
        release
            .fetch(&ops.authority, &ops.jo, cooperative.credential(), &())?
            .0,
        bytes
    );
    let journal = studio.journal(ops)?;
    for outsider in [&cooperative, &ops.mira] {
        let supplier = Publisher {
            network: &ops.authority,
            signer: outsider,
            journal: &journal,
        };
        assert!(supplier.publish(&bytes, &options).is_err());
        assert!(
            supplier
                .retain_at(digest, cooperative.credential(), studio.through)
                .is_err()
        );
    }
    let (_node, provider) = dedicated(ops, &studio, digest)?;
    drop(donor);
    let reader = resolve(&published.exact_link())?;
    assert_eq!(reader.application(), release.application());
    assert_eq!(
        reader.fetch(&ops.authority, &ops.jo, provider, &())?.0,
        bytes
    );
    assert_eq!(
        feeds::report(&follows, ops.network.credential())?
            .sources
            .len(),
        2
    );

    studio.rotate(ops)?;
    let correction = studio.publish(ops, 2)?;
    let updated = resolve(&latest)?;
    assert_eq!(updated.delivery, correction.delivery);
    assert_eq!(
        updated
            .evidence
            .lineage
            .changes_since(&release.evidence.lineage)?,
        [Change::Rotation]
    );
    assert_eq!(
        resolve(&published.exact_link())?.envelope.bundle.sha256,
        digest
    );
    Ok(())
}
