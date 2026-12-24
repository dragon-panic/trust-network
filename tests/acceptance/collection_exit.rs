use super::{
    World,
    resource_operators::{FIRST, Operators, SECOND},
};
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use files::photo::{self, Crop, Photo};
use service_host::endpoint::pipe;
use std::collections::BTreeMap;
use trust_network::{
    Address, Id, Inventory, Signed, Statement, Wallet,
    authorization::{Grant, Rights},
    resources::{
        Collection, Content, Cursor, Exact, Item, Record, Reply, Request, Target,
        transfer::{Handoff, Package, Status},
    },
    routing::RoutedCollection,
};
use trust_tests::media::{
    Edition, Segment,
    watchlist::{self, Entry},
};

#[derive(Default)]
pub struct Case {
    open: Option<RoutedCollection>,
    original: Option<Signed<Record>>,
    grant: Option<Signed<Grant>>,
    former: Option<Wallet>,
    checkpoint: Option<Package>,
    evidence: Option<Handoff>,
    cursors: Vec<(Target, Cursor)>,
    edition: Option<Signed<Edition>>,
    receipt: Option<Signed<Inventory>>,
    photo: Option<Exact>,
}

fn list(ops: &Operators, name: &str) -> Collection {
    Collection::named(ops.mira.id(), name)
}
fn watch(ops: &Operators) -> Collection {
    watchlist::collection(ops.mira.id())
}
fn read_grant(ops: &Operators, target: Target, host: &str) -> Result<Signed<Grant>> {
    ops.mira.sign(Grant {
        issuance: Id::new()?,
        network: ops.network.credential(),
        subject: ops.jo.id().into(),
        service: ops.locator(host).ids.id,
        profile: "ids/2".into(),
        scope: target.scope()?,
        rights: Rights::Direct(vec![target.read()]),
        through: u64::MAX,
    })
}
fn value(owner: &Wallet, item: Item, schema: &str, revision: u64) -> Result<Signed<Record>> {
    owner.sign(Record {
        item,
        schema: schema.into(),
        revision,
        content: Content::Value(format!("version {revision}").into_bytes()),
    })
}

#[given("Mira has an open watchlist circuit and a grant naming the first provider")]
fn connected(w: &mut World) -> Result<()> {
    let ops = Operators::new(&w.temp.0)?;
    let list = watch(&ops);
    ops.define(
        &ops.mira,
        list,
        vec![Entry::SCHEMA.into(), Inventory::SCHEMA.into()],
        FIRST,
    )?;
    let (_, parcel) = objects::pack(&[0x47; 188])?;
    let edition = ops.mira.sign(Edition {
        title: "Night ferry".into(),
        root: parcel.root,
        segments: vec![Segment {
            bytes: 188,
            duration_us: 1_000_000,
        }],
    })?;
    let record =
        Entry::new(&edition, ops.mira.credential(), Some("Friday".into()))?.sign(&ops.mira, 0)?;
    let mut route = ops.authority.open_collection(&ops.mira, list)?;
    let target = Target::Item(record.body.item);
    let grant = read_grant(&ops, target, FIRST)?;
    let archive = Wallet::new()?;
    let mut blocks = parcel
        .blocks
        .iter()
        .map(|bytes| archive::Block::of(bytes))
        .collect::<Result<Vec<_>>>()?;
    blocks.sort_by_key(|b| b.hash);
    let inventory = archive::Retention {
        customer: ops.mira.id(),
        agreement: Id::new()?,
        blocks,
        through: u64::MAX,
    };
    let receipt = archive.sign(Inventory {
        quote: Address::of(b"storage terms"),
        bytes: inventory.bytes()?,
        inventory,
    })?;
    {
        let mut client = route.client();
        client.submit(1, record.clone())?;
        client.submit(
            1,
            ops.mira.sign(Record {
                item: list.item(receipt.reference()?),
                schema: Inventory::SCHEMA.into(),
                revision: 1,
                content: Content::Value(serde_json::to_vec(&receipt)?),
            })?,
        )?;
        let mut removed = Entry::new(&edition, ops.mira.credential(), None)?;
        let old_film = ops.mira.sign(Edition {
            title: "Old cut".into(),
            ..edition.body.clone()
        })?;
        removed.edition = old_film.reference()?;
        client.submit(1, removed.sign(&ops.mira, 0)?)?;
        client.submit(1, watchlist::remove(&ops.mira, removed.edition, 1)?)?;
        client.grant(target, grant.clone())?;
        let snapshot = client.snapshot(target)?;
        w.handoff.cursors.push((target, snapshot.cursor));
    }
    ops.directory.permit_lookup(
        &ops.network,
        trust_network::Id::new()?,
        list,
        ops.jo.id(),
        true,
    )?;
    ops.authority
        .open_collection(&ops.jo, list)?
        .client()
        .read(record.body.item, Entry::SCHEMA)?;
    assert!(
        ops.authority
            .open_collection(&ops.jo, list)?
            .client()
            .describe(list)
            .is_err()
    );
    w.handoff.open = Some(route);
    w.handoff.receipt = Some(receipt);
    w.handoff.edition = Some(edition);
    w.handoff.original = Some(record);
    w.handoff.grant = Some(grant);
    w.operators = Some(ops);
    Ok(())
}

