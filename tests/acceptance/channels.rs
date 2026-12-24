mod history;
mod nested;
mod setup;
mod sponsorship;
mod status;
mod week;
use super::{
    World,
    resource_operators::{FIRST, Operators, SECOND},
};
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use service_host::directory_host::{self, Enrollment};
use trust_network::{
    Address, Id, Signed, Wallet,
    channel::{
        Action, Audience, Channel, Definition, Event, Group, Header, History, Kind, Order, Pin,
        Reply, Request, Secrets, Status,
    },
    channels::{self, Delivery, Source, Visibility},
    group,
    resolution::Registration,
    resources::{Collection, FRAME_BYTES},
};

pub struct Workshop {
    ops: Operators,
    editors: Wallet,
    visitors: Option<Wallet>,
    lee: Wallet,
    terms: Signed<Definition>,
    keys: Secrets,
    picture: Option<Pin>,
    saved: Vec<u8>,
    lee_source: Source,
    queued: Option<Delivery>,
}

fn assign(ops: &Operators, c: Collection, host: &str, readers: &[Id]) -> Result<()> {
    ops.directory
        .assign(&ops.network, c.subject, c.collection, 0, ops.locator(host))?;
    for &reader in readers {
        ops.directory
            .permit_lookup(&ops.network, Id::new()?, c, reader, true)?;
    }
    Ok(())
}

fn change(ops: &Operators, group: &Wallet, revision: u64, action: group::Action) -> Result<()> {
    let provider = ops.locator(FIRST).ids;
    let signed = group.sign(group::Change {
        network: ops.network.credential(),
        provider,
        group: group.id(),
        actor: group.id(),
        revision,
        action,
    })?;
    ops.authority
        .group(group, provider, &group::Request::Apply(Box::new(signed)))?;
    Ok(())
}

#[given("Thursday Class can read and contribute to a private water channel")]
fn start(w: &mut World) -> Result<()> {
    start_with(w, true)
}

fn start_with(w: &mut World, enroll_lee: bool) -> Result<()> {
    let ops = Operators::new(&w.temp.0)?;
    let editors = Wallet::new()?;
    let lee = Wallet::new()?;
    let network = ops.network.credential();
    let provider = ops.locator(FIRST).ids;
    let other = ops.locator(SECOND).ids;
    let mut participants = vec![];
    let mut permissions = vec![];
    for actor in std::iter::once(&editors).chain(enroll_lee.then_some(&lee)) {
        participants.push(actor.sign(Registration {
            network: network.id,
            recovery: network,
        })?);
        for target in [network.id, provider.id, other.id] {
            permissions.push((actor.id(), target))
        }
    }
    directory_host::enroll(
        &ops.root.join("network"),
        Enrollment {
            participants,
            identity: None,
            permissions,
        },
    )?;
    let channel = Channel {
        network,
        id: Id::new()?,
    };
    let class = [ops.mira.id(), ops.jo.id(), lee.id()];
    assign(&ops, group::collection(editors.id()), FIRST, &[])?;
    assign(
        &ops,
        channel.controls(),
        FIRST,
        &[class[0], class[1], class[2], other.id],
    )?;
    assign(&ops, channel.source(ops.mira.id())?, FIRST, &class)?;
    assign(
        &ops,
        channel.source(ops.jo.id())?,
        SECOND,
        &[class[0], class[1], class[2], provider.id],
    )?;
    change(
        &ops,
        &editors,
        1,
        group::Action::SetAccess {
            actor: provider.id,
            rights: vec![trust_network::authorization::Permission::Query(
                "CheckMember".into(),
            )],
        },
    )?;
    for (i, member) in class
        .into_iter()
        .take(if enroll_lee { 3 } else { 2 })
        .enumerate()
    {
        change(&ops, &editors, i as u64 + 2, group::Action::Admit(member))?;
    }
    let audience = Audience {
        groups: vec![Group {
            id: editors.id(),
            provider,
            nested: false,
        }],
        identities: vec![],
    };
    let keys = Secrets::fresh()?;
    let mut terms = Definition {
        channel,
        provider,
        actor: network.id,
        revision: 1,
        title: "#water".into(),
        administrator: ops.mira.id(),
        moderators: vec![ops.jo.id()],
        readers: audience.clone(),
        observers: audience.clone(),
        writers: audience,
        discovery: Wallet::new()?.credential(),
        order: Order::AuthorStreams,
        history: History::IncludeEarlier,
        retention_days: 30,
        key: Address::of(b""),
        topic: Address::of(b""),
        status: Status::Active,
        hidden: vec![],
    };
    keys.bind(&mut terms);
    let terms = terms.approve(&ops.network, None)?;
    let revise = Request {
        channel,
        action: Action::Revise {
            definition: Box::new(terms.clone()),
            secrets: Some(keys.clone()),
        },
    };
    ops.authority.channel_request(&ops.network, None, &revise)?;
    let lee_source = Source::new(channel, lee.id(), ops.mira.id());
    w.workshop = Some(Box::new(Workshop {
        ops,
        lee,
        editors,
        keys,
        terms,
        lee_source,
        picture: None,
        saved: vec![],
        queued: None,
        visitors: None,
    }));
    Ok(())
}

