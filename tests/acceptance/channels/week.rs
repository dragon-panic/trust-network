mod screening;
use super::*;
use trust_network::resources::transfer::{Backing, Handoff};

fn send(t: &Workshop, n: u64, kind: Kind, data: Option<&[u8]>) -> Result<Pin> {
    let mut delivery = t.prepare(&t.ops.mira, n, kind, "Rain", data)?;
    delivery.send(&t.ops.authority, &t.ops.mira, |_| Ok(()))
}

#[when("Lee stops at 45 and Jo reads through the reply to photograph 47")]
fn post_week(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    let channel = t.terms.body.channel;
    let mut earlier = None;
    for sequence in 1..=45 {
        let current = send(t, sequence, post(None)?, None)?;
        assert_ne!(earlier, Some(current));
        earlier = Some(current);
    }
    assert_eq!(t.lee_source.refresh(&t.ops.authority, &t.lee)?, 45);
    t.lee_source.mark_read(45)?;
    store::save(&w.temp.0.join("lee-cursor"), &t.lee_source)?;
    send(t, 46, post(None)?, None)?;
    let photo = send(t, 47, post(None)?, Some(screening::PHOTO))?;
    t.picture = Some(photo);
    send(t, 48, post(Some(photo))?, None)?;
    let mut jo = Source::new(channel, t.ops.jo.id(), t.ops.mira.id());
    assert_eq!(jo.refresh(&t.ops.authority, &t.ops.jo)?, 48);
    jo.mark_read(48)?;
    screening::install(t, &jo.entries()[0], &jo.entries()[46])?;
    store::save(&w.temp.0.join("jo-cursor"), &jo)?;
    Ok(())
}

#[then("the withdrawal at 49 reaches Jo without another post")]
fn poll(w: &mut World) -> Result<()> {
    let t = w.workshop.as_ref().unwrap();
    let mut jo: Source = store::load(&w.temp.0.join("jo-cursor"))?;
    let follow = Action::Follow {
        author: jo.author,
        after: jo.cursor()?,
    };
    assert!(matches!(
        t.call(&t.ops.jo, follow.clone())?,
        Reply::Changed(None)
    ));
    let withdrawal = send(t, 49, Kind::Withdraw(t.picture.unwrap()), None)?;
    assert!(matches!(t.call(&t.ops.jo,follow)?,Reply::Changed(Some(p)) if p == withdrawal));
    assert_eq!(jo.refresh(&t.ops.authority, &t.ops.jo)?, 1);
    assert_eq!(jo.read, 48);
    assert_eq!(jo.refresh(&t.ops.authority, &t.ops.jo)?, 0);
    let view = channels::merge(&t.terms, &[jo], false)?;
    assert_eq!(view[46].visibility, Visibility::Withdrawn(withdrawal));
    Ok(())
}

#[when("Mira posts 50 and moves her stream with only the live attachment")]
fn move_source(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    send(t, 50, post(None)?, Some(b"live"))?;
    let ops = &t.ops;
    let channel = t.terms.body.channel;
    let Reply::Opened { definition, .. } = t.call(&ops.mira, Action::Open { key: None })? else {
        anyhow::bail!("no terms")
    };
    assert_eq!(definition.body.revision, 1);
    let source = channel.source(ops.mira.id())?;
    let mut route = ops.authority.open_collection(&ops.mira, source)?;
    let assignment = route.resolution().body.assignment.clone().unwrap();
    let destination = ops.locator(SECOND);
    let package = route
        .client()
        .export(source, &assignment, Some(destination.clone()))?;
    assert_eq!(package.records.len(), 50);
    assert_eq!(package.backings.len(), 1);
    let Backing::Bytes(bytes) = &package.backings[0] else {
        anyhow::bail!("missing file")
    };
    assert_eq!(
        Event::decode(&package.records[49].record)?.attachment(&t.keys.key, bytes)?,
        b"live"
    );
    let mut bad = package.clone();
    bad.backings.clear();
    assert!(
        bad.verify(ops.network.credential(), source, &assignment)
            .is_err()
    );
    for reader in [destination.ids, ops.locator(FIRST).ids] {
        ops.directory
            .permit_lookup(&ops.network, Id::new()?, source, reader.id, true)?;
    }
    store::save(&ops.root.join("moving.json"), &package)?;
    let evidence: Handoff =
        serde_json::from_slice(&ops.command(&["import-collection", SECOND, "moving.json"])?)?;
    ops.switch(&evidence)?;
    let replacement = t.ops.jo.id();
    t.revise(t.ops.network.id(), |d| d.administrator = replacement, None)?;
    t.revise(replacement, |d| d.title = "#water-class".into(), None)?;
    screening::offline(t)?;
    Ok(())
}

#[then("a replacement reader recovers the thread and distinguishes withdrawal from outage")]
fn recover(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    let mut lee: Source = store::load(&w.temp.0.join("lee-cursor"))?;
    assert_eq!(lee.refresh(&t.ops.authority, &t.lee)?, 5);
    assert!(!lee.gap && lee.read == 45);
    let view = channels::merge(&t.terms, std::slice::from_ref(&lee), true)?;
    assert_eq!(view[46].visibility, Visibility::Withdrawn(view[48].pin));
    assert_eq!(view[48].pin.author, t.ops.mira.id());
    assert!(!view[47].missing_parent);
    assert!(
        t.call(
            &t.lee,
            Action::Part {
                event: view[46].pin,
                offset: 0
            }
        )
        .is_err()
    );
    assert_eq!(
        channels::attachment(&t.ops.authority, &t.lee, &view[49], &t.keys.key)?,
        b"live"
    );
    t.ops.stop(SECOND)?;
    assert!(lee.refresh(&t.ops.authority, &t.lee).is_err());
    assert!(lee.gap && lee.entries().len() == 50);
    screening::play(t, lee.entries())?;
    assert_eq!(
        channels::merge(&t.terms, &[lee], true)?[49].visibility,
        Visibility::Visible
    );
    Ok(())
}
