//! Circuit admission has priority over either of two memberships and over
//! a direct item grant. Revoking a seat has no such network-wide effect.
use super::*;
use trust_network::{
    authorization::{Grant, Permission, Rights},
    profiles,
    resolution::{Participation, SubjectStatus},
    resources::{Content, Record, Target},
};

#[when("Jo opens the class, a second group and a separately granted notebook")]
fn second_seat(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    let ops = &t.ops;
    let network = ops.network.credential();
    let provider = ops.locator(FIRST).ids;
    let other = Wallet::new()?;
    directory_host::enroll(
        &ops.root.join("network"),
        Enrollment {
            participants: vec![other.sign(Registration {
                network: network.id,
                recovery: network,
            })?],
            identity: None,
            permissions: vec![(other.id(), network.id), (other.id(), provider.id)],
        },
    )?;
    assign(ops, group::collection(other.id()), FIRST, &[])?;
    change(
        ops,
        &other,
        1,
        group::Action::SetAccess {
            actor: provider.id,
            rights: vec![Permission::Query("CheckMember".into())],
        },
    )?;
    change(ops, &other, 2, group::Action::Admit(ops.jo.id()))?;
    let seat = Group {
        id: other.id(),
        provider,
        nested: false,
    };
    t.revise(t.ops.mira.id(), |d| d.readers.groups.push(seat), None)?;
    t.visitors = Some(other);
    let ops = &t.ops;
    let list = Collection::named(ops.mira.id(), "separate notebook");
    ops.define(&ops.mira, list, vec!["note/plain/1".into()], FIRST)?;
    ops.directory
        .permit_lookup(&ops.network, Id::new()?, list, ops.jo.id(), true)?;
    let item = list.item(Address::of(b"Thursday"));
    let target = Target::Item(item);
    let mut route = ops.authority.open_collection(&ops.mira, list)?;
    route.client().submit(
        1,
        ops.mira.sign(Record {
            item,
            schema: "note/plain/1".into(),
            revision: 1,
            content: Content::Value(b"private".to_vec()),
        })?,
    )?;
    route.client().grant(
        target,
        ops.mira.sign(Grant {
            issuance: Id::new()?,
            network,
            service: provider.id,
            subject: ops.jo.id().into(),
            scope: target.scope()?,
            profile: profiles::IDS.into(),
            rights: Rights::Direct(vec![target.read(), target.subscribe()]),
            through: u64::MAX,
        })?,
    )?;
    t.queued = Some(t.prepare(&ops.jo, 1, post(None)?, "Waiting", None)?);
    Ok(())
}

#[then("suspension stops all three paths and reinstatement restores only surviving rights")]
fn suspend(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    let ops = &t.ops;
    let list = Collection::named(ops.mira.id(), "separate notebook");
    let item = list.item(Address::of(b"Thursday"));
    let target = Target::Item(item);
    let open = || ops.authority.open_collection(&ops.jo, list);
    let mut reading = open()?;
    let mut notices = open()?;
    let cursor = notices.client().snapshot(target)?.cursor;
    reading.client().read(item, "note/plain/1")?;
    let status = |revision, status| {
        ops.directory.set_status(
            &ops.network,
            SubjectStatus {
                subject: ops.jo.id(),
                revision,
                status,
            },
        )
    };
    let mut draft = t.queued.take().unwrap();
    status(1, Participation::Suspended)?;
    assert!(open().is_err());
    assert!(reading.client().read(item, "note/plain/1").is_err());
    assert!(notices.client().poll(target, cursor).is_err());
    assert!(t.call(&ops.jo, Action::Open { key: None }).is_err());
    assert!(
        t.call(
            &ops.jo,
            Action::Follow {
                author: ops.mira.id(),
                after: None
            }
        )
        .is_err()
    );
    assert!(draft.send(&ops.authority, &ops.jo, |_| Ok(())).is_err());
    change(ops, &t.editors, 5, group::Action::Remove(ops.jo.id()))?;
    status(2, Participation::Active)?;
    // The second seat is reader-only. The independent notebook is unchanged.
    t.call(&ops.jo, Action::Open { key: None })?;
    assert!(t.call(&ops.jo, Action::Observe).is_err());
    assert!(draft.send(&ops.authority, &ops.jo, |_| Ok(())).is_err());
    change(
        ops,
        t.visitors.as_ref().unwrap(),
        3,
        group::Action::Remove(ops.jo.id()),
    )?;
    assert!(t.call(&ops.jo, Action::Open { key: None }).is_err());
    open()?.client().read(item, "note/plain/1")?;
    assert_eq!(open()?.client().poll(target, cursor)?.cursor, cursor);
    Ok(())
}