impl Workshop {
    fn call(&self, actor: &Wallet, action: Action) -> Result<Reply> {
        self.ops.authority.channel_request(
            actor,
            None,
            &Request {
                channel: self.terms.body.channel,
                action,
            },
        )
    }

    fn prepare(
        &self,
        actor: &Wallet,
        sequence: u64,
        kind: Kind,
        text: &str,
        photo: Option<&[u8]>,
    ) -> Result<Delivery> {
        let Reply::Opened { definition, key } = self.call(actor, Action::Open { key: None })?
        else {
            anyhow::bail!("missing terms")
        };
        assert_eq!(*definition, self.terms);
        let pending = Event::seal(
            actor,
            Header {
                channel: definition.body.channel,
                author: actor.id(),
                operation: Id::new()?,
                sequence,
                terms: definition.reference()?,
                key: definition.body.key,
                kind,
                attachment: None,
            },
            &key,
            text,
            photo,
        )?;
        let provider = self
            .ops
            .locator(if actor.id() == self.ops.mira.id() {
                FIRST
            } else {
                SECOND
            })
            .ids;
        Ok(Delivery {
            pending,
            provider,
            accepted: None,
            announced: false,
        })
    }

    fn revise(
        &mut self,
        actor: Id,
        update: impl FnOnce(&mut Definition),
        secrets: Option<Secrets>,
    ) -> Result<()> {
        let mut d = self.terms.body.clone();
        d.actor = actor;
        d.revision += 1;
        update(&mut d);
        if let Some(keys) = &secrets {
            keys.bind(&mut d);
        }
        let definition = d.approve(&self.ops.network, Some(&self.terms))?;
        let signer = [&self.ops.network, &self.ops.mira, &self.ops.jo, &self.lee]
            .into_iter()
            .find(|s| s.id() == actor)
            .unwrap();
        self.call(
            signer,
            Action::Revise {
                definition: Box::new(definition.clone()),
                secrets: secrets.clone(),
            },
        )?;
        self.terms = definition;
        if let Some(keys) = secrets {
            self.keys = keys;
        }
        Ok(())
    }
}

fn post(reply: Option<Pin>) -> Result<Kind> {
    Ok(Kind::Post {
        work: Id::new()?,
        revision: 1,
        reply,
    })
}