#[when("the first provider freezes writes and the replacement verifies the export")]
fn freeze(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let package = ops.export(watchlist::COLLECTION, Some(SECOND))?;
    assert_eq!(package.checkpoint.body.revision, 4);
    assert_eq!(package.records[3].record.body.content, Content::Removed);
    let mut old = w.handoff.open.as_mut().unwrap().client();
    let item = w.handoff.original.as_ref().unwrap().body.item;
    assert_eq!(
        old.submit(1, value(&ops.mira, item, Entry::SCHEMA, 2)?)
            .unwrap_err()
            .to_string(),
        "collection frozen"
    );
    let (target, cursor) = w.handoff.cursors[0];
    assert_eq!(
        old.poll(target, cursor).unwrap_err().to_string(),
        "collection frozen"
    );
    assert_eq!(ops.export(watchlist::COLLECTION, Some(SECOND))?, package);
    let mut bad = package.clone();
    bad.records.pop();
    assert!(
        ops.stage(watchlist::COLLECTION, SECOND, &bad)
            .unwrap_err()
            .to_string()
            .contains("incomplete")
    );
    let evidence = ops.stage(watchlist::COLLECTION, SECOND, &package)?;
    assert_eq!(evidence.import.body.status, Status::ReadyForSwitch);
    assert_eq!(
        ops.stage(watchlist::COLLECTION, SECOND, &package)?,
        evidence
    );
    w.handoff.evidence = Some(evidence);
    w.handoff.checkpoint = Some(package);
    Ok(())
}

#[when("the IRS switches the assignment at the expected revision")]
fn switch(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let evidence = w.handoff.evidence.as_ref().unwrap();
    let mut forged = evidence.clone();
    forged.import.body.verified_revision += 1;
    assert!(ops.switch(&forged).is_err());
    ops.switch(evidence)?;
    ops.switch(evidence)?;
    assert!(ops.switch(&forged).is_err());
    assert_eq!(
        ops.directory
            .placement(ops.mira.id(), watch(ops).collection)?
            .revision,
        2
    );
    Ok(())
}

#[then("the first provider rejects the next edit on the open circuit")]
fn old_writer(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let item = w.handoff.original.as_ref().unwrap().body.item;
    let failure = w
        .handoff
        .open
        .as_mut()
        .unwrap()
        .client()
        .submit(1, value(&ops.mira, item, Entry::SCHEMA, 2)?)
        .unwrap_err();
    ensure!(
        failure.to_string().contains("private assignment")
            || failure.to_string().contains("wrong IDS destination"),
        "{failure}"
    );
    ops.stop(FIRST)?;
    Ok(())
}

fn refuse_old(ops: &Operators, target: Target, grant: &Signed<Grant>, host: &str) -> Result<()> {
    let locator = ops.locator(host);
    let stream = pipe::connect(std::path::Path::new(&locator.access_point))?;
    let mut channel = stream.channel(ops.network.credential(), &ops.mira, locator.ids, "ids/2")?;
    let request = Request::Grant(target, Box::new(grant.clone()));
    let failure = channel
        .call::<_, Reply>(request.pattern(), &request)
        .unwrap_err();
    assert_eq!(failure.to_string(), "wrong grant target");
    Ok(())
}

