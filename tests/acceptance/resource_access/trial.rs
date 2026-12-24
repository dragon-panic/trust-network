//! Compare a real owner's authority with an installation-specific reader.
//! This fixture owns all the test wallets. Only binding::Host selects one for a guest.
use super::binding;
use crate::{
    World,
    resource_operators::{FIRST, Operators, SECOND},
    tn::notes::discard_reply,
};
use anyhow::Result;
use circuit::Ncs;
use cucumber::{given, then, when};
use directory::{ChangeProof, KeyChange, Registration};
use serde::Serialize;
use std::time::Instant;
use trust_network::{
    Address, Channel, ConnectionMethod, Id, Signed, Statement, Wallet,
    activity::{Capture, Detail, Guest, Operation, Recipient, Review, Source, Trace},
    authorization::{CircuitLimit, Grant, Permission, Revoke, Rights},
    profiles, resource_channel,
    resources::{
        Collection, Content, Cursor, Item, Link, Query, Record, Reply, Request, Submission, Target,
    },
};

mod restricted;
mod routed;
const NOTE: &str = "personal/note/1";

pub(super) struct Trial {
    activity: Collection,
    friday: Item,
    reader: Wallet,
    phone: Wallet,
    writer: Wallet,
    shared: Wallet,
    list: Signed<Grant>,
    changes: Signed<Grant>,
    combined: Signed<Grant>,
}

fn enroll(ops: &Operators, collection: Collection) -> Result<Wallet> {
    let actor = Wallet::new()?;
    let admin = &ops.network;
    let proof = actor.sign(Registration {
        network: admin.id(),
        recovery: admin.credential(),
    })?;
    ops.directory.register(admin, proof, ops.locator(FIRST))?;
    let ncs = Ncs::at(&ops.root.join("network/providers"), admin.credential());
    for endpoint in [admin.id(), ops.locator(FIRST).ids.id] {
        ncs.bootstrap(admin, actor.id(), endpoint)?;
    }
    assert!(ncs.check(actor.id(), ops.locator(SECOND).ids.id).is_err());
    ops.directory
        .permit_lookup(admin, Id::new()?, collection, actor.id(), true)?;
    Ok(actor)
}

fn grant(
    ops: &Operators,
    caller: &Wallet,
    target: Target,
    rights: Vec<Permission>,
    through: u64,
) -> Result<Signed<Grant>> {
    let grant = ops.mira.sign(Grant {
        issuance: Id::new()?,
        network: ops.network.credential(),
        subject: caller.id().into(),
        service: ops.locator(FIRST).ids.id,
        profile: profiles::IDS.into(),
        scope: target.scope()?,
        rights: Rights::Direct(rights),
        through,
    })?;
    let mut route = ops
        .authority
        .open_collection(&ops.mira, target.collection())?;
    assert_eq!(
        route.client().grant(target, grant.clone())?,
        grant.reference()?
    );
    Ok(grant)
}

fn withdraw(ops: &Operators, collection: Collection, grant: &Signed<Grant>) -> Result<()> {
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    route.client().withdraw(
        collection,
        ops.mira.sign(Revoke {
            grant: grant.reference()?,
        })?,
    )?;
    Ok(())
}

fn query(collection: Collection) -> Query {
    Query {
        collection,
        schema: Some(NOTE.into()),
        after: None,
        linked_to: None,
        limit: 6,
    }
}

fn activity(ops: &Operators, collection: Collection, revision: u64) -> Result<()> {
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    let record = ops.mira.sign(Record {
        item: collection.item(Address::of(b"session")),
        schema: NOTE.into(),
        revision,
        content: Content::Value(vec![0, 1, revision as u8]),
    })?;
    let assignment = route.revision();
    route.client().submit(assignment, record)?;
    Ok(())
}

