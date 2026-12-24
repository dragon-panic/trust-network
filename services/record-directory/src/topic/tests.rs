use super::*;
use protocol::directory::topic::Topic;
use std::{cell::Cell, collections::BTreeSet, path::PathBuf};

// Fixed disposable credentials and per-run challenges make payload sizes
// reproducible. Transport and fresh IRS admission traffic are separate.
fn recognized(id: Id) -> Result<Credential> {
    let index = u8::from_str_radix(&id.to_string()[..2], 16)?;
    let actor = wallet(index)?;
    ensure!(actor.id() == id, "unknown fixture actor");
    Ok(actor.credential())
}

fn wallet(n: u8) -> Result<Wallet> {
    Wallet::from_json(&serde_json::to_vec(&serde_json::json!({
        "id": vec![n;16], "seed": vec![n;32]
    }))?)
}

#[derive(Default, Debug)]
struct Traffic {
    count: usize,
    bytes: usize,
}

struct Lab {
    home: PathBuf,
    owner: Wallet,
    provider: Wallet,
    observer: Wallet,
    topic: Topic,
    channel: Address,
    clock: Cell<u64>,
    challenge: Cell<u128>,
}

impl Lab {
    fn new() -> Result<Self> {
        Ok(Self {
            home: std::env::temp_dir().join(format!("topic-{}", Id::new()?)),
            owner: wallet(1)?,
            provider: wallet(2)?,
            observer: wallet(3)?,
            topic: Topic {
                network: wallet(4)?.credential(),
                owner: wallet(1)?.id(),
                name: Address::of(b"opaque"),
            },
            channel: Address::of(b"water"),
            clock: Cell::new(100),
            challenge: Cell::new(0),
        })
    }

    fn call(&self, actor: &Wallet, request: Request, traffic: &mut Traffic) -> Result<Reply> {
        traffic.bytes += serde_json::to_vec(&request)?.len();
        traffic.count += 1;
        let reply = handle(
            &self.home,
            self.topic.network,
            &self.provider,
            actor.credential(),
            request,
            recognized,
            || Ok(self.clock.get()),
        );
        traffic.bytes += serde_json::to_vec(&reply.as_ref().map_err(|e| e.to_string()))?.len();
        reply
    }

    fn grant(&self, actor: &Wallet, revision: u64, announce: bool, observe: bool) -> Result<Reply> {
        let grant = self.owner.sign(Access {
            topic: self.topic,
            provider: self.provider.credential(),
            actor: actor.id(),
            revision,
            announce,
            observe,
            through: if announce || observe { 200_000 } else { 0 },
        })?;
        self.call(
            &self.owner,
            Request::SetTopicAccess(Box::new(grant)),
            &mut Traffic::default(),
        )
    }

    fn post(&self, actor: &Wallet, revision: u64, traffic: &mut Traffic) -> Result<Reply> {
        self.mark(
            actor,
            revision,
            Address::of(&revision.to_be_bytes()),
            traffic,
        )
    }

    fn mark(
        &self,
        actor: &Wallet,
        revision: u64,
        marker: Address,
        traffic: &mut Traffic,
    ) -> Result<Reply> {
        let record = actor.sign(self.topic.record(
            actor.id(),
            self.channel,
            Some(marker),
            revision,
            self.clock.get(),
            self.clock.get() + 86400,
        )?)?;
        self.call(
            actor,
            Request::Announce(self.topic, Box::new(record)),
            traffic,
        )
    }