#[then("the replacement rejects the first provider's grant")]
fn previous(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let (target, cursor) = w.handoff.cursors[0];
    refuse_old(ops, target, w.handoff.grant.as_ref().unwrap(), SECOND)?;
    let mut route = ops.authority.open_collection(&ops.mira, watch(ops))?;
    let mut client = route.client();
    assert!(client.poll(target, cursor).is_err());
    assert_ne!(client.snapshot(target)?.cursor, cursor);
    let item = w.handoff.original.as_ref().unwrap().body.item;
    let error = ops
        .authority
        .open_collection(&ops.jo, watch(ops))?
        .client()
        .read(item, Entry::SCHEMA)
        .unwrap_err();
    assert_eq!(error.to_string(), "resource permission denied");
    Ok(())
}

#[when("Mira obtains fresh authority at the replacement")]
fn fresh(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let target = w.handoff.cursors[0].0;
    let grant = read_grant(ops, target, SECOND)?;
    ops.authority
        .open_collection(&ops.mira, watch(ops))?
        .client()
        .grant(target, grant)?;
    ops.stop(SECOND)?;
    ops.start(SECOND)?;
    Ok(())
}

#[then("she reads identical signed bytes at the original address")]
fn identical(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let original = w.handoff.original.as_ref().unwrap();
    let edition = w.handoff.edition.as_ref().unwrap();
    let mut owner = ops.authority.open_collection(&ops.mira, watch(ops))?;
    let mut client = owner.client();
    let stored = client.read(original.body.item, Entry::SCHEMA)?;
    assert_eq!(
        serde_json::to_vec(&stored.record)?,
        serde_json::to_vec(original)?
    );
    assert_eq!(Entry::decode(&stored)?.edition, edition.reference()?);
    assert_eq!(
        stored,
        ops.authority
            .open_collection(&ops.jo, watch(ops))?
            .client()
            .read(original.body.item, Entry::SCHEMA)?
    );
    let receipt = w.handoff.receipt.as_ref().unwrap();
    let filed = client.read(watch(ops).item(receipt.reference()?), Inventory::SCHEMA)?;
    filed.record.verify(ops.mira.credential())?;
    let Content::Value(bytes) = filed.record.body.content else {
        anyhow::bail!("missing receipt")
    };
    let retained: Signed<Inventory> = serde_json::from_slice(&bytes)?;
    retained.verify(receipt.issuer)?;
    assert_eq!(&retained, receipt);
    let package = w.handoff.checkpoint.as_ref().unwrap();
    let removed = package.records[3].record.body.item;
    let former = package.records[2].verify(
        ops.network.credential(),
        ops.locator(FIRST).ids,
        removed,
        Entry::SCHEMA,
    )?;
    assert_eq!(
        package.require_live(&former).unwrap_err().to_string(),
        "item removed"
    );
    assert!(client.read(removed, Entry::SCHEMA).is_err());
    assert!(
        client
            .submit(2, value(&ops.mira, removed, Entry::SCHEMA, 3)?)
            .is_err()
    );
    assert_eq!(
        client.submit(2, original.clone())?.digest,
        original.reference()?
    );
    assert_eq!(
        watchlist::external_editions(package)?,
        vec![edition.reference()?]
    );
    assert!(package.records.iter().all(|stored| {
        let Content::Value(bytes) = &stored.record.body.content else {
            return true;
        };
        receipt.body.inventory.block(Address::of(bytes)).is_err()
    }));
    Ok(())
}

#[when("Mira rotates her signing key after moving the watchlist")]
fn change_key(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    w.handoff.open = Some(ops.authority.open_collection(&ops.mira, watch(ops))?);
    w.handoff.former = Some(ops.rotate_mira()?);
    Ok(())
}

