use super::*;
use trust_network::authorization::Permission;

#[when("Visiting Students give Lee a second path into Thursday Class")]
fn visitors(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    let ops = &t.ops;
    let group = Wallet::new()?;
    let network = ops.network.credential();
    let provider = ops.locator(FIRST).ids;
    directory_host::enroll(
        &ops.root.join("network"),
        Enrollment {
            participants: vec![group.sign(Registration {
                network: network.id,
                recovery: network,
            })?],
            identity: None,
            permissions: vec![(group.id(), network.id), (group.id(), provider.id)],
        },
    )?;
    assign(ops, group::collection(group.id()), FIRST, &[])?;
    assign(
        ops,
        t.terms.body.channel.source(t.lee.id())?,
        SECOND,
        &[provider.id],
    )?;
    change(
        ops,
        &group,
        1,
        group::Action::SetAccess {
            actor: provider.id,
            rights: vec![Permission::Query("CheckMember".into())],
        },
    )?;
    change(ops, &group, 2, group::Action::Admit(t.lee.id()))?;
    change(
        ops,
        &t.editors,
        5,
        group::Action::Nest {
            group: group.id(),
            enabled: true,
        },
    )?;
    // Reverse the link as well. It must never create a seat on its own.
    change(
        ops,
        &group,
        3,
        group::Action::Nest {
            group: t.editors.id(),
            enabled: true,
        },
    )?;
    t.call(&t.lee, Action::Open { key: None })?;
    change(ops, &t.editors, 6, group::Action::Remove(t.lee.id()))?;
    assert!(t.call(&t.lee, Action::Open { key: None }).is_err());
    change(ops, &t.editors, 7, group::Action::Admit(t.lee.id()))?;
    t.revise(t.ops.mira.id(), |d| d.readers.groups[0].nested = true, None)?;
    t.call(&t.lee, Action::Open { key: None })?;
    t.visitors = Some(group);
    Ok(())
}

#[then("Lee keeps only reading through the second path after losing his direct seat")]
fn reader(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    change(&t.ops, &t.editors, 8, group::Action::Remove(t.lee.id()))?;
    let direct = t.ops.authority.group(
        &t.editors,
        t.ops.locator(FIRST).ids,
        &group::Request::Check {
            group: t.editors.id(),
            member: t.lee.id(),
        },
    )?;
    assert_eq!(direct, group::Reply::Eligible(vec![false]));
    assert!(t.call(&t.lee, Action::Observe).is_err());
    let mut draft = t.prepare(&t.lee, 1, post(None)?, "Rain", None)?;
    assert!(draft.send(&t.ops.authority, &t.lee, |_| Ok(())).is_err());
    assert_eq!(t.lee_source.refresh(&t.ops.authority, &t.lee)?, 0);
    Ok(())
}

#[then("removing Lee from Visiting Students leaves a cycle with no seat")]
fn cycle(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    change(
        &t.ops,
        t.visitors.as_ref().unwrap(),
        4,
        group::Action::Remove(t.lee.id()),
    )?;
    assert!(t.call(&t.lee, Action::Open { key: None }).is_err());
    assert!(t.lee_source.refresh(&t.ops.authority, &t.lee).is_err());
    Ok(())
}
