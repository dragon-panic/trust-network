use super::*;
use trust_network::{
    Address,
    contributions::{Cursor, Delivery, Notices, Records},
};

pub(super) fn share(
    ops: &Operators,
    route: Route,
    actor: &Wallet,
    stream: Option<Id>,
    bodies: bool,
) -> Result<Address> {
    ops.directory
        .permit_lookup(&ops.network, Id::new()?, route.collection, actor.id(), true)?;
    let mut permissions = vec![Permission::Subscribe("Appended".into())];
    if bodies {
        permissions.insert(0, Permission::Query("ReadBatches".into()));
    }
    let grant = ops.mira.sign(Grant {
        issuance: Id::new()?,
        network: ops.network.credential(),
        subject: actor.id().into(),
        service: route.provider.id,
        profile: profiles::CONTRIBUTIONS.into(),
        scope: route.collection.scope()?,
        rights: Rights::Direct(permissions),
        through: types::now()? + 3600,
    })?;
    let reference = grant.reference()?;
    let instruction = change(
        ops,
        route,
        Action::Share {
            grant: Box::new(grant),
            stream,
        },
    )?;
    apply(
        &mut open(ops, &ops.mira, route, &["ShareLog"])?,
        &instruction,
    )?;
    Ok(reference)
}

pub(super) fn follow(ops: &Operators, actor: &Wallet, route: Route) -> Result<RoutedContributions> {
    open(ops, actor, route, &["ReadBatches", "Appended"])
}

pub(super) fn read(
    link: &mut RoutedContributions,
    stream: Option<Id>,
    after: Option<Cursor>,
    through: Option<Cursor>,
) -> Result<Records> {
    let Reply::Read(result) = link.call(Request::Read {
        route: link.route(),
        stream,
        after,
        through,
        limit: 1,
    })?
    else {
        anyhow::bail!("missing contribution page")
    };
    Ok(result.body)
}

pub(super) fn poll(
    link: &mut RoutedContributions,
    stream: Option<Id>,
    after: Option<Cursor>,
) -> Result<Notices> {
    let Reply::Notices(result) = link.call(Request::Notices {
        route: link.route(),
        stream,
        after,
        limit: 1,
    })?
    else {
        anyhow::bail!("missing notices")
    };
    Ok(result.body)
}

fn visible(ops: &Operators) -> Result<Option<Id>> {
    Ok(Some(saved(ops, 0, 1)?.body.stream))
}

#[given("Jo can read and follow one station while the other station can only follow it")]
fn permissions(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    t.prepare(ops, 0, 3)?;
    t.prepare(ops, 1, 1)?;
    let stream = visible(ops)?;
    let observer = &t.writers[1].actor;
    let readers = [
        share(ops, t.route, &ops.jo, stream, true)?,
        share(ops, t.route, observer, stream, false)?,
    ];
    store::save(&ops.root.join("readers"), &readers)?;
    let mut jo = follow(ops, &ops.jo, t.route)?;
    refused(read(&mut jo, None, None, None));
    refused(poll(&mut jo, None, None));
    let mut station = follow(ops, observer, t.route)?;
    refused(read(&mut station, stream, None, None));
    let start = poll(&mut station, stream, None)?;
    assert!(start.digests.is_empty());
    store::save(&ops.root.join("start"), &start.through)
}

#[when("two readings arrive and Jo stops after the first page")]
fn interrupt(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let mut sender = t.writer(ops, 0)?;
    for i in 1..=2 {
        append(&mut sender, &saved(ops, 0, i)?)?;
    }
    let stream = visible(ops)?;
    let first = read(&mut follow(ops, &ops.jo, t.route)?, stream, None, None)?;
    assert!(first.next.is_some());
    let mut owner = follow(ops, &ops.mira, t.route)?;
    let cutoff = poll(&mut owner, None, None)?.through;
    store::save(&ops.root.join("interrupted"), &(first, cutoff))
}

#[when("an older reading arrives from the hidden station and the provider restarts")]
fn late(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let late = saved(ops, 1, 1)?;
    let mut sender = t.writer(ops, 1)?;
    let receipt = append(&mut sender, &late)?;
    assert_eq!(append(&mut sender, &late)?, receipt);
    ops.stop(FIRST)?;
    ops.start(FIRST)
}

