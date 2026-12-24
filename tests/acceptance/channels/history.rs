use super::*;

#[when("Mira opens a second channel with continuous individual admissions")]
fn strict(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    let mut d = t.terms.body.clone();
    d.channel.id = Id::new()?;
    d.title = "#field".into();
    d.history = History::FromAdmission;
    assert!(d.clone().approve(&t.ops.network, None).is_err());
    d.readers = Audience {
        identities: vec![t.ops.mira.id(), t.ops.jo.id()],
        groups: vec![],
    };
    assign(
        &t.ops,
        d.channel.source(t.ops.mira.id())?,
        FIRST,
        &[t.ops.jo.id(), t.lee.id()],
    )?;
    let secrets = Secrets::fresh()?;
    secrets.bind(&mut d);
    let definition = d.approve(&t.ops.network, None)?;
    t.ops.authority.channel_request(
        &t.ops.network,
        None,
        &Request {
            channel: definition.body.channel,
            action: Action::Revise {
                definition: Box::new(definition.clone()),
                secrets: Some(secrets.clone()),
            },
        },
    )?;
    t.keys = secrets;
    t.terms = definition;
    t.prepare(&t.ops.mira, 1, post(None)?, "Friday", None)?
        .send(&t.ops.authority, &t.ops.mira, |_| Ok(()))?;
    Ok(())
}

#[then("Lee cannot unlock the earlier issue and Jo cannot unlock his missing week")]
fn history(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    let (mira, jo, lee) = (t.ops.mira.id(), t.ops.jo.id(), t.lee.id());
    let friday = t.terms.body.key;
    t.call(&t.ops.jo, Action::Open { key: None })?;
    assert!(t.call(&t.lee, Action::Open { key: None }).is_err());
    let edit = |d: &mut Definition| d.readers.identities = vec![mira, lee];
    assert!(t.revise(mira, edit, None).is_err());
    let mut independent = Secrets::fresh()?;
    independent.topic = t.keys.topic;
    t.revise(mira, edit, Some(independent))?;
    let missed = t.terms.body.key;
    t.prepare(&t.ops.mira, 2, post(None)?, "Monday", None)?
        .send(&t.ops.authority, &t.ops.mira, |_| Ok(()))?;
    let ask = |key| Action::Open { key: Some(key) };
    assert!(t.call(&t.lee, ask(friday)).is_err());
    t.call(&t.lee, ask(missed))?;
    assert!(t.call(&t.ops.jo, ask(missed)).is_err());
    t.revise(
        mira,
        |d| d.readers.identities.push(jo),
        Some(Secrets::fresh()?),
    )?;
    assert!(t.call(&t.ops.jo, ask(friday)).is_err());
    assert!(t.call(&t.ops.jo, ask(missed)).is_err());
    t.call(&t.ops.jo, Action::Open { key: None })?;
    t.call(&t.ops.mira, ask(friday))?;
    t.call(&t.lee, ask(missed))?;
    let mut topic_only = Secrets::fresh()?;
    topic_only.key = t.keys.key;
    t.revise(mira, |_| {}, Some(topic_only))?;
    t.call(&t.lee, Action::Observe)?;
    Ok(())
}
