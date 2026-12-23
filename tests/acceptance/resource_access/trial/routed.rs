//! The routing table forwards to private operator processes over IPC.
//! Public reader links have a smaller operation set and stay out of this trial.
use super::*;
use crate::tn::notes::discard_reply_on;
use client::routes::{Contact, Policy, Routes, Target as Destination};
use restricted::{ceiling, edit, outside};
use trust_network::{Opening, resources::Definition};

fn ids_routes(ops: &Operators, destination: Id) -> Result<Routes> {
    let mut routes = Routes::new(ops.network.credential());
    let locator = ops.locator(FIRST);
    routes.allow(
        Destination {
            service: locator.ids,
            profile: profiles::IDS.into(),
            destination,
        },
        Contact::Operator(ConnectionMethod::decode(&locator.access_point)?),
    )?;
    Ok(routes)
}

#[given("Mira's activity and notes have signed routed placements")]
fn prepare(w: &mut World) -> Result<()> {
    let mut ops = Operators::new(&w.temp.0)?;
    ops.enable_evidence()?;
    let directory = Id::new()?;
    let ids = Id::new()?;
    let mut routes = ids_routes(&ops, ids)?;
    routes.allow(
        Destination {
            service: ops.network.credential(),
            profile: profiles::IRS.into(),
            destination: directory,
        },
        Contact::Operator(ops.authority.connection_method()?),
    )?;
    ops.authority = client::routed(
        ops.network.credential(),
        &ConnectionMethod::routed(directory),
        routes.into(),
    )?;
    let mut locator = ops.locator(FIRST);
    locator.access_point = ConnectionMethod::routed(ids).locator()?;
    let notes = Collection::named(ops.mira.id(), "notes");
    let events = Collection::named(ops.mira.id(), "activity");
    for collection in [notes, events] {
        ops.directory.assign(
            &ops.network,
            ops.mira.id(),
            collection.collection,
            0,
            locator.clone(),
        )?;
        let mut route = ops.authority.open_collection(&ops.mira, collection)?;
        route.client().define(Definition {
            collection,
            schemas: vec![NOTE.into()],
            metadata: Default::default(),
        })?;
    }
    activity(&ops, events, 1)?;
    let mut route = ops.authority.open_collection(&ops.mira, notes)?;
    let assignment = route.revision();
    for (day, text) in [
        ("Friday", "Meet at the orchard"),
        ("Saturday", "Bring the spare key"),
    ] {
        route.client().submit(
            assignment,
            ops.mira.sign(Record {
                item: notes.item(Address::of(day.as_bytes())),
                schema: NOTE.into(),
                revision: 1,
                content: Content::Value(text.as_bytes().to_vec()),
            })?,
        )?;
    }
    w.operators = Some(ops);
    Ok(())
}

#[when("the owner, dedicated reader and restricted owner follow the same routed activity")]
fn readers(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let events = Collection::named(ops.mira.id(), "activity");
    let target = Target::Collection(events);
    let reader = enroll(ops, events)?;
    let through = types::now()? + 600;
    grant(ops, &reader, target, vec![target.read()], through)?;
    w.access.subscription = Some(grant(
        ops,
        &reader,
        target,
        vec![target.subscribe()],
        through,
    )?);
    let observe = ceiling(target, &[target.read(), target.subscribe()])?;
    compare(ops, &ops.mira, events, None)?;
    compare(ops, &reader, events, None)?;
    compare(ops, &ops.mira, events, Some(&observe))?;
    store::save(&ops.root.join("reader.json"), &reader)
}

#[then("a new grant cannot widen the reader's circuit and withdrawal stops its next poll")]
fn withdraw_live(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let reader: Wallet = store::load(&ops.root.join("reader.json"))?;
    let events = Collection::named(ops.mira.id(), "activity");
    let target = Target::Collection(events);
    let item = events.item(Address::of(b"session"));
    let provider = Some(ops.locator(FIRST).ids);
    let mut notices = ops.authority.open_limited_collection(
        &reader,
        events,
        provider,
        &ceiling(target, &[target.subscribe()])?,
    )?;
    let snapshot = notices.client().snapshot(target)?;
    assert!(snapshot.page.is_none());
    outside(notices.client().list(query(events)));
    let entry = Target::Item(item);
    grant(ops, &reader, entry, vec![entry.read()], types::now()? + 300)?;
    outside(notices.client().read(item, NOTE));
    let mut fresh = ops.authority.open_item_read(&reader, item)?;
    assert_eq!(fresh.client().read(item, NOTE)?.record.body.revision, 1);
    activity(ops, events, 2)?;
    let changes = notices.client().poll(target, snapshot.cursor)?;
    assert_eq!(changes.notices.len(), 1);
    withdraw(ops, events, w.access.subscription.as_ref().unwrap())?;
    refused(notices.client().poll(target, changes.cursor));
    assert_eq!(fresh.client().read(item, NOTE)?.record.body.revision, 2);
    Ok(())
}

