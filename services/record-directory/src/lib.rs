//! Provider-owned directory/1 storage. Each key has one ordered event stream.
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed};
use protocol::directory::{Cursor, PAGE, Page, Record};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use store::{Aggregate, Stream};

mod breaker;
mod mirror;
pub mod routing;
mod topic;
pub use routing::Provider;

const CAPACITY: usize = 64;
#[derive(Debug)]
pub struct Full;
impl std::fmt::Display for Full {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("directory key full")
    }
}
impl std::error::Error for Full {}
type Values = BTreeMap<Cursor, Signed<Record>>;

#[derive(Default)]
struct State(Values);
impl Aggregate for State {
    type Event = (u64, Signed<Record>);
    fn apply(&mut self, (at, value): &Self::Event) {
        self.0.retain(|_, old| retained(&old.body, *at));
        self.0.insert(value.body.cursor(), value.clone());
    }
}

fn retained(record: &Record, now: u64) -> bool {
    record.issued.saturating_add(protocol::directory::MAX_TTL) > now
}

pub struct Directory {
    root: PathBuf,
    network: Id,
}

impl Directory {
    pub fn at(home: &Path, network: Id) -> Self {
        Self {
            root: home.join("records").join(network.to_string()),
            network,
        }
    }
    fn stream(&self, key: Address) -> Stream<State> {
        Stream::new(self.root.join(key.to_string()))
    }
    pub fn apply(
        &self,
        publisher: Credential,
        record: &Signed<Record>,
        now: u64,
    ) -> Result<Address> {
        let value = &record.body;
        Record::verify(record, self.network, value.key, publisher, now)?;
        let digest = record.reference()?;
        self.stream(value.key).decide(|state, _| {
            if let Some(old) = state.0.get(&value.cursor()) {
                if old == record {
                    return Ok((None, digest));
                }
                ensure!(
                    value.revision > old.body.revision && value.issued >= old.body.issued,
                    "stale or conflicting directory revision"
                );
            } else {
                ensure!(
                    state.0.values().filter(|r| retained(&r.body, now)).count() < CAPACITY,
                    Full
                );
            }
            ensure!(value.expires > now, "expired directory record");
            Ok((Some((now, record.clone())), digest))
        })
    }

    fn snapshot(&self, key: Address) -> Result<Values> {
        Ok(self.stream(key).state()?.0)
    }

    pub fn lookup(&self, key: Address, after: Option<Cursor>, now: u64) -> Result<Page> {
        Ok(page(self.snapshot(key)?, key, after, now, true))
    }
}

