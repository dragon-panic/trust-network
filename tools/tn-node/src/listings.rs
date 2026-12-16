//! A publisher commits a signed revision before submitting it. A lost reply
//! leaves the exact record pending at just the unconfirmed destinations.
use anyhow::{Context, Result, ensure};
use client::{
    Authority,
    directory::{MAX_TTL, Record},
};
use crypto::{Address, Id, Signed, Wallet};
use protocol::profiles::{ARCHIVE, DIRECTORY};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    time::Duration,
};
use store::{Aggregate, Stream};

#[derive(Serialize, Deserialize)]
enum Update {
    Issued {
        record: Box<Signed<Record>>,
        targets: Vec<Id>,
        automatic: bool,
    },
    Applied {
        target: Id,
        revision: u64,
    },
}

#[derive(Default)]
struct Listings {
    revision: u64,
    latest: BTreeMap<Id, Listing>,
}
struct Listing {
    record: Signed<Record>,
    automatic: bool,
    applied: bool,
}

impl Aggregate for Listings {
    type Event = Update;
    fn apply(&mut self, update: &Update) {
        match update {
            Update::Issued {
                record,
                targets,
                automatic,
            } => {
                self.revision = record.body.revision;
                for &target in targets {
                    self.latest.insert(
                        target,
                        Listing {
                            record: record.as_ref().clone(),
                            automatic: *automatic,
                            applied: false,
                        },
                    );
                }
            }
            Update::Applied { target, revision } => {
                if let Some(entry) = self.latest.get_mut(target)
                    && entry.record.body.revision == *revision
                {
                    entry.applied = true;
                }
            }
        }
    }
}

pub struct Publisher<'a> {
    pub home: &'a Path,
    pub network: &'a Authority,
    pub owner: &'a Wallet,
    pub market: archive::Market<'a>,
}

#[derive(Clone, Copy)]
enum Subject {
    Hash(Address),
    Group(Address),
}

impl Subject {
    fn key(self) -> Address {
        match self {
            Self::Hash(h) => market::availability_key(h),
            Self::Group(id) => id,
        }
    }

    fn lifetime(self) -> u64 {
        match self {
            Self::Hash(_) => MAX_TTL,
            Self::Group(_) => 60,
        }
    }
}

