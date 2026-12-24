//! The peer publishes signed evidence. Only the workshop talks to its group IDS.
use super::*;
use service_host::sponsorship::Office;
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};
use trust_network::{
    authorization::Permission,
    federation::{IdentityLink, Mandate, Sponsorship, Synchronize, verify_link},
};

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

fn application(t: &Workshop) -> Result<Signed<Registration>> {
    store::prepared(&t.ops.root.join("application"), || {
        t.lee.sign(Registration {
            network: t.ops.network.id(),
            recovery: t.ops.network.credential(),
        })
    })
}

fn issue(
    t: &Workshop,
    coop: &Operators,
    revision: u64,
    through: u64,
    withdraw: bool,
) -> Result<Signed<Sponsorship>> {
    let terms = Sponsorship {
        destination: t.ops.network.credential(),
        subject: coop.mira.id(),
        purpose: Address::of(b"Visiting Students"),
        application: store::prepared(&coop.root.join("commitment"), || {
            application(t)?.reference()
        })?,
        revision,
        through,
        withdraw,
    };
    let proof = coop.directory.sponsor(&coop.network, terms.clone())?;
    assert_eq!(coop.directory.sponsor(&coop.network, terms)?, proof);
    store::save(&t.ops.root.join(format!("offer-{revision}")), &proof)?;
    Ok(proof)
}

fn sync(
    t: &Workshop,
    evidence: &Signed<Sponsorship>,
    first: bool,
) -> Result<Signed<group::Change>> {
    let mandate: Signed<Mandate> = store::load(&t.ops.root.join("mandate"))?;
    let body = Synchronize {
        mandate: mandate.reference()?,
        evidence: evidence.reference()?,
    };
    let office = Office {
        root: &t.ops.root.join("network"),
        directory: &t.ops.directory,
        operator: &t.ops.network,
        authority: &t.ops.authority,
        group: t.visitors.as_ref().unwrap(),
        locator: &t.ops.locator(FIRST),
    };
    let app = first.then(|| application(t)).transpose()?;
    let wrong = t.ops.mira.sign(body.clone())?;
    assert!(
        office
            .synchronize(&mandate, evidence, &wrong, app.as_ref())
            .is_err()
    );
    let request = t.ops.jo.sign(body)?;
    office
        .synchronize(&mandate, evidence, &request, app.as_ref())?
        .ok_or_else(|| anyhow::anyhow!("expected a local group change"))
}

#[given("Lee applies for Visiting Students with an independent workshop credential")]
fn prepare(w: &mut World) -> Result<()> {
    start_with(w, false)?;
    let coop = Operators::new(&w.temp.0.join("c"))?;
    let t = w.workshop.as_mut().unwrap();
    let ops = &t.ops;
    let group = Wallet::new()?;
    let network = ops.network.credential();
    let provider = ops.locator(FIRST).ids;
    let foreign = coop.mira.credential();
    assert_ne!(foreign.id, t.lee.id());
    assert_ne!(foreign.key, t.lee.credential().key);
    assert!(ops.authority.resolve(t.lee.id()).is_err());
    assert!(ops.authority.resolve(foreign.id).is_err());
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
    change(
        ops,
        &group,
        1,
        group::Action::SetAccess {
            actor: provider.id,
            rights: vec![Permission::Query("CheckMember".into())],
        },
    )?;
    let mandate = ops.network.sign(Mandate {
        sponsor: coop.network.credential(),
        synchronizer: ops.jo.credential(),
        group: group.credential(),
        provider,
        purpose: Address::of(b"Visiting Students"),
        through: now()? + 86400,
    })?;
    store::save(&ops.root.join("mandate"), &mandate)?;
    t.revise(
        ops.mira.id(),
        |d| {
            d.readers.groups.push(Group {
                id: group.id(),
                provider,
                nested: false,
            })
        },
        None,
    )?;
    t.visitors = Some(group);
    w.second_network = Some(coop);
    Ok(())
}

#[when("the synchronizer retries after losing the first enrollment reply")]
fn enroll(w: &mut World) -> Result<()> {
    let t = w.workshop.as_ref().unwrap();
    let coop = w.second_network.as_ref().unwrap();
    let first = issue(t, coop, 1, now()? + 3600, false)?;
    let result = sync(t, &first, true)?;
    assert_eq!(result.body.revision, 2);
    let subject = t.ops.authority.resolve(t.lee.id())?;
    assert_eq!(subject.credential, t.lee.credential());
    assert_eq!(subject.credential_revision, 1);
    assert_eq!(sync(t, &first, true)?, result);
    let group = t.visitors.as_ref().unwrap();
    let roster = t.ops.authority.group(
        group,
        t.ops.locator(FIRST).ids,
        &group::Request::Roster { group: group.id() },
    )?;
    assert_eq!(
        roster,
        group::Reply::Roster {
            revision: 2,
            members: vec![t.lee.id()]
        }
    );
    assert!(t.ops.authority.resolve(coop.mira.id()).is_err());
    assert_eq!(
        t.ops.directory.placement(t.lee.id(), t.lee.id())?.locator,
        t.ops.locator(FIRST)
    );
    Ok(())
}