#[then("she can verify the original entry and edit it only with her new key")]
fn verify_after_rotation(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let old = w.handoff.former.as_ref().unwrap();
    let original = w.handoff.original.as_ref().unwrap();
    let item = original.body.item;
    let mut prior = w.handoff.open.as_mut().unwrap().client();
    assert!(prior.read(item, Entry::SCHEMA).is_err());
    let mut route = ops.authority.open_collection(&ops.mira, watch(ops))?;
    assert_eq!(route.revision(), 2);
    let mut client = route.client();
    let stored = client.read(item, Entry::SCHEMA)?;
    assert_eq!(&stored.record, original);
    let mut entry = Entry::decode(&stored)?;
    entry.note = Some("Saturday".into());
    assert!(client.submit(2, entry.sign(old, 1)?).is_err());
    assert_eq!(client.submit(2, entry.sign(&ops.mira, 1)?)?.revision, 2);
    let source = ops
        .directory
        .placement(ops.mira.id(), watch(ops).collection)?;
    let updated = client.export(watch(ops), &source, None)?;
    assert!(
        updated
            .records
            .starts_with(&w.handoff.checkpoint.as_ref().unwrap().records)
    );
    assert_eq!(updated.records.len(), 5);
    Ok(())
}

const RECIPE: &str = "photo/adjustments/1";
fn photo_item(ops: &Operators) -> Item {
    list(ops, "photo/library/1").item(Address::of(b"Ferry"))
}
fn ratings(ops: &Operators) -> Collection {
    Collection::named(ops.jo.id(), "photo/ratings/1")
}
#[given("Mira's photo, her recipe and Jo's rating are in separate collections")]
fn photo_setup(w: &mut World) -> Result<()> {
    let ops = Operators::new(&w.temp.0)?;
    let image = photo_item(&ops);
    let recipes = list(&ops, RECIPE);
    let reviews = ratings(&ops);
    for (owner, collection, schema) in [
        (&ops.mira, image.collection, photo::PHOTO),
        (&ops.mira, recipes, photo::DEVELOPMENT),
        (&ops.jo, reviews, photo::RATING),
    ] {
        ops.define(owner, collection, vec![schema.into()], FIRST)?;
    }
    let mut library = ops.authority.open_collection(&ops.mira, image.collection)?;
    let mut photos = library.client();
    let base = Photo {
        width: 2,
        height: 2,
        pixels: vec![10, 20, 30, 40],
        inline: BTreeMap::new(),
    };
    let pin = photos.submit(1, base.sign(&ops.mira, image, 1)?)?;
    let view = photo::open(&mut photos, image)?;
    let crop = Crop {
        left: 0,
        top: 0,
        width: 1,
        height: 2,
    };
    let recipe = view.recipe(&ops.mira, recipes.item(Address::of(b"crop")), &crop)?;
    let mut recipes_route = ops.authority.open_collection(&ops.mira, recipes)?;
    recipes_route.client().submit(1, recipe.clone())?;
    assert_eq!(photo::open(&mut photos, image)?.pin, pin);
    ops.directory.permit_lookup(
        &ops.network,
        trust_network::Id::new()?,
        image.collection,
        ops.jo.id(),
        true,
    )?;
    photos.grant(
        Target::Item(image),
        read_grant(&ops, Target::Item(image), FIRST)?,
    )?;
    let jo_view = photo::open(
        &mut ops
            .authority
            .open_collection(&ops.jo, image.collection)?
            .client(),
        image,
    )?;
    let mut review_route = ops.authority.open_collection(&ops.jo, reviews)?;
    let mut client = review_route.client();
    client.submit(
        1,
        jo_view.rate(&ops.jo, reviews.item(Address::of(b"rating")), 4)?,
    )?;
    let target = Target::Collection(image.collection);
    w.handoff
        .cursors
        .push((target, photos.snapshot(target)?.cursor));
    let target = Target::Collection(reviews);
    w.handoff
        .cursors
        .push((target, client.snapshot(target)?.cursor));
    assert!(ops.authority.open_collection(&ops.jo, recipes).is_err());
    w.handoff.original = Some(recipe);
    w.handoff.photo = Some(pin);
    w.operators = Some(ops);
    Ok(())
}
#[when("Mira moves the recipe and subscribes at the replacement")]
fn move_recipe(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let package = ops.export(RECIPE, Some(SECOND))?;
    let evidence = ops.stage(RECIPE, SECOND, &package)?;
    ops.switch(&evidence)?;
    let recipes = list(ops, RECIPE);
    let image = photo_item(ops);
    let mut route = ops.authority.open_collection(&ops.mira, recipes)?;
    let snapshot = route
        .client()
        .snapshot(Target::links(recipes, image, photo::DEVELOPMENT))?;
    let stored = snapshot.page.unwrap().records.remove(0);
    assert_eq!(Some(&stored.record), w.handoff.original.as_ref());
    w.handoff.checkpoint = Some(package);
    ops.stop(SECOND)?;
    assert!(ops.authority.open_collection(&ops.mira, recipes).is_err());
    assert!(ops.authority.open_collection(&ops.jo, recipes).is_err());
    let mut viewer = ops.authority.open_collection(&ops.jo, image.collection)?;
    let view = photo::open(&mut viewer.client(), image)?;
    assert_eq!(view.pin, w.handoff.photo.clone().unwrap());
    Ok(())
}
#[then("the new snapshot links the recipe to the same photo revision")]
fn same_photo(w: &mut World) {
    let recipe = &w.handoff.checkpoint.as_ref().unwrap().records[0].record;
    assert!(
        recipe
            .body
            .content
            .link()
            .unwrap()
            .matches(w.handoff.photo.as_ref().unwrap())
    );
}
#[then("the photo and rating subscriptions continue from their existing cursors")]
fn continuing(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    for ((target, cursor), owner) in w.handoff.cursors.iter().zip([&ops.mira, &ops.jo]) {
        let mut route = ops.authority.open_collection(owner, target.collection())?;
        assert_eq!(route.revision(), 1);
        let mut client = route.client();
        let mut body = client.snapshot(*target)?.page.unwrap().records[0]
            .record
            .body
            .clone();
        body.revision += 1;
        client.submit(1, owner.sign(body)?)?;
        let updates = client.poll(*target, *cursor)?;
        assert_eq!(updates.notices.len(), 1);
        assert_eq!(updates.notices[0].revision, 2);
    }
    Ok(())
}

