//! Exercise the service directly on simultaneous channels with one owner.
//! The routed SDK also checks the selected collection, so it cannot by
//! itself establish what an authenticated service would refuse.
use super::*;
use trust_network::public;

pub(super) fn outside<T: std::fmt::Debug>(result: Result<T>) {
    assert_eq!(result.unwrap_err().to_string(), "outside circuit limit");
}

pub(super) fn ceiling(target: Target, permissions: &[Permission]) -> Result<CircuitLimit> {
    let scope = target.scope()?;
    Ok(CircuitLimit {
        capabilities: permissions
            .iter()
            .map(|p| (p.clone(), scope.clone()))
            .collect(),
    })
}

pub(super) fn edit(ops: &Operators, item: Item) -> Result<Submission> {
    Ok(Submission {
        provider: ops.locator(FIRST).ids.id,
        assignment_revision: ops
            .directory
            .placement(item.collection.subject, item.collection.collection)?
            .revision,
        expected_revision: 1,
        record: ops.mira.sign(Record {
            item,
            schema: NOTE.into(),
            revision: 2,
            content: Content::Value(b"Meet by the gate".to_vec()),
        })?,
    })
}

#[when("Mira opens disjoint owner sessions for Observe and the Friday editor")]
fn concurrent(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let t = w.access.trial.as_ref().unwrap();
    let target = Target::Collection(t.activity);
    let item = t.activity.item(Address::of(b"session"));
    let notes = t.friday.collection;
    let letter = Target::Item(t.friday);
    let reader = ceiling(target, &[target.read(), target.subscribe()])?;
    let editor = ceiling(letter, &[letter.read(), letter.submit()])?;
    let updates = ceiling(target, &[target.subscribe()])?;
    let empty = CircuitLimit {
        capabilities: vec![],
    };
    compare(ops, &ops.mira, t.activity, None)?;
    compare(ops, &t.reader, t.activity, None)?;
    compare(ops, &ops.mira, t.activity, Some(&reader))?;

    let open = |limit: &CircuitLimit| open_direct(ops, &ops.mira, Some(limit));
    let mut read = open(&reader)?;
    let mut write = open(&editor)?;
    let mut changes = open(&updates)?;
    let mut stop = open(&empty)?;
    let public = Collection::named(ops.mira.id(), "bulletins");
    ops.define(&ops.mira, public, vec![NOTE.into()], FIRST)?;
    let placement = ops.directory.placement(public.subject, public.collection)?;
    let route = ops.authority.disclose_placement(&ops.mira, placement)?;
    let release = Request::Public(Box::new(public::Query {
        item: public.item(Address::of(b"news")),
        schema: NOTE.into(),
        route,
    }));
    let previous = ops.evidence()?.len();
    let network = ops.network.credential();
    let provider = ops.locator(FIRST).ids;
    for link in [&mut read, &mut stop] {
        outside(link.call::<_, Reply>(release.pattern(), &release));
    }
    let mut none = resource_channel(network, provider, &mut stop);
    outside(none.list(query(t.activity)));
    outside(none.read(t.friday, NOTE));
    let mut observe = resource_channel(network, provider, &mut read);
    let mut notes_client = resource_channel(network, provider, &mut write);
    let mut feed = resource_channel(network, provider, &mut changes);
    let snapshot = feed.snapshot(target)?;
    assert!(snapshot.page.is_none());
    outside(feed.list(query(t.activity)));
    outside(feed.read(item, NOTE));
    assert!(observe.snapshot(target)?.page.is_some());
    outside(observe.list(query(notes)));
    outside(observe.grant(target, t.list.clone()));
    let request = edit(ops, t.friday)?;
    outside(observe.submit(request.assignment_revision, request.record.clone()));
    assert_eq!(notes_client.read(t.friday, NOTE)?.record.body.revision, 1);
    outside(notes_client.describe(notes));
    outside(notes_client.list(query(notes)));
    outside(notes_client.read(item, NOTE));
    let saturday = notes.item(Address::of(b"Saturday"));
    let other = edit(ops, saturday)?;
    outside(notes_client.submit(other.assignment_revision, other.record));
    let rows = ops.evidence()?;
    let sent = &rows[previous..];
    assert!(sent.iter().all(|e| e.limited && e.caller == ops.mira.id()));
    assert_eq!(
        sent.iter()
            .map(|e| (e.operation.as_str(), e.ok))
            .collect::<Vec<_>>(),
        [
            ("Public", false),
            ("Public", false),
            ("List", false),
            ("Read", false),
            ("Snapshot", true),
            ("List", false),
            ("Read", false),
            ("Snapshot", true),
            ("List", false),
            ("Grant", false),
            ("Submit", false),
            ("Read", true),
            ("Describe", false),
            ("List", false),
            ("Read", false),
            ("Submit", false),
        ]
    );
    activity(ops, t.activity, 2)?;
    assert_eq!(feed.poll(target, snapshot.cursor)?.notices.len(), 1);
    assert_eq!(
        observe.list(query(t.activity))?.records[0]
            .record
            .body
            .revision,
        2
    );
    store::save(&ops.root.join("limited-pending.json"), &request)?;
    discard_reply(ops, &ops.mira, &request, &Trace::default(), Some(&editor))?;
    assert_eq!(notes_client.read(t.friday, NOTE)?.record, request.record);
    outside(observe.read(t.friday, NOTE));
    Ok(())
}