#[when("Mira retries a photographed post after losing its acceptance and Jo replies")]
fn exchange(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    let photo = vec![73u8; FRAME_BYTES + 17];
    let mut delivery = t.prepare(
        &t.ops.mira,
        1,
        post(None)?,
        "The ditch overflowed",
        Some(&photo),
    )?;
    let file = w.temp.0.join("pending");
    let result = delivery.send(&t.ops.authority, &t.ops.mira, |job| {
        ensure!(job.accepted.is_none(), "lost reply");
        store::save(
            &if job.accepted.is_some() {
                file.with_extension("accepted")
            } else {
                file.clone()
            },
            job,
        )
    });
    assert_eq!(result.unwrap_err().to_string(), "lost reply");
    let mut retry: Delivery = store::load(&file)?;
    let parent = retry.send(&t.ops.authority, &t.ops.mira, |job| {
        store::save(
            &if job.accepted.is_some() {
                file.with_extension("accepted")
            } else {
                file.clone()
            },
            job,
        )
    })?;
    assert!(!retry.announced && retry.accepted.is_some());
    assert_eq!(retry.accepted, delivery.accepted);
    t.picture = Some(parent);
    let mut reply = t.prepare(&t.ops.jo, 1, post(Some(parent))?, "Dig uphill", None)?;
    reply.send(&t.ops.authority, &t.ops.jo, |_| Ok(()))?;
    Ok(())
}

#[then("Lee sees the reply before its parent and both readers agree after refresh")]
fn arriving(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    let mut jo = Source::new(t.terms.body.channel, t.lee.id(), t.ops.jo.id());
    jo.refresh(&t.ops.authority, &t.lee)?;
    assert!(channels::merge(&t.terms, std::slice::from_ref(&jo), true)?[0].missing_parent);
    assert_eq!(t.lee_source.refresh(&t.ops.authority, &t.lee)?, 1);
    let a = channels::merge(&t.terms, &[jo.clone(), t.lee_source.clone()], true)?;
    assert_eq!(a[0].pin, t.picture.unwrap());
    assert!(!a[1].missing_parent);
    let mut other = vec![];
    for author in [t.ops.mira.id(), t.ops.jo.id()] {
        let mut source = Source::new(t.terms.body.channel, t.ops.jo.id(), author);
        source.refresh(&t.ops.authority, &t.ops.jo)?;
        other.push(source);
    }
    let b = channels::merge(&t.terms, &other, true)?;
    assert!(a.iter().map(|e| e.pin).eq(b.iter().map(|e| e.pin)));
    let Reply::Opened { key, .. } = t.call(&t.ops.jo, Action::Open { key: None })? else {
        anyhow::bail!("no key")
    };
    t.saved = channels::attachment(&t.ops.authority, &t.ops.jo, &b[0], &key)?;
    assert_eq!(t.saved, vec![73; FRAME_BYTES + 17]);
    assert_eq!(b[1].event.open(&key)?, "Dig uphill");
    Ok(())
}

#[when("a moderator hides the picture and Mira withdraws the original")]
fn withdraw(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    let pin = t.picture.unwrap();
    assert!(
        t.revise(t.ops.jo.id(), |d| d.administrator = d.actor, None)
            .is_err()
    );
    t.revise(t.ops.jo.id(), |d| d.hidden.push(pin), None)?;
    let source = std::slice::from_ref(&t.lee_source);
    assert_eq!(
        channels::merge(&t.terms, source, true)?[0].visibility,
        Visibility::Hidden
    );
    assert_eq!(
        channels::merge(&t.terms, source, false)?[0].visibility,
        Visibility::Visible
    );
    t.call(
        &t.lee,
        Action::Part {
            event: pin,
            offset: 0,
        },
    )?;
    t.prepare(&t.ops.mira, 2, Kind::Withdraw(pin), "Photo withdrawn", None)?
        .send(&t.ops.authority, &t.ops.mira, |_| Ok(()))?;
    Ok(())
}

#[then("Lee catches up without fetching the picture and Jo keeps his saved copy")]
fn caught_up(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    let action = Action::Follow {
        author: t.ops.mira.id(),
        after: t.lee_source.cursor()?,
    };
    let Reply::Changed(Some(last)) = t.call(&t.lee, action)? else {
        anyhow::bail!("missing withdrawal")
    };
    assert_eq!(t.lee_source.refresh(&t.ops.authority, &t.lee)?, 1);
    let view = channels::merge(&t.terms, std::slice::from_ref(&t.lee_source), false)?;
    assert_eq!(view[0].visibility, Visibility::Withdrawn(last));
    assert_eq!(view[1].pin, last);
    assert_eq!(last.author, t.ops.mira.id());
    assert_eq!(t.saved, vec![73; FRAME_BYTES + 17]);
    Ok(())
}