#[given("Mira reserves a separate Observe credential for one installation")]
fn setup(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    ops.enable_evidence()?;
    let owner = ops.mira.id();
    let collection = Collection::named(owner, "activity");
    let notes = Collection::named(owner, "notes");
    let friday = notes.item(Address::of(b"Friday"));
    ops.define(&ops.mira, collection, vec![NOTE.into()], FIRST)?;
    activity(ops, collection, 1)?;
    let reader = enroll(ops, collection)?;
    let phone = enroll(ops, collection)?;
    let writer = enroll(ops, notes)?;
    let shared = enroll(ops, collection)?;
    let target = Target::Collection(collection);
    let through = types::now()? + 600;
    let list = grant(ops, &reader, target, vec![target.read()], through)?;
    let changes = grant(ops, &reader, target, vec![target.subscribe()], through - 60)?;
    assert_ne!(list.body.issuance, changes.body.issuance);
    let combined = grant(
        ops,
        &phone,
        target,
        vec![target.read(), target.subscribe()],
        through,
    )?;
    grant(
        ops,
        &shared,
        target,
        vec![target.read(), target.subscribe()],
        through,
    )?;
    grant(
        ops,
        &shared,
        Target::Item(friday),
        vec![Target::Item(friday).read()],
        through,
    )?;
    assert!(ops.authority.open_collection(&reader, notes).is_err());
    assert!(ops.authority.open_collection(&writer, collection).is_err());
    w.access.trial = Some(Box::new(Trial {
        activity: collection,
        friday,
        reader,
        phone,
        writer,
        shared,
        list,
        changes,
        combined,
    }));
    Ok(())
}

fn compare(
    ops: &Operators,
    actor: &Wallet,
    collection: Collection,
    limit: Option<&CircuitLimit>,
) -> Result<Cursor> {
    let capture = Capture::new(Source::SdkTrial, 128);
    let trace = capture.action(
        Some(Guest::Observe),
        Operation::Observe,
        Some(ops.network.id()),
        Some(actor.id()),
    );
    let expected = ops.locator(FIRST).ids;
    let previous = ops.evidence()?.len();
    let target = Target::Collection(collection);
    let counters = ops.root.join("traffic");
    let offset = std::fs::metadata(&counters)?.len() as usize;
    let start = Instant::now();
    let authority = ops.authority.observed(&trace);
    let mut route = match limit {
        Some(limit) => {
            authority.open_limited_collection(actor, collection, Some(expected), limit)?
        }
        None => authority.open_collection_at(actor, collection, Some(expected))?,
    };
    let opening = start.elapsed();
    let mut client = route.client();
    let definition = client.describe(collection)?.unwrap();
    assert_eq!(definition.schemas, [NOTE]);
    let records = client.list(query(collection))?.records;
    assert_eq!(records.len(), 1);
    let snapshot = client.snapshot(target)?;
    assert_eq!(snapshot.page.unwrap().records, records);
    assert!(client.poll(target, snapshot.cursor)?.notices.is_empty());
    drop(client);
    drop(route);
    let elapsed = start.elapsed();
    let traffic = std::fs::read_to_string(counters)?;
    let counts = &traffic[offset..];
    assert_eq!(counts.matches("directory_calls private 1\n").count(), 5);
    let admissions = counts.matches("directory_calls admit 1\n").count();
    assert_eq!(admissions, 5 + usize::from(limit.is_some()));
    let rows = ops.evidence()?;
    let evidence = &rows[previous..];
    let expected_ops = ["Describe", "List", "Snapshot", "Poll"];
    assert_eq!(
        evidence
            .iter()
            .map(|e| e.operation.as_str())
            .collect::<Vec<_>>(),
        expected_ops
    );
    assert!(evidence.iter().all(|e| e.ok
        && e.limited == limit.is_some()
        && e.caller == actor.id()
        && e.collection == collection.collection));
    let mut review = Review::default();
    review.import(&capture.snapshot())?;
    let dispatched: Vec<_> = review
        .events()
        .filter(|e| matches!(e.detail, Detail::Sent { .. }))
        .map(|e| (e.recipient, e.operation))
        .collect();
    let irs = Recipient::Irs(ops.network.id());
    let ids = Recipient::Ids(expected.id);
    let open = if limit.is_some() {
        Operation::OpenLimited
    } else {
        Operation::Open
    };
    assert_eq!(
        dispatched,
        [
            (irs, open),
            (irs, Operation::ResolveCollection),
            (ids, open),
            (ids, Operation::Describe),
            (ids, Operation::List),
            (ids, Operation::Snapshot),
            (ids, Operation::Poll)
        ]
    );
    let role = if limit.is_some() {
        "restricted owner"
    } else if actor.id() == ops.mira.id() {
        "owner"
    } else {
        "delegate"
    };
    println!(
        "Observe {role}  {} us opening  {} us total  {} dispatches  {} IDS calls  {admissions} admission checks",
        opening.as_micros(),
        elapsed.as_micros(),
        dispatched.len(),
        evidence.len()
    );
    Ok(snapshot.cursor)
}