#[then("the repeated page and notices reveal no hidden change")]
fn hidden(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let stream = visible(ops)?;
    let (first, cutoff): (Records, Cursor) = store::load(&ops.root.join("interrupted"))?;
    let mut jo = follow(ops, &ops.jo, t.route)?;
    assert_eq!(read(&mut jo, stream, None, None)?, first);
    assert_eq!(
        poll(&mut jo, stream, Some(first.through))?.through,
        first.through
    );
    let mut owner = follow(ops, &ops.mira, t.route)?;
    let late = poll(&mut owner, None, Some(cutoff))?;
    assert_eq!(late.digests, [saved(ops, 1, 1)?.reference()?]);
    assert!(
        poll(&mut owner, None, Some(late.through))?
            .digests
            .is_empty()
    );
    // Changing reader or stream invalidates an otherwise genuine cursor.
    refused(poll(&mut owner, stream, Some(first.through)));
    refused(read(&mut owner, stream, Some(cutoff), None));
    let mut station = follow(ops, &t.writers[1].actor, t.route)?;
    let start: Cursor = store::load(&ops.root.join("start"))?;
    let one = poll(&mut station, stream, Some(start))?;
    assert!(one.more);
    let two = poll(&mut station, stream, Some(one.through))?;
    assert!(!two.more);
    assert_eq!(one.digests, [saved(ops, 0, 1)?.reference()?]);
    assert_eq!(two.digests, [saved(ops, 0, 2)?.reference()?]);
    Ok(())
}

#[when("a new reading arrives before Jo finishes the snapshot")]
fn newer(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    append(&mut t.writer(ops, 0)?, &saved(ops, 0, 3)?)?;
    Ok(())
}

#[then("Jo and Mira agree at the saved cutoff and see the new reading once")]
fn compare(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let stream = visible(ops)?;
    let (first, _): (Records, Cursor) = store::load(&ops.root.join("interrupted"))?;
    let mut jo = follow(ops, &ops.jo, t.route)?;
    let second = read(&mut jo, stream, first.next, Some(first.through))?;
    assert_eq!(second.through, first.through);
    assert_eq!(second.next, None);
    let next = poll(&mut jo, stream, Some(second.through))?;
    assert_eq!(next.digests, [saved(ops, 0, 3)?.reference()?]);
    let third = read(&mut jo, stream, Some(second.through), Some(next.through))?;
    assert_eq!(third.next, None);
    assert!(
        poll(&mut jo, stream, Some(third.through))?
            .digests
            .is_empty()
    );

    let entries = page(ops, t.route, 0)?.entries;
    assert_eq!(entries.len(), 4);
    let expected: Vec<_> = entries
        .into_iter()
        .filter(|e| Some(e.batch.body.stream) == stream)
        .map(|e| Delivery {
            batch: e.batch,
            receipt: e.receipt,
        })
        .collect();
    assert_eq!(expected.len(), 3);
    assert_eq!(first.entries, expected[..1]);
    assert_eq!(second.entries, expected[1..2]);
    assert_eq!(third.entries, expected[2..]);

    // A stale assignment must fail at the service even on a restricted wire
    // that bypasses the SDK's route check, including on an exact payload retry.
    let mut wire = retry::Wire::open(ops, &t.writers[0].actor, t.route)?;
    let mut stale = saved(ops, 0, 3)?.body;
    stale.route.assignment += 1;
    let request = Request::Append(Box::new(ops.mira.sign(stale)?));
    assert!(refused(wire.channel.call::<_, Reply>(request.pattern(), &request)).contains("stale"));
    Ok(())
}

#[then("withdrawal ends reads and notices on the open connections")]
fn withdrawal(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let stream = visible(ops)?;
    let mut jo = follow(ops, &ops.jo, t.route)?;
    let mut station = follow(ops, &t.writers[1].actor, t.route)?;
    let current = read(&mut jo, stream, None, None)?;
    let start = poll(&mut station, stream, None)?.through;
    let mut owner = open(ops, &ops.mira, t.route, &["UnshareLog"])?;
    let readers: [Address; 2] = store::load(&ops.root.join("readers"))?;
    for reference in readers {
        apply(
            &mut owner,
            &change(ops, t.route, Action::Unshare(reference))?,
        )?;
    }
    refused(read(&mut jo, stream, current.next, Some(current.through)));
    refused(poll(&mut jo, stream, Some(current.through)));
    refused(poll(&mut station, stream, Some(start)));
    Ok(())
}