#[given("the backup ends at revision 8 and the original host is unavailable")]
fn backup(w: &mut World) -> Result<()> {
    let mut ops = Operators::new(&w.temp.0)?;
    let list = watch(&ops);
    ops.define(&ops.mira, list, vec![Entry::SCHEMA.into()], FIRST)?;
    let edition = ops.mira.sign(Edition {
        title: "Ferry".into(),
        root: Address::of(b"film"),
        segments: vec![Segment {
            bytes: 188,
            duration_us: 1_000_000,
        }],
    })?;
    let mut entry = Entry::new(&edition, ops.mira.credential(), None)?;
    let mut route = ops.authority.open_collection(&ops.mira, list)?;
    for revision in 1..=8 {
        entry.note = Some(format!("Friday {revision}"));
        route
            .client()
            .submit(1, entry.sign(&ops.mira, revision - 1)?)?;
    }
    let package = ops.export(watchlist::COLLECTION, None)?;
    assert_eq!(package.records.len(), 8);
    route
        .client()
        .submit(1, watchlist::remove(&ops.mira, entry.edition, 8)?)?;
    drop(route);
    ops.stop(FIRST)?;
    w.handoff.checkpoint = Some(package);
    w.operators = Some(ops);
    Ok(())
}
#[when("the replacement cannot establish the final revision")]
fn partial(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    w.handoff.evidence = Some(ops.stage(
        watchlist::COLLECTION,
        SECOND,
        w.handoff.checkpoint.as_ref().unwrap(),
    )?);
    Ok(())
}
#[then("it reports revision 8 as the last verified revision")]
fn eight(w: &mut World) {
    let report = &w.handoff.evidence.as_ref().unwrap().import.body;
    assert_eq!(report.verified_revision, 8);
    assert_eq!(report.status, Status::PendingReconciliation);
}
#[then("it leaves writes suspended pending reconciliation")]
fn suspended(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let report = w.handoff.evidence.as_ref().unwrap();
    assert!(
        ops.switch(report)
            .unwrap_err()
            .to_string()
            .contains("no proven final revision")
    );
    assert!(
        ops.directory
            .assign(
                &ops.network,
                ops.mira.id(),
                watch(ops).collection,
                1,
                ops.locator(SECOND)
            )
            .is_err()
    );
    assert!(
        ops.authority
            .open_collection(&ops.mira, watch(ops))
            .is_err()
    );
    assert_eq!(
        ops.directory
            .placement(ops.mira.id(), watch(ops).collection)?
            .locator,
        ops.locator(FIRST)
    );
    Ok(())
}