// Address the provider directly so a host filter or missing IRS visibility
// cannot stand in for the IDS decision.
fn direct(ops: &Operators, actor: &Wallet) -> Result<transport::endpoint::RoutedChannel> {
    open_direct(ops, actor, None)
}

fn open_direct(
    ops: &Operators,
    actor: &Wallet,
    limit: Option<&CircuitLimit>,
) -> Result<transport::endpoint::RoutedChannel> {
    let locator = ops.locator(FIRST);
    let (input, output) = transport::routes::Policy::Local(&[])
        .open(
            locator.ids,
            profiles::IDS,
            &ConnectionMethod::decode(&locator.access_point)?,
            ops.authority.delivery(),
        )?
        .split();
    let opening = if limit.is_some() {
        trust_network::Opening::restricted(
            ops.network.credential(),
            actor,
            locator.ids,
            profiles::IDS,
        )?
    } else {
        trust_network::Opening::begin(ops.network.credential(), actor, locator.ids, profiles::IDS)?
    };
    Channel::open_with_dispatch(input, output, opening, limit, || {}, || {})
}

fn refused<T: std::fmt::Debug>(result: Result<T>) {
    assert_eq!(
        result.unwrap_err().to_string(),
        "resource permission denied"
    );
}

#[when("the owner and dedicated reader inspect the same private activity")]
fn inspect(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let t = w.access.trial.as_ref().unwrap();
    compare(ops, &ops.mira, t.activity, None)?;
    let cursor = compare(ops, &t.reader, t.activity, None)?;
    let provider = ops.locator(FIRST).ids;
    let item = t.activity.item(Address::of(b"session"));
    let mut channel = direct(ops, &t.reader)?;
    let mut observe = resource_channel(ops.network.credential(), provider, &mut channel);
    refused(observe.read(item, NOTE));
    refused(observe.read(t.friday, NOTE));
    refused(observe.list(query(t.friday.collection)));
    for actor in [&ops.mira, &t.shared] {
        let mut channel = direct(ops, actor)?;
        let mut client = resource_channel(ops.network.credential(), provider, &mut channel);
        assert_eq!(client.list(query(t.activity))?.records.len(), 1);
        assert_eq!(client.read(t.friday, NOTE)?.record.body.revision, 1);
    }
    assert!(
        ops.authority
            .public_copy(
                &t.reader,
                &Link::Address {
                    item: t.friday,
                    schema: NOTE.into()
                }
            )
            .is_err()
    );
    activity(ops, t.activity, 2)?;
    let next = observe.poll(Target::Collection(t.activity), cursor)?;
    assert_eq!(next.notices.len(), 1);
    assert_eq!(next.notices[0].item, item);
    assert_eq!(next.notices[0].revision, 2);
    let rows = ops.evidence()?;
    assert_eq!(
        rows.iter()
            .filter(|r| !r.ok && r.caller == t.reader.id())
            .count(),
        3
    );
    Ok(())
}

