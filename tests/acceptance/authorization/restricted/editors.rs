//! The workshop signs exact changes. An instructor gets only the decisions
//! addressed to them and submits them over their own restricted circuit.
use super::*;
use crate::resource_operators::SECOND;
use trust_network::group::{self, Action, Change, Reply, Request as GroupRequest};

fn signed(
    ops: &Operators,
    editors: &Wallet,
    actor: &Wallet,
    revision: u64,
    action: Action,
) -> Result<GroupRequest> {
    Ok(GroupRequest::Apply(Box::new(editors.sign(Change {
        network: ops.network.credential(),
        provider: ops.locator(SECOND).ids,
        group: editors.id(),
        actor: actor.id(),
        revision,
        action,
    })?)))
}

fn dispatch(ops: &Operators, actor: &Wallet, request: &GroupRequest) -> Result<Reply> {
    ops.authority.group(actor, ops.locator(SECOND).ids, request)
}

fn rights(actor: Id, rights: Vec<Permission>) -> Action {
    Action::SetAccess { actor, rights }
}

#[given("the workshop gives Editors a roster at another provider and admits Jo")]
fn roster(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let editors = Wallet::new()?;
    let provider = Network::open(&ops.root.join("publisher"))?
        .attachment
        .role("collection")?;
    let assignment = group::collection(editors.id());
    let roster = ops.locator(SECOND);
    let mut permissions = Vec::new();
    for actor in [editors.id(), provider.id] {
        permissions.extend([(actor, ops.network.id()), (actor, roster.ids.id)]);
    }
    directory_host::enroll(
        &ops.root.join("network"),
        Enrollment {
            participants: vec![editors.sign(Registration {
                network: ops.network.id(),
                recovery: ops.network.credential(),
            })?],
            identity: None,
            permissions,
        },
    )?;
    ops.directory
        .assign(&ops.network, editors.id(), assignment.collection, 0, roster)?;
    for actor in [provider.id, ops.mira.id(), ops.jo.id()] {
        ops.directory
            .permit_lookup(&ops.network, Id::new()?, assignment, actor, true)?;
    }
    let checker = rights(provider.id, vec![Permission::Query("CheckMember".into())]);
    let instructor = rights(
        ops.mira.id(),
        vec![
            Permission::Command("Admit".into()),
            Permission::Command("Remove".into()),
        ],
    );
    for (revision, action) in [(1, checker), (2, instructor)] {
        dispatch(
            ops,
            &editors,
            &signed(ops, &editors, &editors, revision, action)?,
        )?;
    }
    let admission = signed(ops, &editors, &ops.mira, 3, Action::Admit(ops.jo.id()))?;
    assert!(dispatch(ops, &ops.jo, &admission).is_err());
    dispatch(ops, &ops.mira, &admission)?;
    w.authorization.editors = Some(editors);
    Ok(())
}

#[then("Jo can check his seat without seeing the roster")]
fn privacy(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let editors = w.authorization.editors.as_ref().unwrap();
    let group = editors.id();
    let check = |request| dispatch(ops, &ops.jo, &request);
    assert_eq!(
        check(GroupRequest::CheckGroups {
            groups: vec![group],
            member: ops.jo.id()
        })?,
        Reply::Eligible(vec![true])
    );
    for request in [
        GroupRequest::Roster { group },
        GroupRequest::Changes { group, after: 0 },
        GroupRequest::Check {
            group,
            member: ops.mira.id(),
        },
    ] {
        assert!(
            check(request)
                .unwrap_err()
                .to_string()
                .contains("group permission denied")
        );
    }
    assert_eq!(
        dispatch(ops, editors, &GroupRequest::Roster { group })?,
        Reply::Roster {
            revision: 3,
            members: vec![ops.jo.id()]
        }
    );
    let Reply::Changes(changes) =
        dispatch(ops, editors, &GroupRequest::Changes { group, after: 2 })?
    else {
        anyhow::bail!("missing membership change")
    };
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].body.action, Action::Admit(ops.jo.id()));
    Ok(())
}

fn denied_editor(w: &mut World) -> Result<()> {
    let trial = w.authorization.restricted.as_mut().unwrap();
    denied(
        &mut trial.editor,
        Pattern::Command,
        Request::Publish(trial.second.clone()),
        WITHHELD,
    );
    denied(
        &mut trial.editor,
        Pattern::Subscribe,
        Request::Since(0),
        WITHHELD,
    );
    assert_eq!(
        trial
            .reader
            .call::<_, Option<Signed<Edition>>>(Pattern::Query, &Request::Current)?,
        Some(trial.second.clone())
    );
    Ok(())
}

#[when("the roster goes offline Jo can still read but cannot publish or poll")]
fn outage(w: &mut World) -> Result<()> {
    w.operators.as_mut().unwrap().stop(SECOND)?;
    denied_editor(w)?;
    w.operators.as_mut().unwrap().start(SECOND)?;
    let t = w.authorization.restricted.as_mut().unwrap();
    t.editor
        .call::<_, ()>(Pattern::Command, &Request::Publish(t.second.clone()))
}

#[when("Mira removes Jo while his publishing circuit stays open")]
fn remove(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let group = w.authorization.editors.as_ref().unwrap();
    let removal = signed(ops, group, &ops.mira, 4, Action::Remove(ops.jo.id()))?;
    dispatch(ops, &ops.mira, &removal)?;
    denied_editor(w)
}

#[then("replaying his signed admission leaves Jo outside Editors and able to read")]
fn replay(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let group = w.authorization.editors.as_ref().unwrap();
    let old = signed(ops, group, &ops.mira, 3, Action::Admit(ops.jo.id()))?;
    dispatch(ops, &ops.mira, &old)?;
    assert_eq!(
        dispatch(
            ops,
            &ops.jo,
            &GroupRequest::Check {
                group: group.id(),
                member: ops.jo.id()
            }
        )?,
        Reply::Eligible(vec![false])
    );
    denied_editor(w)
}

#[when("a replacement administrator readmits Jo to Editors")]
fn replace(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let group = w.authorization.editors.as_ref().unwrap();
    // The workshop network's own identity takes over administration.
    let next = &ops.network;
    for (revision, action) in [
        (5, rights(ops.mira.id(), vec![])),
        (
            6,
            rights(next.id(), vec![Permission::Command("Admit".into())]),
        ),
    ] {
        dispatch(ops, group, &signed(ops, group, group, revision, action)?)?;
    }
    let admit = |actor| signed(ops, group, actor, 7, Action::Admit(ops.jo.id()));
    assert!(dispatch(ops, &ops.mira, &admit(&ops.mira)?).is_err());
    dispatch(ops, next, &admit(next)?)?;
    let t = w.authorization.restricted.as_mut().unwrap();
    t.editor
        .call::<_, ()>(Pattern::Command, &Request::Publish(t.second.clone()))
}
