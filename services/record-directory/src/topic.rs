//! Private topic streams never enter public search, replication or tracker paths.
use super::{CAPACITY, Full, retained};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Wallet};
use protocol::directory::{
    PAGE, Record,
    topic::{Access, MAX_ACTORS, Mode, Page, Read, Reply, Request, WINDOW},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    path::Path,
};
use store::{Aggregate, Stream};

#[derive(Serialize, Deserialize)]
enum Event {
    Access(Box<Signed<Access>>),
    Announced {
        at: u64,
        record: Box<Signed<Record>>,
        tip: Address,
    },
}

#[derive(Default, Serialize, Deserialize)]
struct State {
    #[serde(with = "store::pairs")]
    rights: BTreeMap<Id, Signed<Access>>,
    #[serde(with = "store::pairs")]
    sources: BTreeMap<Id, Signed<Record>>,
    /// The position immediately before the oldest retained notice.
    before: Option<Address>,
    recent: VecDeque<(Address, Signed<Record>)>,
}

impl Aggregate for State {
    type Event = Event;
    const PROJECT: bool = true;

    fn encode(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec(self)?)
    }

    fn restore(bytes: &[u8]) -> Result<Self> {
        Ok(serde_json::from_slice(bytes)?)
    }

    fn apply(&mut self, event: &Event) {
        match event {
            Event::Access(access) => {
                self.rights.insert(access.body.actor, *access.clone());
            }
            Event::Announced { at, record, tip } => {
                self.sources.retain(|_, old| retained(&old.body, *at));
                self.sources.insert(record.body.publisher, *record.clone());
                self.recent.push_back((*tip, *record.clone()));
                if self.recent.len() > WINDOW {
                    self.before = self.recent.pop_front().map(|entry| entry.0);
                }
            }
        }
    }
}

impl State {
    fn tip(&self) -> Option<Address> {
        self.recent.back().map(|entry| entry.0)
    }

    fn set_access(&self, access: Box<Signed<Access>>, now: u64) -> Result<(Option<Event>, Reply)> {
        let a = &access.body;
        let reply = Reply::Applied(access.reference()?);
        let previous = self.rights.get(&a.actor);
        if previous == Some(&access) {
            return Ok((None, reply));
        }
        ensure!(
            previous.is_some() || self.rights.len() < MAX_ACTORS,
            "topic access list full"
        );
        ensure!(
            a.revision.checked_sub(1) == Some(previous.map_or(0, |p| p.body.revision))
                && (a.through == 0 || now <= a.through),
            "stale or expired topic access"
        );
        Ok((Some(Event::Access(access)), reply))
    }

    fn access(&self, actor: Id, now: u64) -> Result<&Signed<Access>> {
        self.rights
            .get(&actor)
            .filter(|a| now <= a.body.through)
            .context("topic access denied")
    }

    fn announce(&self, record: Box<Signed<Record>>, now: u64) -> Result<(Option<Event>, Reply)> {
        let b = &record.body;
        ensure!(
            self.access(b.publisher, now)?.body.announce,
            "announcement denied"
        );
        let digest = record.reference()?;
        let reply = Reply::Applied(digest);
        if let Some(prior) = self.sources.get(&b.publisher) {
            if prior == record.as_ref() {
                return Ok((None, reply));
            }
            ensure!(
                b.revision > prior.body.revision && b.issued >= prior.body.issued,
                "stale topic announcement"
            );
        } else {
            ensure!(
                self.sources
                    .values()
                    .filter(|r| retained(&r.body, now))
                    .count()
                    < CAPACITY,
                Full
            );
        }
        ensure!(now < b.expires, "expired topic announcement");
        let tip = Address::of(&serde_json::to_vec(&(
            "directory/topic-tip/1",
            self.tip(),
            digest,
        ))?);
        Ok((
            Some(Event::Announced {
                at: now,
                record,
                tip,
            }),
            reply,
        ))
    }

    fn read(&self, observer: Credential, read: Read, now: u64) -> Result<Page> {
        let rights = self.access(observer.id, now)?;
        ensure!(rights.body.observe, "topic observation denied");
        let grant = rights.reference()?;
        let cursor = |tip: Option<Address>| -> Result<Address> {
            Ok(Address::of(&serde_json::to_vec(&(
                "directory/topic-cursor/1",
                observer,
                grant,
                tip,
            ))?))
        };
        let mut page = Page {
            request: read.reference()?,
            observer,
            cursor: None,
            more: false,
            records: vec![],
        };
        match read.mode {
            Mode::Lookup(after) => {
                let head = cursor(self.tip())?;
                if after.is_some_and(|(_, through)| through != head) {
                    return Ok(page);
                }
                let mut live = self.sources.values().filter(|r| {
                    after.is_none_or(|(id, _)| id < r.body.publisher) && r.body.live(now)
                });
                page.records = live.by_ref().take(PAGE).cloned().collect();
                page.more = live.next().is_some();
                page.cursor = Some(head);
            }
            Mode::Watch(after) => {
                let mut position = self.before;
                for i in 0..=self.recent.len() {
                    if cursor(position)? == after {
                        let end = (i + PAGE).min(self.recent.len());
                        if self
                            .recent
                            .range(i..end)
                            .any(|(_, r)| now >= r.body.expires)
                        {
                            return Ok(page);
                        }
                        page.cursor = Some(after);
                        for (tip, record) in self.recent.range(i..end) {
                            page.records.push(record.clone());
                            page.cursor = Some(cursor(Some(*tip))?);
                        }
                        page.more = end < self.recent.len();
                        break;
                    }
                    position = self.recent.get(i).map(|e| e.0);
                }
            }
        }
        Ok(page)
    }
}

pub(super) fn handle(
    home: &Path,
    network: Credential,
    provider: &Wallet,
    actor: Credential,
    request: Request,
    recognize: impl FnOnce(Id) -> Result<Credential>,
    now: impl Fn() -> Result<u64>,
) -> Result<Reply> {
    let topic = match &request {
        Request::SetTopicAccess(a) => a.body.topic,
        Request::Announce(t, _) => *t,
        Request::TopicReadV1(read) => read.topic,
    };
    ensure!(topic.network == network, "wrong topic network");
    let path = home
        .join(provider.credential().storage_key().to_string())
        .join("topics")
        .join(topic.key()?.to_string());
    if !matches!(request, Request::SetTopicAccess(_)) {
        ensure!(path.is_dir(), "topic access denied");
    }
    let stream = Stream::<State>::new(path);
    match request {
        Request::SetTopicAccess(access) => {
            Access::verify(&access, network, provider.credential(), actor)?;
            if access.body.announce || access.body.observe {
                ensure!(
                    recognize(access.body.actor)?.id == access.body.actor,
                    "unknown topic actor"
                );
            }
            stream.decide(|state, _| state.set_access(access, now()?))
        }
        Request::Announce(_, record) => {
            topic.verify_record(&record, actor, now()?)?;
            stream.decide(|state, _| state.announce(record, now()?))
        }
        Request::TopicReadV1(read) => {
            let page = stream.state()?.read(actor, read, now()?)?;
            Ok(Reply::Observed(Box::new(provider.sign(page)?)))
        }
    }
}

#[cfg(test)]
mod tests;
