use super::{
    World,
    resource_operators::{FIRST, Operators, SECOND},
};
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use directory::{Assignment, Lookup, Recognition};
use trust_network::{
    Address, Wallet,
    resources::{Collection, Content, Cursor, Definition, Record, Target},
    routing::{Catalog, Destination, Edit, Save, Source},
};

const EVENT: &str = "calendar/event/1";
const GROUP: &str = "scheduling";

#[derive(Default)]
pub struct Case {
    catalog: Catalog,
    choice: Option<Save>,
    sources: Vec<Source>,
    cursor: Option<Cursor>,
    old: Option<Wallet>,
    denied: Option<String>,
    peer: Option<trust_network::Credential>,
}
fn calendars(ops: &Operators) -> [Collection; 2] {
    ["household", "studio"].map(|name| Collection::named(ops.mira.id(), name))
}
fn key() -> Address {
    Address::of(b"Friday")
}
fn edit(revision: u64) -> Edit {
    Edit {
        key: key(),
        revision,
        schema: EVENT.into(),
        content: Content::Value(format!("Screening {revision}").into_bytes()),
    }
}
fn setup(w: &mut World) -> Result<()> {
    let ops = Operators::new(&w.temp.0)?;
    for (collection, host) in calendars(&ops).into_iter().zip([FIRST, SECOND]) {
        let schemas = vec![EVENT.to_string(), format!("calendar/{host}/1")];
        ops.define(&ops.mira, collection, schemas.clone(), host)?;
        w.calendars.catalog.add(
            Definition {
                metadata: Default::default(),
                collection,
                schemas,
            },
            GROUP,
        )?;
    }
    let all = w.calendars.catalog.select(ops.mira.id(), Some(GROUP), None);
    assert_eq!(all.len(), 2);
    assert_eq!(
        all,
        w.calendars.catalog.select(ops.mira.id(), None, Some(EVENT))
    );
    w.operators = Some(ops);
    Ok(())
}
#[given("Mira's household and studio calendars accept events with no default calendar")]
fn ambiguous(w: &mut World) -> Result<()> {
    setup(w)
}
#[when("she saves an event without choosing a calendar")]
fn choose(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    w.calendars.choice =
        Some(edit(1).save(&w.calendars.catalog, &ops.authority, &ops.mira, None)?);
    Ok(())
}
fn count(ops: &Operators, collection: Collection) -> Result<usize> {
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    let snapshot = route.client().snapshot(Target::schema(collection, EVENT))?;
    Ok(snapshot.page.unwrap().records.len())
}
#[then("the client requests a destination before sending either provider the event")]
fn destinations(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let Some(Save::Choose(options)) = &w.calendars.choice else {
        anyhow::bail!("expected destination choice")
    };
    assert_eq!(options.len(), 2);
    for list in calendars(ops) {
        assert!(options.contains(&list));
        assert_eq!(count(ops, list)?, 0);
    }
    Ok(())
}
#[when("she selects the studio calendar")]
fn studio(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let [household, studio] = calendars(ops);
    w.calendars.catalog.set_default(household, EVENT)?;
    assert_eq!(
        w.calendars
            .catalog
            .destination(ops.mira.id(), EVENT, None)?,
        Destination::Selected(household)
    );
    w.calendars.choice = Some(edit(1).save(
        &w.calendars.catalog,
        &ops.authority,
        &ops.mira,
        Some(studio),
    )?);
    Ok(())
}
#[then("only the studio receives the write")]
fn selected(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let [household, studio] = calendars(ops);
    let Some(Save::Committed(pin)) = &w.calendars.choice else {
        anyhow::bail!("expected accepted event")
    };
    assert_eq!(pin.item, studio.item(key()));
    assert_eq!(count(ops, household)?, 0);
    assert_eq!(count(ops, studio)?, 1);
    let request = Lookup::new(ops.mira.id(), Some(studio.collection))?;
    assert!(ops.authority.lookup(&request).is_err());
    let denied = ops.authority.private_lookup(&ops.jo, &request).unwrap_err();
    assert_eq!(denied.to_string(), "private assignment");
    ops.directory.permit_lookup(
        &ops.network,
        trust_network::Id::new()?,
        studio,
        ops.jo.id(),
        true,
    )?;
    let answer = ops.authority.private_lookup(&ops.jo, &request)?;
    assert_eq!(answer.body.assignment.unwrap().locator, ops.locator(SECOND));
    let mut jo = ops.authority.open_collection(&ops.jo, studio)?;
    assert!(jo.client().read(pin.item, EVENT).is_err());
    assert!(
        ops.authority
            .private_lookup(
                &ops.jo,
                &Lookup::new(ops.mira.id(), Some(household.collection))?
            )
            .is_err()
    );
    let operation = trust_network::Id::new()?;
    let withdraw = || {
        ops.directory
            .permit_lookup(&ops.network, operation, studio, ops.jo.id(), false)
    };
    let receipt = withdraw()?;
    receipt.verify(ops.network.credential())?;
    assert_eq!(
        receipt.body,
        directory::LookupPermission {
            operation,
            collection: studio,
            reader: ops.jo.id(),
            allowed: false,
            revision: 2,
        }
    );
    assert_eq!(withdraw()?, receipt);
    assert!(ops.authority.private_lookup(&ops.jo, &request).is_err());
    Ok(())
}
#[given("two recognized assignments disagree about the studio calendar")]
fn disputed(w: &mut World) -> Result<()> {
    setup(w)?;
    let ops = w.operators.as_ref().unwrap();
    let [household, studio] = calendars(ops);
    let mut route = ops.authority.open_collection(&ops.mira, household)?;
    w.calendars.cursor = Some(
        route
            .client()
            .snapshot(Target::schema(household, EVENT))?
            .cursor,
    );
    edit(1).save(
        &w.calendars.catalog,
        &ops.authority,
        &ops.mira,
        Some(household),
    )?;
    let peer = Wallet::new()?;
    let conflict = peer.sign(Recognition::Placement {
        subject: ops.mira.id(),
        assignment: Assignment {
            collection: studio.collection,
            locator: ops.locator(FIRST),
            revision: 1,
        },
    })?;
    ops.directory
        .recognize(&ops.network, peer.credential(), conflict)?;
    w.calendars.peer = Some(peer.credential());
    Ok(())
}
#[when("Mira queries both calendars")]
fn query(w: &mut World) {
    let ops = w.operators.as_ref().unwrap();
    w.calendars.sources = ops.authority.snapshots(
        &ops.mira,
        calendars(ops).map(|list| Target::schema(list, EVENT)),
    );
}
#[then("the client returns household events and marks the studio results incomplete")]
fn partial(w: &mut World) {
    let ops = w.operators.as_ref().unwrap();
    let [household, studio] = calendars(ops);
    let results = &w.calendars.sources;
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].target.collection(), household);
    assert_eq!(
        results[0]
            .result
            .as_ref()
            .unwrap()
            .page
            .as_ref()
            .unwrap()
            .records[0]
            .record
            .body
            .item,
        household.item(key())
    );
    assert_eq!(results[1].target.collection(), studio);
    assert_eq!(
        results[1].result.as_ref().unwrap_err().to_string(),
        "conflicting collection assignments"
    );
}
#[then("the household subscription continues from its own cursor")]
fn poll(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let target = w.calendars.sources[0].target;
    let mut route = ops
        .authority
        .open_collection(&ops.mira, target.collection())?;
    let batch = route.client().poll(target, w.calendars.cursor.unwrap())?;
    assert_eq!(
        batch.cursor,
        w.calendars.sources[0].result.as_ref().unwrap().cursor
    );
    assert_eq!(batch.notices.len(), 1);
    assert_eq!(batch.notices[0].item, target.collection().item(key()));
    Ok(())
}
#[when("Mira attempts to save a studio event")]
fn blocked(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let studio = calendars(ops)[1];
    w.calendars.denied = Some(
        edit(1)
            .save(
                &w.calendars.catalog,
                &ops.authority,
                &ops.mira,
                Some(studio),
            )
            .err()
            .unwrap()
            .to_string(),
    );
    Ok(())
}
#[then("neither candidate provider receives the write")]
fn refused(w: &mut World) -> Result<()> {
    assert_eq!(
        w.calendars.denied.as_deref(),
        Some("conflicting collection assignments")
    );
    let ops = w.operators.as_ref().unwrap();
    let [household, studio] = calendars(ops);
    assert_eq!(count(ops, household)?, 1);
    ops.directory.withdraw(
        &ops.network,
        w.calendars.peer.unwrap(),
        ops.mira.id(),
        Some(studio.collection),
        1,
    )?;
    assert_eq!(count(ops, studio)?, 0);
    assert_eq!(
        ops.directory
            .placement(ops.mira.id(), studio.collection)?
            .locator,
        ops.locator(SECOND)
    );
    Ok(())
}
#[given("both calendar providers are offline")]
fn offline(w: &mut World) -> Result<()> {
    setup(w)?;
    let ops = w.operators.as_mut().unwrap();
    for list in calendars(ops) {
        edit(1).save(&w.calendars.catalog, &ops.authority, &ops.mira, Some(list))?;
    }
    ops.stop(SECOND)?;
    let [household, studio] = calendars(ops);
    assert!(
        edit(2)
            .save(
                &w.calendars.catalog,
                &ops.authority,
                &ops.mira,
                Some(studio)
            )
            .is_err()
    );
    let mut route = ops.authority.open_collection(&ops.mira, household)?;
    assert_eq!(
        route
            .client()
            .read(household.item(key()), EVENT)?
            .record
            .body
            .revision,
        1
    );
    drop(route);
    ops.stop(FIRST)?;
    for list in calendars(ops) {
        assert!(ops.authority.open_collection(&ops.mira, list).is_err());
    }
    Ok(())
}
#[when("the IRS rotates Mira's key and both providers return")]
fn rotate(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    w.calendars.old = Some(ops.rotate_mira()?);
    ops.start(FIRST)?;
    ops.start(SECOND)?;
    Ok(())
}
#[then("both reject new events signed with her former key")]
fn stale(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let old = w.calendars.old.as_ref().unwrap();
    for list in calendars(ops) {
        let mut route = ops.authority.open_collection(&ops.mira, list)?;
        let mut client = route.client();
        let item = list.item(key());
        let attempt = old.sign(Record {
            item,
            schema: EVENT.into(),
            revision: 2,
            content: edit(2).content,
        })?;
        assert_eq!(
            client.submit(1, attempt).unwrap_err().to_string(),
            "unrecognized signer for ids/record/2"
        );
        let retained = client.read(item, EVENT)?;
        retained.record.verify(old.credential())?;
        assert_eq!(retained.record.body.revision, 1);
    }
    Ok(())
}
#[then("both assignment revisions remain unchanged")]
fn unchanged(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    for list in calendars(ops) {
        let route = ops.authority.open_collection(&ops.mira, list)?;
        assert_eq!(route.revision(), 1);
        assert_eq!(route.resolution().body.credential_revision, 2);
    }
    let peer = Wallet::new()?;
    let key = peer.sign(Recognition::Key {
        credential: w.calendars.old.as_ref().unwrap().credential(),
        revision: 1,
    })?;
    ops.directory
        .recognize(&ops.network, peer.credential(), key)?;
    for list in calendars(ops) {
        let refusal = edit(2)
            .save(&w.calendars.catalog, &ops.authority, &ops.mira, Some(list))
            .err()
            .unwrap();
        ensure!(
            refusal.to_string().contains("conflicting recognized keys"),
            "{refusal}"
        );
    }
    Ok(())
}