#[then("reciprocal identity links alone give no channel rights")]
fn links(w: &mut World) -> Result<()> {
    let t = w.workshop.as_ref().unwrap();
    let coop = w.second_network.as_ref().unwrap();
    let purpose = Address::of(b"private correspondence");
    let through = now()? + 1800;
    let forward = coop.mira.sign(IdentityLink {
        network: coop.network.credential(),
        peer: t.ops.network.credential(),
        counterpart: t.lee.credential(),
        purpose,
        through,
    })?;
    let reverse = t.lee.sign(IdentityLink {
        network: t.ops.network.credential(),
        peer: coop.network.credential(),
        counterpart: coop.mira.credential(),
        purpose,
        through,
    })?;
    verify_link(
        &coop.authority,
        &t.ops.authority,
        &forward,
        &reverse,
        purpose,
        now()?,
    )?;
    assert!(
        verify_link(
            &coop.authority,
            &t.ops.authority,
            &forward,
            &reverse,
            Address::of(b"public"),
            now()?
        )
        .is_err()
    );
    assert!(
        verify_link(
            &t.ops.authority,
            &coop.authority,
            &forward,
            &reverse,
            purpose,
            now()?
        )
        .is_err()
    );
    assert!(t.call(&t.lee, Action::Open { key: None }).is_err());
    directory_host::enroll(
        &t.ops.root.join("network"),
        Enrollment {
            participants: vec![],
            identity: None,
            permissions: vec![
                (t.lee.id(), t.ops.network.id()),
                (t.lee.id(), t.ops.locator(FIRST).ids.id),
            ],
        },
    )?;
    assert!(t.call(&t.lee, Action::Observe).is_err());
    Ok(())
}

#[when("the cooperative disconnects and Lee reads the water channel")]
fn disconnect(w: &mut World) -> Result<()> {
    let t = w.workshop.as_ref().unwrap();
    let coop = w.second_network.as_mut().unwrap();
    coop.stop("network")?;
    let log = coop.root.join("traffic");
    let before = fs::read(&log)?;
    for _ in 0..3 {
        let Reply::Opened { definition, .. } = t.call(&t.lee, Action::Open { key: None })? else {
            anyhow::bail!("missing local channel")
        };
        assert_eq!(*definition, t.terms);
    }
    assert_eq!(fs::read(log)?, before);
    Ok(())
}

#[then("a shorter signed visit expires locally and a delayed update cannot restore access")]
fn shorten(w: &mut World) -> Result<()> {
    let t = w.workshop.as_ref().unwrap();
    let coop = w.second_network.as_ref().unwrap();
    let log = coop.root.join("traffic");
    let before = fs::read(&log)?;
    // The cooperative operator can send a signed amendment out of band
    // while the network remains offline. Only this expiry uses a short term.
    let short = issue(t, coop, 2, now()? + 9, false)?;
    assert_eq!(sync(t, &short, false)?.body.revision, 3);
    crate::wait_until(short.body.through + 1)?;
    assert!(t.call(&t.lee, Action::Open { key: None }).is_err());
    let first = store::load(&t.ops.root.join("offer-1"))?;
    assert!(sync(t, &first, false).is_err());
    assert!(sync(t, &short, false).is_err());
    assert!(t.call(&t.lee, Action::Open { key: None }).is_err());
    assert_eq!(fs::read(log)?, before);
    assert_eq!(
        t.ops.authority.resolve(t.lee.id())?.credential,
        t.lee.credential()
    );
    Ok(())
}

#[then("after reconnection withdrawal preserves a direct seat and Lee's cooperative identity")]
fn direct(w: &mut World) -> Result<()> {
    let t = w.workshop.as_ref().unwrap();
    let coop = w.second_network.as_mut().unwrap();
    coop.start("network")?;
    let renewed = issue(t, coop, 3, now()? + 3600, false)?;
    assert_eq!(sync(t, &renewed, false)?.body.revision, 4);
    t.call(&t.lee, Action::Open { key: None })?;
    // Changing the peer cannot undo Lee's already-approved local term.
    // A later withdrawal signed by the old peer needs fresh local approval.
    let initial = coop.network.credential();
    let other = Wallet::for_id(initial.id)?.credential();
    let local = &t.ops.network;
    t.ops.directory.replace_peer(local, initial, other, 1)?;
    let end = issue(t, coop, 4, renewed.body.through, true)?;
    assert!(sync(t, &renewed, false).is_err());
    assert!(sync(t, &end, false).is_err());
    t.call(&t.lee, Action::Open { key: None })?;
    t.ops.directory.replace_peer(local, other, initial, 2)?;
    assert_eq!(sync(t, &renewed, false)?.body.revision, 4);
    let group = t.visitors.as_ref().unwrap();
    change(&t.ops, group, 5, group::Action::Admit(t.lee.id()))?;
    assert_eq!(sync(t, &end, false)?.body.revision, 6);
    assert!(sync(t, &renewed, false).is_err());
    t.call(&t.lee, Action::Open { key: None })?;
    change(&t.ops, group, 7, group::Action::Remove(t.lee.id()))?;
    assert!(t.call(&t.lee, Action::Open { key: None }).is_err());
    assert_eq!(
        coop.authority.resolve(coop.mira.id())?.credential,
        coop.mira.credential()
    );
    Ok(())
}