fn page(values: Values, key: Address, after: Option<Cursor>, now: u64, complete: bool) -> Page {
    let mut iter = values.into_iter().filter(|(cursor, record)| {
        after.is_none_or(|last| last < *cursor) && record.body.live(now)
    });
    let records: Vec<_> = iter.by_ref().take(PAGE).map(|(_, record)| record).collect();
    let next = iter
        .next()
        .and_then(|_| records.last().map(|r| r.body.cursor()));
    Page {
        key,
        records,
        next,
        complete,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto::Wallet;
    use protocol::directory::{MAX_TTL, MAX_VALUE};
    use std::fs;

    struct Fixture(Directory, Wallet, Record);

    impl Fixture {
        fn new() -> Result<Self> {
            let network = Id::new()?;
            let publisher = Wallet::new()?;
            let record = Record {
                network,
                key: Address::of(b"k"),
                publisher: publisher.id(),
                id: Id::new()?,
                revision: 1,
                issued: 30,
                expires: 30 + MAX_TTL,
                value: Some(vec![255; MAX_VALUE]),
            };
            let home = std::env::temp_dir().join(format!("directory-{network}"));
            fs::create_dir(&home)?;
            Ok(Self(Directory::at(&home, network), publisher, record))
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.0.root.parent().unwrap().parent().unwrap());
        }
    }

    #[test]
    fn expiry_and_withdrawal_cannot_resurrect_a_longer_publication() -> Result<()> {
        let Fixture(dir, actor, r) = &Fixture::new()?;
        let first = actor.sign(r.clone())?;
        let submit = |s, at| dir.apply(actor.credential(), s, at);
        assert!(submit(&first, 29).is_err());
        assert_eq!(submit(&first, 30)?, submit(&first, 31)?);
        let conflicting = actor.sign(Record {
            value: Some(vec![]),
            ..r.clone()
        })?;
        assert!(submit(&conflicting, 31).is_err());
        let withdrawal = actor.sign(Record {
            value: None,
            revision: 2,
            issued: 31,
            expires: 32,
            ..r.clone()
        })?;
        assert_eq!(submit(&withdrawal, 31)?, submit(&withdrawal, 32)?);
        let reopen = Directory {
            root: dir.root.clone(),
            network: dir.network,
        };
        assert!(reopen.apply(actor.credential(), &first, 33).is_err());
        assert!(reopen.lookup(r.key, None, 33)?.records.is_empty());
        let restored = actor.sign(Record {
            revision: 3,
            issued: 34,
            expires: 35,
            ..r.clone()
        })?;
        submit(&restored, 34)?;
        assert_eq!(
            dir.lookup(r.key, None, 34)?.records,
            std::slice::from_ref(&restored)
        );
        assert!(dir.lookup(r.key, None, 35)?.records.is_empty());
        assert!(submit(&first, 35).is_err());
        Ok(())
    }

    #[test]
    fn only_a_recognized_publisher_can_submit_bounded_records() -> Result<()> {
        let Fixture(dir, actor, r) = &Fixture::new()?;
        let first = actor.sign(r.clone())?;
        let other = Wallet::for_id(actor.id())?;
        assert!(dir.apply(other.credential(), &first, 30).is_err());
        assert!(
            Record::verify(
                &first,
                r.network,
                Address::of(b"wrong"),
                actor.credential(),
                30
            )
            .is_err()
        );
        for bad in [
            Record {
                network: Id::new()?,
                ..r.clone()
            },
            Record {
                publisher: Id::new()?,
                ..r.clone()
            },
            Record {
                expires: r.issued,
                ..r.clone()
            },
            Record {
                expires: r.expires + 1,
                ..r.clone()
            },
            Record {
                revision: 0,
                ..r.clone()
            },
            Record {
                value: Some(vec![0; MAX_VALUE + 1]),
                ..r.clone()
            },
        ] {
            assert!(
                dir.apply(actor.credential(), &actor.sign(bad)?, 30)
                    .is_err()
            );
        }
        assert!(dir.apply(actor.credential(), &first, r.expires).is_err());
        assert!(dir.lookup(r.key, None, 30)?.records.is_empty());
        Ok(())
    }

    #[test]
    fn pages_partition_a_full_key_and_slots_retire_after_replay_window() -> Result<()> {
        let Fixture(dir, actor, r) = &Fixture::new()?;
        let mut expected = Values::new();
        for _ in 0..CAPACITY {
            let s = actor.sign(Record {
                id: Id::new()?,
                ..r.clone()
            })?;
            dir.apply(actor.credential(), &s, 30)?;
            expected.insert(s.body.cursor(), s);
        }
        assert!(
            dir.apply(actor.credential(), &actor.sign(r.clone())?, 30)
                .is_err()
        );
        let mut after = None;
        let mut records = vec![];
        loop {
            let page = dir.lookup(r.key, after, 30)?;
            assert!(page.complete && page.records.len() == PAGE);
            records.extend(page.records);
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        assert_eq!(records, expected.into_values().collect::<Vec<_>>());
        let last = actor.sign(Record {
            issued: r.expires,
            expires: r.expires + 1,
            ..r.clone()
        })?;
        dir.apply(actor.credential(), &last, r.expires)?;
        assert_eq!(dir.lookup(r.key, None, r.expires)?.records, [last]);
        Ok(())
    }
}