    fn read(&self, actor: &Wallet, mode: Mode, traffic: &mut Traffic) -> Result<Page> {
        self.challenge.set(self.challenge.get() + 1);
        let read = Read {
            topic: self.topic,
            challenge: Id::from_bytes(self.challenge.get().to_be_bytes()),
            mode,
        };
        let Reply::Observed(page) = self.call(actor, Request::TopicReadV1(read), traffic)? else {
            anyhow::bail!("expected observation")
        };
        read.verify(
            &page,
            self.provider.credential(),
            actor.credential(),
            self.channel,
            self.clock.get(),
            recognized,
        )?;
        Ok(page.body)
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

#[test]
fn private_rights_survive_restart_and_unread_expiry_is_a_gap() -> Result<()> {
    let t = Lab::new()?;
    let author = wallet(5)?;
    let mut log = Traffic::default();
    t.grant(&author, 1, true, false)?;
    t.grant(&t.observer, 1, false, true)?;
    let read = |m| t.read(&t.observer, m, &mut Traffic::default());
    let first = read(Mode::Lookup(None))?.cursor.unwrap();
    assert!(t.read(&author, Mode::Lookup(None), &mut log).is_err());
    assert!(t.read(&t.owner, Mode::Lookup(None), &mut log).is_err());
    assert!(t.post(&t.observer, 1, &mut log).is_err());
    t.post(&author, 1, &mut log)?;
    t.post(&author, 1, &mut log)?;
    let seen = read(Mode::Watch(first))?;
    assert_eq!(seen.records.len(), 1);
    assert!(read(Mode::Watch(seen.cursor.unwrap()))?.records.is_empty());
    t.clock.set(86_500);
    assert!(read(Mode::Watch(first))?.cursor.is_none());
    assert!(read(Mode::Lookup(None))?.records.is_empty());
    t.post(&author, 2, &mut log)?;
    t.grant(&t.observer, 2, false, false)?;
    assert!(t.grant(&t.observer, 1, false, true).is_err());
    assert!(read(Mode::Watch(first)).is_err());
    t.grant(&t.observer, 3, false, true)?;
    assert!(read(Mode::Watch(seen.cursor.unwrap()))?.cursor.is_none());
    assert_eq!(read(Mode::Lookup(None))?.records[0].body.revision, 2);
    t.grant(&author, 2, false, false)?;
    assert!(t.post(&author, 2, &mut log).is_err());
    Ok(())
}

#[test]
fn abrupt_disconnect_can_overrun_the_watch_window() -> Result<()> {
    let t = Lab::new()?;
    let actor = wallet(6)?;
    let mut traffic = Traffic::default();
    t.grant(&actor, 1, true, true)?;
    let read = |m| t.read(&actor, m, &mut Traffic::default());
    let first = read(Mode::Lookup(None))?.cursor.unwrap();
    for n in 1..=WINDOW {
        t.post(&actor, n as u64, &mut traffic)?;
    }
    let page = read(Mode::Watch(first))?;
    assert!(page.more && page.records.len() == PAGE);
    t.post(&actor, WINDOW as u64 + 1, &mut traffic)?;
    assert!(read(Mode::Watch(first))?.cursor.is_none());
    assert!(read(Mode::Watch(page.cursor.unwrap()))?.cursor.is_some());
    assert_eq!(
        read(Mode::Lookup(None))?.records[0].body.revision,
        WINDOW as u64 + 1
    );
    Ok(())
}

#[test]
fn compare_periodic_personal_and_shared_observation() -> Result<()> {
    let t = Lab::new()?;
    let mut setup = Traffic::default();
    let ids = wallet(5)?;
    let audience = [wallet(6)?, wallet(7)?, wallet(8)?];
    let source = wallet(10)?;
    for n in 10..=10 + PAGE as u8 {
        let author = wallet(n)?;
        t.grant(&author, 1, true, false)?;
        t.post(&author, 1, &mut setup)?;
    }
    let lookup = |actor: &Wallet, traffic: &mut Traffic| -> Result<_> {
        let p = t.read(actor, Mode::Lookup(None), traffic)?;
        let second = t.read(actor, Mode::Lookup(p.continuation()?), traffic)?;
        assert!(!second.more && second.records.len() == 1);
        assert_eq!(p.cursor, second.cursor);
        Ok((p.cursor.unwrap(), p.records[0].body.revision))
    };
    let mut cursors = BTreeMap::new();
    for actor in audience.iter().chain([&ids]) {
        t.grant(actor, 1, false, true)?;
        let (cursor, revision) = lookup(actor, &mut setup)?;
        assert_eq!(revision, 1);
        cursors.insert(actor.id(), cursor);
    }
    let interrupted = t.read(&ids, Mode::Lookup(None), &mut setup)?;
    t.post(&source, 2, &mut setup)?;
    t.post(&source, 3, &mut setup)?;
    let stale = t.read(&ids, Mode::Lookup(interrupted.continuation()?), &mut setup)?;
    assert!(stale.cursor.is_none());
    let other = Mode::Watch(cursors[&audience[0].id()]);
    assert!(t.read(&ids, other, &mut setup)?.cursor.is_none());

    let mut periodic = Traffic::default();
    let mut personal = Traffic::default();
    let mut shared = Traffic::default();
    for reader in &audience {
        assert_eq!(lookup(reader, &mut periodic)?.1, 3);
    }
    for actor in audience.iter().chain([&ids]) {
        let log = if actor.id() == ids.id() {
            &mut shared
        } else {
            &mut personal
        };
        let page = t.read(actor, Mode::Watch(cursors[&actor.id()]), log)?;
        assert_eq!(page.records.len(), 2);
        assert_eq!(page.records[0].body.revision, 2);
        assert_eq!(page.records[1].body.revision, 3);
    }
    assert_eq!((periodic.count, personal.count, shared.count), (6, 3, 1));
    println!("periodic={periodic:?} personal={personal:?} shared={shared:?}");
    t.grant(&ids, 2, false, false)?;
    assert!(
        t.read(&ids, Mode::Watch(cursors[&ids.id()]), &mut setup)
            .is_err()
    );
    assert_eq!(t.read(&audience[0], other, &mut setup)?.records.len(), 2);
    Ok(())
}

#[test]
fn compare_source_and_provider_announcements() -> Result<()> {
    for count in [65, 12] {
        let t = Lab::new()?;
        let (mut publish, mut renew, mut lookup, mut watch, mut idle) = (
            Traffic::default(),
            Traffic::default(),
            Traffic::default(),
            Traffic::default(),
            Traffic::default(),
        );
        t.grant(&t.observer, 1, false, true)?;
        let mut writers = vec![];
        let mut refused = 0;
        let mut assigned = BTreeMap::new();
        // Identical simulated writer changes. A provider folds all of its
        // assigned source positions into one opaque marker.
        let marker = |ids: &[Id], revision: u64| -> Result<Address> {
            Ok(Address::of(&serde_json::to_vec(&(ids, revision))?))
        };
        for i in 0..count {
            let actor = wallet(i + if count == 65 { 10 } else { 100 })?;
            let sources: Vec<_> = (i..65)
                .step_by(usize::from(count))
                .map(|n| Id::from_bytes([n + 10; 16]))
                .collect();
            assigned.insert(actor.id(), sources);
            t.grant(&actor, 1, true, false)?;
            match t.mark(&actor, 1, marker(&assigned[&actor.id()], 1)?, &mut publish) {
                Ok(Reply::Applied(_)) => writers.push(actor),
                Err(e) if e.is::<Full>() => refused += 1,
                _ => anyhow::bail!("unexpected announcement result"),
            }
        }
        let mut continuation = None;
        let mut known = BTreeSet::new();
        let cursor = loop {
            let page = t.read(&t.observer, Mode::Lookup(continuation), &mut lookup)?;
            known.extend(page.records.iter().map(|r| r.body.publisher));
            continuation = page.continuation()?;
            if continuation.is_none() {
                break page.cursor.unwrap();
            }
        };
        assert_eq!(known.len(), writers.len());
        t.clock.set(86_490);
        for actor in &writers {
            t.mark(actor, 2, marker(&assigned[&actor.id()], 2)?, &mut renew)?;
        }
        let mut covered = BTreeSet::new();
        let mut changed = BTreeSet::new();
        let mut after = cursor;
        loop {
            let p = t.read(&t.observer, Mode::Watch(after), &mut watch)?;
            assert!(p.records.iter().all(|r| r.body.revision == 2));
            for r in &p.records {
                let sources = &assigned[&r.body.publisher];
                assert_eq!(
                    t.topic.marker(t.channel, &r.body)?,
                    Some(marker(sources, 2)?)
                );
                covered.extend(sources.iter().copied());
                changed.insert(r.body.publisher);
            }
            after = p.cursor.unwrap();
            if !p.more {
                break;
            }
        }
        assert_eq!(known, changed);
        let p = t.read(&t.observer, Mode::Watch(after), &mut idle)?;
        assert_eq!(p.cursor, Some(after));
        assert!(p.records.is_empty());
        assert_eq!(refused, usize::from(count == 65));
        assert_eq!(65 - covered.len(), refused);
        println!(
            "publishers={count} refused={refused} missed={} publish={publish:?} lookup={lookup:?} renew={renew:?} watch={watch:?} idle={idle:?}",
            65 - covered.len()
        );
    }
    Ok(())
}