#[then("only a delegated writer can replay Mira's signed Friday edit after reply loss")]
fn write(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let t = w.access.trial.as_ref().unwrap();
    let collection = t.friday.collection;
    let target = Target::Item(t.friday);
    let body = Record {
        item: t.friday,
        schema: NOTE.into(),
        revision: 2,
        content: Content::Value(b"Meet by the gate".to_vec()),
    };
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    let assignment = route.revision();
    let cursor = route.client().snapshot(target)?.cursor;
    drop(route);
    let request = Submission {
        provider: ops.locator(FIRST).ids.id,
        assignment_revision: assignment,
        expected_revision: 1,
        record: ops.mira.sign(body.clone())?,
    };
    let file = ops.root.join("writer-pending.json");
    store::save(&file, &request)?;
    let mut channel = direct(ops, &t.reader)?;
    refused(
        resource_channel(
            ops.network.credential(),
            ops.locator(FIRST).ids,
            &mut channel,
        )
        .submit(assignment, request.record.clone()),
    );
    drop(channel);
    let permit = grant(
        ops,
        &t.writer,
        target,
        vec![target.submit()],
        types::now()? + 300,
    )?;
    let mut route = ops.authority.open_collection(&t.writer, collection)?;
    let invalid = Request::Submit(Box::new(Submission {
        record: t.writer.sign(body.clone())?,
        ..request.clone()
    }));
    let refused_signature = direct(ops, &t.writer)?
        .call::<_, Reply>(invalid.pattern(), &invalid)
        .unwrap_err();
    assert_eq!(
        refused_signature.to_string(),
        "unrecognized signer for ids/record/2"
    );
    refused(route.client().read(t.friday, NOTE));
    drop(route);
    discard_reply(ops, &t.writer, &request, &Trace::default(), None)?;
    ops.stop(FIRST)?;
    ops.start(FIRST)?;
    let saved: Submission = store::load(&file)?;
    let mut owner = ops.authority.open_collection(&ops.mira, collection)?;
    let committed = owner.client().read(t.friday, NOTE)?;
    assert_eq!(committed.record, saved.record);
    let mut writer = ops.authority.open_collection(&t.writer, collection)?;
    let exact = writer.client().submit(assignment, saved.record.clone())?;
    assert_eq!(exact.digest, committed.receipt.body.record);
    assert_eq!(owner.client().poll(target, cursor)?.notices.len(), 1);
    withdraw(ops, collection, &permit)?;
    refused(writer.client().submit(assignment, saved.record));
    let all = Target::Collection(collection);
    grant(ops, &t.writer, all, vec![all.submit()], types::now()? + 300)?;
    for (revision, content) in [
        (3, Content::Value(b"Later edit".to_vec())),
        (4, Content::Removed),
    ] {
        writer.client().submit(
            assignment,
            ops.mira.sign(Record {
                revision,
                content,
                ..body.clone()
            })?,
        )?;
    }
    let outcomes: Vec<_> = ops
        .evidence()?
        .iter()
        .filter(|e| e.caller == t.writer.id() && e.operation == "Submit")
        .map(|e| e.ok)
        .collect();
    assert_eq!(outcomes, [false, true, true, false, true, true]);
    Ok(())
}