#[when("the source returns and supplies its final history through revision 9")]
fn reconcile(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    ops.stop(SECOND)?;
    ops.start(SECOND)?;
    ops.start(FIRST)?;
    let package = ops.export(watchlist::COLLECTION, Some(SECOND))?;
    assert_eq!(package.checkpoint.body.revision, 9);
    assert!(
        package
            .records
            .starts_with(&w.handoff.checkpoint.as_ref().unwrap().records)
    );
    let evidence = ops.stage(watchlist::COLLECTION, SECOND, &package)?;
    assert_eq!(evidence.import.body.status, Status::ReadyForSwitch);
    ops.switch(&evidence)?;
    ops.stop(FIRST)?;
    Ok(())
}

#[then("the replacement retains the missing removal and refuses the delayed edit")]
fn reconciled(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let last = &w.handoff.checkpoint.as_ref().unwrap().records[7];
    let item = last.record.body.item;
    let mut route = ops.authority.open_collection(&ops.mira, watch(ops))?;
    assert_eq!(route.revision(), 2);
    let mut client = route.client();
    let history = client.export(
        watch(ops),
        &ops.directory
            .placement(ops.mira.id(), watch(ops).collection)?,
        None,
    )?;
    assert_eq!(history.records.len(), 9);
    assert_eq!(history.records[8].record.body.content, Content::Removed);
    assert!(client.read(item, Entry::SCHEMA).is_err());
    let delayed = Entry::decode(last)?.sign(&ops.mira, 8)?;
    assert!(client.submit(2, delayed).is_err());
    Ok(())
}

const STUDIO: &str = "production";
const EVENT: &str = "calendar/event/1";
#[given("Mira keeps a production calendar beside her household calendar")]
fn offices(w: &mut World) -> Result<()> {
    let ops = Operators::new(&w.temp.0)?;
    let production = list(&ops, STUDIO);
    for calendar in [production, list(&ops, "household")] {
        ops.define(&ops.mira, calendar, vec![EVENT.into()], FIRST)?;
    }
    let mut writer = ops.authority.open_collection(&ops.mira, production)?;
    let record = value(&ops.mira, production.item(Address::of(b"Friday")), EVENT, 1)?;
    let target = Target::Item(record.body.item);
    let grant = read_grant(&ops, target, FIRST)?;
    writer.client().submit(1, record.clone())?;
    writer.client().grant(target, grant.clone())?;
    w.handoff.grant = Some(grant);
    w.handoff.original = Some(record);
    w.handoff.open = Some(writer);
    w.operators = Some(ops);
    Ok(())
}
#[when("the network moves only the production calendar during an open session")]
fn move_studio(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let package = ops.export(STUDIO, Some(SECOND))?;
    ops.switch(&ops.stage(STUDIO, SECOND, &package)?)
}
#[then("its original event verifies at the replacement and the stale writer is refused")]
fn verify_studio(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let original = w.handoff.original.as_ref().unwrap();
    let item = original.body.item;
    let mut route = ops.authority.open_collection(&ops.mira, item.collection)?;
    assert_eq!(route.client().read(item, EVENT)?.record, *original);
    let stale = value(&ops.mira, item, EVENT, 2)?;
    assert!(
        w.handoff
            .open
            .as_mut()
            .unwrap()
            .client()
            .submit(1, stale.clone())
            .is_err()
    );
    assert!(route.client().submit(1, stale.clone()).is_err());
    assert_eq!(route.client().submit(2, stale)?.revision, 2);
    refuse_old(
        ops,
        Target::Item(item),
        w.handoff.grant.as_ref().unwrap(),
        SECOND,
    )
}
#[then("her signing key and household calendar stay fixed")]
fn household(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let other = ops
        .authority
        .open_collection(&ops.mira, list(ops, "household"))?;
    assert_eq!(other.revision(), 1);
    let answer = &other.resolution().body;
    assert_eq!(answer.credential, ops.mira.credential());
    assert_eq!(answer.credential_revision, 1);
    assert_eq!(
        answer.assignment.as_ref().unwrap().locator,
        ops.locator(FIRST)
    );
    Ok(())
}