#[then("only the approved Friday session recovers the lost edit without widening access")]
fn recover(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let t = w.access.trial.as_ref().unwrap();
    ops.stop(FIRST)?;
    ops.start(FIRST)?;
    let request: Submission = store::load(&ops.root.join("limited-pending.json"))?;
    let assignment = request.assignment_revision;
    let record = request.record;
    let target = Target::Item(t.friday);
    let notes = t.friday.collection;
    let provider = ops.locator(FIRST).ids;
    let editor = ceiling(target, &[target.read(), target.submit()])?;
    let first = ops.evidence()?.len();
    let open = |actor: &Wallet, limit: &CircuitLimit| {
        ops.authority
            .open_limited_target(actor, target, Some(provider), limit)
    };
    let mut owner = open(&ops.mira, &editor)?;
    let exact = owner.client().submit(assignment, record.clone())?;
    let mut read_only = open(&ops.mira, &CircuitLimit::item(t.friday)?)?;
    outside(read_only.client().submit(assignment, record.clone()));
    let current = read_only.client().read(t.friday, NOTE)?;
    assert_eq!(exact.digest, current.receipt.body.record);
    assert_eq!(current.record, record);
    let rows = ops.evidence()?;
    let recovery = &rows[first..];
    assert!(
        recovery
            .iter()
            .all(|e| e.limited && e.caller == ops.mira.id())
    );
    assert_eq!(
        recovery
            .iter()
            .map(|e| (e.operation.as_str(), e.ok))
            .collect::<Vec<_>>(),
        [("Submit", true), ("Submit", false), ("Read", true)]
    );

    let permit = grant(
        ops,
        &t.writer,
        target,
        vec![target.submit()],
        types::now()? + 300,
    )?;
    let mut delegate = open(&t.writer, &editor)?;
    refused(delegate.client().read(t.friday, NOTE));
    assert_eq!(delegate.client().submit(assignment, record.clone())?, exact);
    withdraw(ops, notes, &permit)?;
    refused(delegate.client().submit(assignment, record));
    let rows = ops.evidence()?;
    assert_eq!(
        rows[first..]
            .iter()
            .filter(|e| e.caller == t.writer.id())
            .map(|e| (e.operation.as_str(), e.limited, e.ok))
            .collect::<Vec<_>>(),
        [
            ("Read", true, false),
            ("Submit", true, true),
            ("Submit", true, false)
        ]
    );
    // Item Submit is wider than a text-only proposal. A fresh owner
    // signature is still necessary for a removal.
    let mut removal = current.record.body;
    removal.revision += 1;
    removal.content = Content::Removed;
    owner.client().submit(assignment, ops.mira.sign(removal)?)?;
    let saturday = notes.item(Address::of(b"Saturday"));
    let mut control = ops.authority.open_item_read(&ops.mira, saturday)?;
    assert_eq!(
        control.client().read(saturday, NOTE)?.record.body.revision,
        1
    );
    Ok(())
}

#[then(
    "blocking the restricted owner session stops delivery and reopening but preserves ownership"
)]
fn stop(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let t = w.access.trial.as_ref().unwrap();
    let previous = ops.evidence()?.len();
    binding::restricted(
        &ops.authority,
        &ops.mira,
        t.activity,
        ops.locator(FIRST).ids,
        t.friday.collection,
        signed_release(Target::Collection(t.activity))?,
    )?;
    let rows = ops.evidence()?;
    let sent = &rows[previous..];
    assert!(sent.iter().all(|e| e.ok
        && e.limited
        && e.caller == ops.mira.id()
        && e.collection == t.activity.collection));
    assert_eq!(
        sent.iter()
            .map(|e| e.operation.as_str())
            .collect::<Vec<_>>(),
        ["Describe", "List", "Snapshot", "Poll", "List"]
    );
    let mut owner = ops.authority.open_collection(&ops.mira, t.activity)?;
    assert_eq!(owner.client().list(query(t.activity))?.records.len(), 1);
    Ok(())
}

#[then("a provider move stops the open session and the old pin prevents automatic reconnection")]
fn moved(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let collection = w.access.trial.as_ref().unwrap().activity;
    let item = collection.item(Address::of(b"session"));
    let limit = CircuitLimit::item(item)?;
    let first = ops.locator(FIRST).ids;
    let mut active =
        ops.authority
            .open_limited_target(&ops.mira, Target::Item(item), Some(first), &limit)?;
    let original = active.client().read(item, NOTE)?.record;
    let package = ops.export("activity", Some(SECOND))?;
    ops.switch(&ops.stage("activity", SECOND, &package)?)?;
    let error = active.client().read(item, NOTE).unwrap_err().to_string();
    assert!(
        matches!(
            error.as_str(),
            "private assignment" | "wrong IDS destination"
        ),
        "{error}"
    );

    let capture = Capture::new(Source::SdkTrial, 32);
    let trace = capture.action(
        Some(Guest::Observe),
        Operation::Get,
        Some(ops.network.id()),
        Some(ops.mira.id()),
    );
    let observed = ops.authority.observed(&trace);
    let rejected = observed.open_limited_target(&ops.mira, Target::Item(item), Some(first), &limit);
    assert_eq!(
        rejected.err().unwrap().to_string(),
        "assignment differs from preferred provider"
    );
    assert!(
        !capture
            .snapshot()
            .events
            .iter()
            .any(|e| matches!(e.recipient, Recipient::Ids(_)))
    );
    let mut replacement = ops.authority.open_limited_target(
        &ops.mira,
        Target::Item(item),
        Some(ops.locator(SECOND).ids),
        &limit,
    )?;
    assert_eq!(replacement.revision(), 2);
    assert_eq!(replacement.client().read(item, NOTE)?.record, original);
    Ok(())
}