#[then("the reader keeps its grants across rotation and loses each independently")]
fn retire(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let t = w.access.trial.as_mut().unwrap();
    let collection = t.activity;
    let target = Target::Collection(collection);
    let previous = ops.authority.resolve(t.reader.id())?;
    let next = Wallet::for_id(t.reader.id())?;
    let change = KeyChange {
        network: ops.network.id(),
        previous: previous.credential,
        next: next.credential(),
        expected_revision: previous.credential_revision,
    };
    ops.directory.change(
        &ops.network,
        ChangeProof {
            approval: t.reader.sign(change.clone())?,
            possession: next.sign(change)?,
        },
    )?;
    assert!(
        ops.authority
            .open_collection(&t.reader, collection)
            .is_err()
    );
    t.reader = next;
    {
        let mut reader = ops.authority.open_collection(&t.reader, collection)?;
        let mut phone = ops.authority.open_collection(&t.phone, collection)?;
        let snapshot = reader.client().snapshot(target)?;
        assert!(snapshot.page.is_some());
        let phone_cursor = phone.client().snapshot(target)?.cursor;
        assert_ne!(phone_cursor, snapshot.cursor);
        assert_eq!(
            phone
                .client()
                .poll(target, snapshot.cursor)
                .unwrap_err()
                .to_string(),
            "invalid or expired cursor, start a new snapshot"
        );
        withdraw(ops, collection, &t.changes)?;
        activity(ops, collection, 3)?;
        refused(reader.client().poll(target, snapshot.cursor));
        assert_eq!(
            reader.client().list(query(collection))?.records[0]
                .record
                .body
                .revision,
            3
        );
        assert_eq!(phone.client().poll(target, phone_cursor)?.notices.len(), 1);
        assert!(phone.client().snapshot(target)?.page.is_some());
        withdraw(ops, collection, &t.list)?;
        refused(reader.client().list(query(collection)));
    }
    ops.stop(FIRST)?;
    ops.start(FIRST)?;
    let mut owner = ops.authority.open_collection(&ops.mira, collection)?;
    for retired in [&t.list, &t.changes] {
        assert_eq!(
            owner
                .client()
                .grant(target, retired.clone())
                .unwrap_err()
                .to_string(),
            "grant withdrawn"
        );
    }
    let mut reader = ops.authority.open_collection(&t.reader, collection)?;
    refused(reader.client().list(query(collection)));
    refused(reader.client().snapshot(target));
    let mut phone = ops.authority.open_collection(&t.phone, collection)?;
    assert!(phone.client().snapshot(target)?.page.is_some());
    withdraw(ops, collection, &t.combined)?;
    refused(phone.client().list(query(collection)));
    refused(phone.client().snapshot(target));
    let item = collection.item(Address::of(b"session"));
    let mut shared = ops.authority.open_item_read(&t.shared, item)?;
    let through = types::now()? + 1;
    grant(
        ops,
        &t.shared,
        Target::Item(item),
        vec![Target::Item(item).read()],
        through,
    )?;
    assert_eq!(shared.client().read(item, NOTE)?.record.body.revision, 3);
    while types::now()? <= through {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    refused(shared.client().read(item, NOTE));
    assert_eq!(owner.client().read(item, NOTE)?.record.body.revision, 3);
    let rows = ops.evidence()?;
    assert_eq!(
        rows.iter()
            .filter(|r| r.limited && r.caller == t.shared.id())
            .map(|r| (r.operation.as_str(), r.ok))
            .collect::<Vec<_>>(),
        [("Read", true), ("Read", false)]
    );
    Ok(())
}

#[derive(Serialize, PartialEq, Debug)]
struct Declaration {
    application: &'static str,
    profile: &'static str,
    rights: Vec<Permission>,
}
impl Statement for Declaration {
    const SCHEMA: &'static str = "trial/observe-release/1";
}

fn signed_release(target: Target) -> Result<Address> {
    let publisher = Wallet::new()?;
    let declaration = || Declaration {
        application: "Observe",
        profile: profiles::IDS,
        rights: vec![target.read(), target.subscribe()],
    };
    let release = publisher.sign(declaration())?;
    release.verify(publisher.credential())?;
    assert_eq!(release.body, declaration());
    release.reference()
}

#[then("blocking Observe withholds a late page while service grants need separate withdrawal")]
fn block(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let t = *w.access.trial.take().unwrap();
    let target = Target::Collection(t.activity);
    let through = types::now()? + 600;
    let list = grant(ops, &t.reader, target, vec![target.read()], through)?;
    let changes = grant(
        ops,
        &t.reader,
        target,
        vec![target.subscribe()],
        through - 60,
    )?;
    let mut independent = ops.authority.open_collection(&t.reader, t.activity)?;
    let caller = t.reader.id();
    let previous = ops.evidence()?.len();
    binding::exercise(
        &ops.authority,
        t.reader,
        t.activity,
        ops.locator(FIRST).ids,
        [list.reference()?, changes.reference()?],
        t.friday.collection,
        signed_release(target)?,
    )?;
    let rows = ops.evidence()?;
    let sent = &rows[previous..];
    assert!(sent.iter().all(|e| e.ok
        && !e.limited
        && e.caller == caller
        && e.collection == t.activity.collection));
    assert_eq!(
        sent.iter()
            .map(|e| e.operation.as_str())
            .collect::<Vec<_>>(),
        ["Describe", "List", "Snapshot", "Poll", "List"]
    );
    assert!(independent.client().snapshot(target)?.page.is_some());
    withdraw(ops, t.activity, &changes)?;
    withdraw(ops, t.activity, &list)?;
    refused(independent.client().list(query(t.activity)));
    refused(independent.client().snapshot(target));
    Ok(())
}