// These streams bypass the SDK's selected-collection check. The operator
// must reject the other collection even when both sessions belong to Mira.
#[then("only the Friday editor recovers a lost reply after the routed operator restarts")]
fn recover(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let events = Collection::named(ops.mira.id(), "activity");
    let notes = Collection::named(ops.mira.id(), "notes");
    let friday = notes.item(Address::of(b"Friday"));
    let saturday = notes.item(Address::of(b"Saturday"));
    let network = ops.network.credential();
    let provider = ops.locator(FIRST).ids;
    let assignment = ops.directory.placement(notes.subject, notes.collection)?;
    let method = ConnectionMethod::decode(&assignment.locator.access_point)?;
    let routes = ids_routes(ops, method.destination()?)?;
    let stream =
        || Policy::Routed(&routes).open(provider, profiles::IDS, &method, ops.authority.delivery());
    let letter = Target::Item(friday);
    let editor = ceiling(letter, &[letter.read(), letter.submit()])?;
    let target = Target::Collection(events);
    let observe = ceiling(target, &[target.read(), target.subscribe()])?;
    let pending = ops.root.join("pending.json");
    let first = ops.evidence()?.len();
    {
        let (input, output) = stream()?.split();
        let opening = Opening::restricted(network.id, &ops.mira, provider, profiles::IDS)?;
        let mut link = Channel::limited(input, output, opening, &observe)?;
        let mut feed = resource_channel(network, provider, &mut link);
        let mut writer =
            ops.authority
                .open_limited_target(&ops.mira, letter, Some(provider), &editor)?;
        let mut empty = ops.authority.open_limited_collection(
            &ops.mira,
            notes,
            Some(provider),
            &CircuitLimit {
                capabilities: vec![],
            },
        )?;
        outside(empty.client().read(friday, NOTE));
        assert!(feed.snapshot(target)?.page.is_some());
        outside(feed.read(friday, NOTE));
        outside(writer.client().read(saturday, NOTE));
        outside(writer.client().list(query(notes)));
        let request = edit(ops, friday)?;
        outside(feed.submit(assignment.revision, request.record.clone()));
        store::save(&pending, &request)?;
        discard_reply_on(
            stream()?,
            ops,
            &ops.mira,
            &request,
            &Trace::default(),
            Some(&editor),
        )?;
        assert_eq!(writer.client().read(friday, NOTE)?.record, request.record);
    }
    ops.stop(FIRST)?;
    ops.start(FIRST)?;
    let request: Submission = store::load(&pending)?;
    let mut reader = ops.authority.open_item_read(&ops.mira, friday)?;
    outside(
        reader
            .client()
            .submit(request.assignment_revision, request.record.clone()),
    );
    let mut writer =
        ops.authority
            .open_limited_target(&ops.mira, letter, Some(provider), &editor)?;
    let exact = writer
        .client()
        .submit(request.assignment_revision, request.record)?;
    assert_eq!(
        exact.digest,
        reader.client().read(friday, NOTE)?.receipt.body.record
    );
    let rows = ops.evidence()?;
    let sent = &rows[first..];
    assert!(sent.iter().all(|e| e.limited && e.caller == ops.mira.id()));
    assert_eq!(
        sent.iter()
            .map(|e| (e.operation.as_str(), e.ok))
            .collect::<Vec<_>>(),
        [
            ("Read", false),
            ("Snapshot", true),
            ("Read", false),
            ("Read", false),
            ("List", false),
            ("Submit", false),
            ("Submit", true),
            ("Read", true),
            ("Submit", false),
            ("Submit", true),
            ("Read", true),
        ]
    );
    Ok(())
}

#[then("the routed client respects the provider pin, admission withdrawal and key rotation")]
fn admission(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let notes = Collection::named(ops.mira.id(), "notes");
    let friday = notes.item(Address::of(b"Friday"));
    let limit = CircuitLimit::item(friday)?;
    let provider = ops.locator(FIRST).ids;
    let mut active = ops.authority.open_item_read(&ops.mira, friday)?;
    assert_eq!(active.client().read(friday, NOTE)?.record.body.revision, 2);
    let first = ops.evidence()?.len();
    let capture = Capture::new(Source::SdkTrial, 128);
    let trace = capture.action(
        Some(Guest::Notes),
        Operation::Get,
        Some(ops.network.id()),
        Some(ops.mira.id()),
    );
    let client = ops.authority.observed(&trace);
    let wrong = client.open_limited_target(
        &ops.mira,
        Target::Item(friday),
        Some(ops.locator(SECOND).ids),
        &limit,
    );
    assert_eq!(
        wrong.err().unwrap().to_string(),
        "assignment differs from preferred provider"
    );
    let ncs = Ncs::at(
        &ops.root.join("network/providers"),
        ops.network.credential(),
    );
    ncs.permit(&ops.network, Id::new()?, ops.mira.id(), provider.id, false)?;
    assert!(active.client().read(friday, NOTE).is_err());
    let blocked = client.open_item_read(&ops.mira, friday);
    assert_eq!(
        blocked.err().unwrap().to_string(),
        "circuit permission denied"
    );
    let irs = Recipient::Irs(ops.network.id());
    let ids = Recipient::Ids(provider.id);
    assert_eq!(
        capture
            .snapshot()
            .events
            .iter()
            .filter(|e| matches!(e.detail, Detail::Sent { .. }))
            .map(|e| (e.recipient, e.operation))
            .collect::<Vec<_>>(),
        [
            (irs, Operation::OpenLimited),
            (irs, Operation::ResolveCollection),
            (irs, Operation::OpenLimited),
            (irs, Operation::ResolveCollection),
            (ids, Operation::OpenLimited),
        ]
    );
    ncs.permit(&ops.network, Id::new()?, ops.mira.id(), provider.id, true)?;
    let mut old = ops.authority.open_item_read(&ops.mira, friday)?;
    let retired = ops.rotate_mira()?;
    assert!(old.client().read(friday, NOTE).is_err());
    assert!(ops.authority.open_item_read(&retired, friday).is_err());
    assert_eq!(ops.evidence()?.len(), first);
    let mut current = ops.authority.open_item_read(&ops.mira, friday)?;
    assert_eq!(current.client().read(friday, NOTE)?.record.body.revision, 2);
    outside(
        current
            .client()
            .read(notes.item(Address::of(b"Saturday")), NOTE),
    );
    Ok(())
}