impl Publisher<'_> {
    fn stream(&self, subject: Subject) -> Stream<Listings> {
        let (dir, address) = match subject {
            Subject::Hash(hash) => ("listings", hash),
            Subject::Group(id) => ("group-listings", id),
        };
        Stream::new(self.home.join(dir).join(address.to_string()))
    }

    fn send(&self, subject: Subject, directory: Id, record: &Signed<Record>) -> Result<()> {
        transport::pipe::with_timeout(Duration::from_secs(5), || -> Result<()> {
            let peer = self.network.locate(directory, DIRECTORY)?.credential;
            let mut client = self.network.directory(self.owner, peer)?;
            if record.body.value.is_some() {
                client.publish(record)?;
            } else {
                client.withdraw(record)?;
            }
            Ok(())
        })?;
        let revision = record.body.revision;
        self.stream(subject).decide(|s, _| {
            let current = s
                .latest
                .get(&directory)
                .is_some_and(|l| !l.applied && l.record.body.revision == revision);
            Ok((
                current.then_some(Update::Applied {
                    target: directory,
                    revision,
                }),
                (),
            ))
        })
    }

    fn issue(
        &self,
        subject: Subject,
        targets: &[Id],
        value: Option<Vec<u8>>,
        expires: u64,
        automatic: bool,
    ) -> Result<Signed<Record>> {
        let issued = types::now()?;
        ensure!(
            expires > issued && expires - issued <= MAX_TTL,
            "invalid listing expiry"
        );
        let key = subject.key();
        self.stream(subject).decide(|state, _| {
            let record = self.owner.sign(Record {
                network: self.network.issuer.id,
                key,
                publisher: self.owner.id(),
                id: Id::for_obligation(key),
                revision: state
                    .revision
                    .checked_add(1)
                    .context("revision exhausted")?,
                issued,
                expires,
                value,
            })?;
            Ok((
                Some(Update::Issued {
                    record: Box::new(record.clone()),
                    targets: targets.to_owned(),
                    automatic,
                }),
                record,
            ))
        })
    }

    pub fn manual(&self, hash: Address, targets: &[Id], ttl: u64, withdraw: bool) -> Result<()> {
        ensure!(
            (1..=MAX_TTL).contains(&ttl),
            "invalid advertisement lifetime"
        );
        let now = types::now()?;
        let (value, expires) = if withdraw {
            (None, now + ttl)
        } else {
            ensure!(
                self.network.locate(self.owner.id(), ARCHIVE)?.credential
                    == self.owner.credential(),
                "unregistered supplier"
            );
            (
                Some(serde_json::to_vec(&self.market.listing(hash, now)?)?),
                (now + ttl).min(self.market.available_until(hash)?),
            )
        };
        let signed = self.issue(Subject::Hash(hash), targets, value, expires, false)?;
        let mut pending = vec![];
        for &id in targets {
            if let Err(e) = self.send(Subject::Hash(hash), id, &signed) {
                pending.push((id, e.to_string()));
            }
        }
        println!(
            "{}",
            serde_json::json!({"record":signed, "pending":pending})
        );
        ensure!(
            pending.is_empty(),
            "advertisement pending at {} directories",
            pending.len()
        );
        Ok(())
    }

    pub fn withdraw_all(&self, hash: Address) -> Result<()> {
        let targets = self
            .stream(Subject::Hash(hash))
            .state()?
            .latest
            .into_iter()
            .filter_map(|(id, l)| l.record.body.value.is_some().then_some(id))
            .collect::<Vec<_>>();
        if !targets.is_empty() {
            self.manual(hash, &targets, MAX_TTL, true)?;
        }
        Ok(())
    }

    // Recheck the holding under the same per-hash gate as explicit eviction.
    // Only signing and local reads run inside it. A concurrent withdrawal
    // supersedes any earlier publication still in flight.
    fn refresh(
        &self,
        subject: Subject,
        publish: &[Id],
        group: Option<(market::Coverage, u64)>,
    ) -> Result<()> {
        let stream = self.stream(subject);
        let mut pending = vec![];
        {
            let _gate = match subject {
                Subject::Hash(hash) => Some(crate::distribution::Fill::lock(self.home, hash)?),
                Subject::Group(_) => None,
            };
            let now = types::now()?;
            let state = stream.state()?;
            let (value, until) = match subject {
                Subject::Hash(hash) => match self.market.publication(hash, now) {
                    Ok((ad, until)) => (Some(serde_json::to_vec(&ad)?), until),
                    Err(_) => (None, None),
                },
                Subject::Group(_) => match group {
                    Some((coverage, end)) if end > now => {
                        (Some(serde_json::to_vec(&coverage)?), Some(end))
                    }
                    _ => (None, None),
                },
            };
            let mut remove = Vec::new();
            let mut renew = Vec::new();
            for (&id, l) in &state.latest {
                let r = &l.record.body;
                if r.value.is_some()
                    && (value.is_none()
                        || (l.automatic && (until.is_none() || !publish.contains(&id))))
                {
                    remove.push(id);
                } else if !l.applied && r.expires > now {
                    pending.push((id, l.record.clone()));
                }
            }
            if let Some(end) = until {
                let expires = end.min(now + subject.lifetime());
                for &id in publish {
                    if state.latest.get(&id).is_none_or(|l| {
                        let r = &l.record.body;
                        r.value != value
                            || r.expires > end
                            || (r.expires < expires && r.expires <= now + subject.lifetime() / 4)
                    }) {
                        renew.push(id);
                    }
                }
                if !renew.is_empty() {
                    let signed = self.issue(subject, &renew, value, expires, true)?;
                    pending.retain(|(id, _)| !renew.contains(id));
                    pending.extend(renew.into_iter().map(|id| (id, signed.clone())));
                }
            }
            if !remove.is_empty() {
                let signed = self.issue(subject, &remove, None, now + MAX_TTL, true)?;
                pending.extend(remove.into_iter().map(|id| (id, signed.clone())));
            }
        }
        for (target, record) in pending {
            // Missing acknowledgments survive both an outage and a restart.
            let _ = self.send(subject, target, &record);
        }
        Ok(())
    }

    fn previous(&self, dir: &str) -> Result<BTreeSet<Address>> {
        let mut keys = BTreeSet::new();
        let path = self.home.join(dir);
        if path.try_exists()? {
            for row in fs::read_dir(path)? {
                keys.insert(row?.file_name().to_str().context("invalid hash")?.parse()?);
            }
        }
        Ok(keys)
    }

    pub fn sweep(&self, publish: &[Id], width: Option<u8>) -> Result<()> {
        let now = types::now()?;
        self.market.reclaim(now)?;
        let mut hashes = self.previous("listings")?;
        let mut groups = self.previous("group-listings")?;
        let mut inventory = BTreeMap::new();
        if !publish.is_empty() {
            hashes.extend(self.market.automatic_candidates(now)?);
            if let Some(width) = width {
                inventory = self.market.group_inventory(width, now)?;
                groups.extend(inventory.keys().copied());
            }
        }
        for id in groups {
            if let Err(err) = self.refresh(Subject::Group(id), publish, inventory.remove(&id)) {
                eprintln!("Archive group listing {id}: {err:#}");
            }
        }
        for hash in hashes {
            if let Err(err) = self.refresh(Subject::Hash(hash), publish, None) {
                eprintln!("Archive listing {hash}: {err:#}");
            }
        }
        Ok(())
    }
}