#[then("neither an old pin nor an interrupted range read can retrieve the original")]
fn unavailable(w: &mut World) -> Result<()> {
    let t = w.workshop.as_ref().unwrap();
    for offset in [0, FRAME_BYTES as u64] {
        let result = t.call(
            &t.lee,
            Action::Part {
                event: t.picture.unwrap(),
                offset,
            },
        );
        assert_eq!(result.err().unwrap().to_string(), "attachment withdrawn");
    }
    Ok(())
}

#[when("the workshop freezes publication and removes Jo before rotating both secrets")]
fn freeze(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    t.call(&t.ops.jo, Action::Open { key: None })?;
    t.call(&t.ops.jo, Action::Observe)?;
    let mut queued = t.prepare(&t.ops.mira, 1, post(None)?, "Rain again", Some(b"field"))?;
    t.revise(t.ops.mira.id(), |d| d.status = Status::Rotating, None)?;
    change(&t.ops, &t.editors, 5, group::Action::Remove(t.ops.jo.id()))?;
    assert!(t.call(&t.ops.mira, Action::Open { key: None }).is_err());
    assert!(
        queued
            .send(&t.ops.authority, &t.ops.mira, |_| Ok(()))
            .is_err()
    );
    t.queued = Some(queued);
    Ok(())
}

#[then("Jo loses both secrets and an old queued post needs fresh terms")]
fn rotate(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    let previous = t.keys.clone();
    t.revise(
        t.ops.mira.id(),
        |d| d.status = Status::Active,
        Some(Secrets::fresh()?),
    )?;
    assert!(previous.topic != t.keys.topic && previous.key != t.keys.key);
    for action in [
        Action::Open { key: None },
        Action::Observe,
        Action::Open {
            key: Some(Address::of(&previous.key)),
        },
    ] {
        assert!(t.call(&t.ops.jo, action).is_err());
    }
    let mut stale = t.queued.take().unwrap();
    assert!(
        stale
            .send(&t.ops.authority, &t.ops.mira, |_| Ok(()))
            .is_err()
    );
    let mut current = t.prepare(&t.ops.mira, 1, post(None)?, "Rain again", Some(b"field"))?;
    t.picture = Some(current.send(&t.ops.authority, &t.ops.mira, |_| Ok(()))?);
    assert_eq!(t.lee_source.refresh(&t.ops.authority, &t.lee)?, 1);
    assert!(
        Event::decode(&current.pending.record)?
            .open(&previous.key)
            .is_err()
    );
    assert_eq!(
        Event::decode(&current.pending.record)?.open(&t.keys.key)?,
        "Rain again"
    );
    Ok(())
}

#[then("a replacement instructor moderates the same channel until retirement")]
fn replace(w: &mut World) -> Result<()> {
    let t = w.workshop.as_mut().unwrap();
    let channel = t.terms.body.channel;
    let lee = t.lee.id();
    let pin = t.picture.unwrap();
    t.revise(
        t.ops.network.id(),
        |d| {
            d.administrator = lee;
            d.moderators.clear()
        },
        None,
    )?;
    assert!(
        t.revise(t.ops.mira.id(), |d| d.hidden.push(pin), None)
            .is_err()
    );
    t.revise(lee, |d| d.hidden.push(pin), None)?;
    assert_eq!(t.terms.body.channel, channel);
    let mut queued = t.prepare(&t.ops.mira, 2, post(None)?, "Another week", None)?;
    t.revise(lee, |d| d.status = Status::Retired, None)?;
    assert!(
        queued
            .send(&t.ops.authority, &t.ops.mira, |_| Ok(()))
            .is_err()
    );
    assert!(t.lee_source.refresh(&t.ops.authority, &t.lee).is_err());
    assert!(t.lee_source.gap);
    assert!(t.revise(lee, |d| d.status = Status::Active, None).is_err());
    Ok(())
}
