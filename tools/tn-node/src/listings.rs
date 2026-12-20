//! A publisher commits a signed revision before submitting it. A lost reply
//! leaves the exact record pending at just the unconfirmed destinations.
use crate::breaker::{Live, TrackerIo};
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
    Tracked(Id, Address),
}

impl Subject {
    fn key(self) -> Address {
        match self {
            Self::Hash(h) => market::availability_key(h),
            Self::Group(id) | Self::Tracked(_, id) => id,
        }
    }

    fn lifetime(self) -> u64 {
        match self {
            Self::Hash(_) => MAX_TTL,
            Self::Group(_) | Self::Tracked(..) => 60,
        }
    }
}

impl Publisher<'_> {
    fn stream(&self, subject: Subject) -> Stream<Listings> {
        let (dir, address) = match subject {
            Subject::Hash(hash) => ("listings", hash),
            Subject::Group(id) => ("group-listings", id),
            Subject::Tracked(primary, key) => {
                return Stream::new(
                    self.home
                        .join("tracking")
                        .join(primary.to_string())
                        .join(key.to_string()),
                );
            }
        };
        Stream::new(self.home.join(dir).join(address.to_string()))
    }

    fn send(&self, subject: Subject, directory: Id, record: &Signed<Record>) -> Result<()> {
        transport::with_timeout(Duration::from_secs(5), || -> Result<()> {
            let peer = self.network.locate(directory, DIRECTORY)?.credential;
            let mut client = self.network.directory(self.owner, peer)?;
            if record.body.value.is_some() {
                client.publish(record)?;
            } else {
                client.withdraw(record)?;
            }
            Ok(())
        })?;
        self.confirm(subject, directory, record.body.revision)
    }

    fn confirm(&self, subject: Subject, directory: Id, revision: u64) -> Result<()> {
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
        issued: u64,
    ) -> Result<Signed<Record>> {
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
        let signed = self.issue(
            Subject::Hash(hash),
            targets,
            value,
            expires,
            false,
            types::now()?,
        )?;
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
                Subject::Group(_) | Subject::Tracked(..) => None,
            };
            let now = types::now()?;
            let state = stream.state()?;
            let (value, until) = match subject {
                Subject::Hash(hash) => match self.market.publication(hash, now) {
                    Ok((ad, until)) => (Some(serde_json::to_vec(&ad)?), until),
                    Err(_) => (None, None),
                },
                Subject::Tracked(..) => unreachable!(),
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
                    let signed =
                        self.issue(subject, &renew, value, expires, true, types::now()?)?;
                    pending.retain(|(id, _)| !renew.contains(id));
                    pending.extend(renew.into_iter().map(|id| (id, signed.clone())));
                }
            }
            if !remove.is_empty() {
                let signed =
                    self.issue(subject, &remove, None, now + MAX_TTL, true, types::now()?)?;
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

use crate::{discovery, distribution::Distribution};
use protocol::directory::tracker_key;

type Inventory = BTreeMap<Address, (Vec<u8>, u64)>;

impl Publisher<'_> {
    fn inventory(&self, primary: Id, route: &discovery::Context, now: u64) -> Result<Inventory> {
        let mut wanted = route.hashes.clone();
        for segment in &route.segments {
            wanted.extend(&segment.hashes);
        }
        for group in &route.groups {
            wanted.extend(&group.hashes);
        }
        let mut stock = self.market.tracked_stock(primary, &wanted, now)?;
        for group in &route.groups {
            stock.groups.insert(group.id, group.clone());
        }
        let mut inventory = BTreeMap::new();
        if route.merkle {
            for (root, (offer, end)) in self.market.tracked_manifests(primary, &route.roots, now)? {
                let key = tracker_key(primary, market::merkle_key(root));
                inventory.insert(key, (serde_json::to_vec(&offer)?, end));
            }
        }
        let mut pinned = BTreeSet::new();
        for segment in &route.segments {
            let id = segment.reference()?;
            pinned.insert(id);
            stock.segments.insert(id, segment.clone());
        }
        let mut streams = BTreeMap::new();
        for (&id, segment) in &stock.segments {
            let key = market::resource_key(segment.root);
            let entry =
                streams
                    .entry(key)
                    .or_insert((segment.layout, BTreeMap::new(), u64::MAX, true));
            if entry.0 != segment.layout {
                entry.3 = false;
                continue;
            }
            for (i, &hash) in segment.hashes.iter().enumerate() {
                if (stock.membership.get(&hash) == Some(&id)
                    || pinned.contains(&id) && stock.retained.contains(&hash))
                    && let Some(&deadline) = stock.live.get(&hash)
                {
                    let position = segment.first + i as u64;
                    if entry
                        .1
                        .insert(position, hash)
                        .is_some_and(|old| old != hash)
                    {
                        entry.3 = false;
                    }
                    entry.2 = entry.2.min(deadline);
                }
            }
        }
        for (key, (layout, positions, end, consistent)) in streams {
            if consistent
                && let Some(mask) =
                    market::ResourceMask::new(layout, stock.offer, positions.into_keys())?
            {
                inventory.insert(tracker_key(primary, key), (serde_json::to_vec(&mask)?, end));
            }
        }
        for (&key, group) in &stock.groups {
            let mut end = u64::MAX;
            let mut any = false;
            let mask = market::Coverage::new(group, stock.offer, |hash| {
                if (stock.membership.get(&hash) == Some(&key)
                    || stock.retained.contains(&hash) && route.groups.iter().any(|g| g.id == key))
                    && let Some(&deadline) = stock.live.get(&hash)
                {
                    any = true;
                    end = end.min(deadline);
                    return true;
                }
                false
            });
            if any {
                inventory.insert(
                    tracker_key(primary, key),
                    (serde_json::to_vec(&mask?)?, end),
                );
            }
        }
        for (hash, end) in stock.live {
            if !(route.hashes.contains(&hash) && stock.retained.contains(&hash))
                && (stock.membership.contains_key(&hash) || wanted.contains(&hash))
            {
                continue;
            }
            let listing = market::Availability {
                hash,
                provider: self.owner.id(),
                offer: stock.offer,
            };
            inventory.insert(
                tracker_key(primary, market::availability_key(hash)),
                (serde_json::to_vec(&listing)?, end),
            );
        }
        Ok(inventory)
    }

    pub fn tracked(&self, distribution: &Distribution) -> Result<()> {
        self.tracked_with(
            distribution,
            &Live {
                network: self.network,
                owner: self.owner,
            },
            |error| {
                eprintln!("{error:#}");
                Ok(())
            },
        )
    }

    /// One publication cycle. The operator logs per-key failures and continues.
    pub fn tracked_with(
        &self,
        distribution: &Distribution,
        io: &impl TrackerIo,
        mut on_error: impl FnMut(anyhow::Error) -> Result<()>,
    ) -> Result<()> {
        for (&primary, route) in &distribution.trackers {
            let mut inventory = if route.publish {
                self.inventory(primary, route, io.now()?)?
            } else {
                Inventory::new()
            };
            let mut keys = self.previous(&format!("tracking/{primary}"))?;
            keys.extend(inventory.keys().copied());
            for key in keys {
                if let Err(error) = self.announce(
                    primary,
                    key,
                    route,
                    inventory.remove(&key),
                    &distribution.discovery.breakers,
                    io,
                ) {
                    on_error(error.context(format!("tracker {primary} listing {key}")))?;
                }
            }
        }
        Ok(())
    }

    fn announce(
        &self,
        primary: Id,
        key: Address,
        route: &discovery::Context,
        entry: Option<(Vec<u8>, u64)>,
        breakers: &crate::breaker::Breakers,
        io: &impl TrackerIo,
    ) -> Result<()> {
        let subject = Subject::Tracked(primary, key);
        let send = |target, record: &Signed<Record>| {
            io.submit(target, record)?;
            self.confirm(subject, target, record.body.revision)
        };
        let stream = self.stream(subject);
        let state = stream.state()?;
        let now = io.now()?;
        let current = entry.filter(|(_, end)| *end > now);
        let mut remove = Vec::new();
        let mut pending = Vec::new();
        let destinations = route.order(primary, key);
        for (&target, listing) in &state.latest {
            let r = &listing.record.body;
            if r.expires <= now {
                continue;
            }
            if let Some(value) = &r.value {
                // A superseded mask can still be visible at an earlier tier.
                if !destinations.contains(&target)
                    || current
                        .as_ref()
                        .is_none_or(|(v, end)| v != value || *end < r.expires)
                {
                    remove.push(target);
                }
            } else if !listing.applied {
                pending.push((target, listing.record.clone()));
            }
        }
        let refresh = |value: Vec<u8>, until: u64| -> Result<()> {
            let expires = until.min(now + route.lease);
            // Spread simultaneous suppliers of the same hot key as well
            // as the different keys of one supplier.
            let salt = records::routing::node(self.owner.id());
            let jitter = u64::from(key.as_bytes()[0] ^ salt.as_bytes()[0]) % (1 + route.lease / 8);
            // Renew only the most recent successful route. An uncertain commit
            // has its own destination and must be retried with identical bytes.
            let mut retry = None;
            for &dest in &destinations {
                if let Some(l) = state.latest.get(&dest) {
                    let r = &l.record.body;
                    if !remove.contains(&dest)
                        && r.value.as_ref() == Some(&value)
                        && r.expires > now
                        && r.expires <= until
                    {
                        if l.applied
                            && (r.expires == expires || r.expires > now + route.lease / 3 + jitter)
                        {
                            return Ok(());
                        }
                        if !l.applied
                            && r.revision == state.revision
                            && remove.is_empty()
                            && !state.latest.values().any(|other| {
                                other.applied && other.record.body.revision == r.revision
                            })
                            && r.expires > now + 1
                        {
                            retry = Some(l.record.clone());
                        }
                    }
                }
            }
            let mut signed = retry;
            for target in destinations {
                let accepted = breakers.attempt_with(io, self.owner, target, Some(key), || {
                    let record = if let Some(record) = &signed {
                        // Record the uncertainty before any bytes leave the process.
                        stream.decide(|s, _| {
                            ensure!(s.revision == record.body.revision, "concurrent publication");
                            let known = s.latest.get(&target).is_some_and(|l| l.record == *record);
                            Ok((
                                (!known).then(|| Update::Issued {
                                    record: Box::new(record.clone()),
                                    targets: vec![target],
                                    automatic: true,
                                }),
                                (),
                            ))
                        })?;
                        record
                    } else {
                        signed.insert(self.issue(
                            subject,
                            &[target],
                            Some(value.clone()),
                            expires,
                            true,
                            io.now()?,
                        )?)
                    };
                    // A superseding revision on this route needs no preceding
                    // withdrawal. Keep the signed revision even on a lost reply.
                    remove.retain(|&id| id != target);
                    pending.retain(|(id, _)| *id != target);
                    send(target, record)
                })?;
                if accepted.is_some() {
                    break;
                }
            }
            Ok(())
        };
        let result = current.map_or(Ok(()), |(value, until)| refresh(value, until));
        // Retire changed values that a previous destination might still
        // serve, including those for which we received no acknowledgment.
        if !remove.is_empty() {
            let withdrawal = self.issue(subject, &remove, None, now + 60, true, io.now()?)?;
            pending.extend(remove.iter().map(|&id| (id, withdrawal.clone())));
        }
        for (target, withdrawal) in pending {
            let _ = breakers.attempt_with(io, self.owner, target, Some(key), || {
                send(target, &withdrawal)
            });
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::breaker::Breakers;
    use std::io::ErrorKind;

    struct Delivery<F>(std::cell::RefCell<F>);

    fn delivery(f: impl FnMut(Id, &Signed<Record>) -> Result<()>) -> impl TrackerIo {
        Delivery(std::cell::RefCell::new(f))
    }

    impl<F: FnMut(Id, &Signed<Record>) -> Result<()>> TrackerIo for Delivery<F> {
        fn now(&self) -> Result<u64> {
            types::now()
        }
        fn health(&self, _: Id) -> Result<()> {
            anyhow::bail!("unexpected health probe")
        }
        fn submit(&self, dest: Id, record: &Signed<Record>) -> Result<()> {
            self.0.borrow_mut()(dest, record)
        }
    }

    #[test]
    fn uncertain_commit_replays_then_eviction_withdraws_both_copies() -> Result<()> {
        let home = std::env::temp_dir().join(format!("supplier-{}", Id::new()?));
        let owner = Wallet::new()?;
        let network = Authority::local(Wallet::new()?.credential(), &home.join("offline"))?;
        let a = Id::new()?;
        let d = Id::new()?;
        let route = discovery::Context {
            lookup: false,
            publish: true,
            hashes: BTreeSet::new(),
            merkle: false,
            roots: BTreeSet::new(),
            groups: vec![],
            segments: vec![],
            fallbacks: vec![d],
            lease: 60,
        };
        let open = || Publisher {
            home: &home,
            network: &network,
            owner: &owner,
            market: archive::Market::at(&home, &owner, 4096),
        };
        let now = types::now()?;
        let hash = Address::of(b"root");
        let key = tracker_key(a, market::availability_key(hash));

        open()
            .market
            .acquired_for(hash, b"root", now + 600, now, None, a)?;
        let directory =
            |id: Id| records::Directory::at(&home.join(id.to_string()), network.issuer.id);
        let entry = open().inventory(a, &route, now)?.remove(&key).unwrap();
        let mut attempts = 0;
        open().announce(
            a,
            key,
            &route,
            Some(entry.clone()),
            &Breakers::default(),
            &delivery(|dest, record| {
                directory(dest).apply(owner.credential(), record, types::now()?)?;
                attempts += 1;
                Err(std::io::Error::from(ErrorKind::TimedOut).into())
            }),
        )?;
        assert_eq!(attempts, 2);
        let original = directory(a)
            .lookup(key, None, types::now()?)?
            .records
            .remove(0);
        let reopened = open();
        let mut destinations = vec![];
        let mut deliver = |dest, record: &Signed<Record>| {
            destinations.push(dest);
            directory(dest).apply(owner.credential(), record, types::now()?)?;
            if record.body.value.is_some() {
                assert_eq!(*record, original);
            }
            Ok(())
        };
        reopened.announce(
            a,
            key,
            &route,
            Some(entry.clone()),
            &Breakers::default(),
            &delivery(&mut deliver),
        )?;
        reopened.announce(
            a,
            key,
            &route,
            Some(entry),
            &Breakers::default(),
            &delivery(&mut deliver),
        )?;
        reopened.market.evict(hash, now)?;
        assert!(reopened.inventory(a, &route, now)?.is_empty());
        reopened.announce(
            a,
            key,
            &route,
            None,
            &Breakers::default(),
            &delivery(deliver),
        )?;
        assert_eq!(destinations.len(), 3);
        assert_eq!(destinations[0], a);
        for id in [a, d] {
            assert!(
                directory(id)
                    .lookup(key, None, types::now()?)?
                    .records
                    .is_empty()
            );
            assert!(
                directory(id)
                    .apply(owner.credential(), &original, types::now()?)
                    .is_err()
            );
        }
        fs::remove_dir_all(home)?;
        Ok(())
    }

    #[test]
    fn scoped_root_replays_then_downgrades_every_live_copy() -> Result<()> {
        let home = std::env::temp_dir().join(format!("root-listing-{}", Id::new()?));
        let network = Authority::local(Wallet::new()?.credential(), &home.join("offline"))?;
        let primaries = [Id::new()?, Id::new()?];
        let bytes = [0x5a; 4096];
        let leaf = Address::of(&bytes);
        let node = [
            b"TNM1\0\0\x01\0".as_slice(),
            &1u32.to_be_bytes(),
            leaf.as_bytes(),
        ]
        .concat();
        let root = Address::of(&node);
        let directory =
            |id: Id| records::Directory::at(&home.join(id.to_string()), network.issuer.id);
        for (i, primary) in primaries.into_iter().enumerate() {
            let owner = Wallet::new()?;
            let mirror = Id::new()?;
            let route = discovery::Context {
                lookup: true,
                publish: true,
                hashes: BTreeSet::new(),
                merkle: true,
                roots: BTreeSet::new(),
                groups: vec![],
                segments: vec![],
                fallbacks: vec![mirror],
                lease: 60,
            };
            let open = || Publisher {
                home: &home,
                network: &network,
                owner: &owner,
                market: archive::Market::at(&home, &owner, 8192),
            };
            let now = types::now()?;
            for (hash, data) in [(root, node.as_slice()), (leaf, bytes.as_slice())] {
                open()
                    .market
                    .acquired_manifest(hash, data, now + 600, now, primary, root)?;
            }
            let key = tracker_key(primary, market::merkle_key(root));

            let entry = |expected| -> Result<_> {
                let mut offers = open().inventory(primary, &route, now)?;
                assert_eq!(offers.len(), 1);
                let value = offers.remove(&key).unwrap();
                let market::RootOffer::MerkleV1(mask) = serde_json::from_slice(&value.0)?;
                assert!(mask.all_nodes);
                assert_eq!(mask.complete[0], expected);
                assert_eq!(mask.complete, mask.presence);
                assert!(open().inventory(primaries[1 - i], &route, now)?.is_empty());
                assert!(open().market.automatic_candidates(now)?.is_empty());
                Ok(Some(value))
            };
            let mut lost = vec![];
            open().announce(
                primary,
                key,
                &route,
                entry(1)?,
                &Breakers::default(),
                &delivery(|dest, record| {
                    directory(dest).apply(owner.credential(), record, now)?;
                    lost.push(record.clone());
                    Err(std::io::Error::from(ErrorKind::TimedOut).into())
                }),
            )?;
            assert_eq!(lost.len(), 2);
            assert_eq!(lost[0], lost[1]);
            let restarted = open();
            let mut sent = vec![];
            let mut deliver = |dest, record: &Signed<Record>| {
                directory(dest).apply(owner.credential(), record, types::now()?)?;
                sent.push((dest, record.clone()));
                Ok(())
            };
            restarted.announce(
                primary,
                key,
                &route,
                entry(1)?,
                &Breakers::default(),
                &delivery(&mut deliver),
            )?;
            restarted.market.evict(leaf, now)?;
            restarted.announce(
                primary,
                key,
                &route,
                entry(0)?,
                &Breakers::default(),
                &delivery(&mut deliver),
            )?;
            let live =
                |id| -> Result<_> { Ok(directory(id).lookup(key, None, types::now()?)?.records) };
            assert!(live(mirror)?.is_empty());
            assert_eq!(live(primary)?.len(), 1);
            restarted.market.evict(root, now)?;
            assert!(restarted.inventory(primary, &route, now)?.is_empty());
            restarted.announce(
                primary,
                key,
                &route,
                None,
                &Breakers::default(),
                &delivery(deliver),
            )?;
            assert_eq!(sent.len(), 4);
            assert_eq!(sent[0], (primary, lost[0].clone()));
            assert!(live(primary)?.is_empty());
            for dest in [primary, mirror] {
                assert!(
                    directory(dest)
                        .apply(owner.credential(), &lost[0], types::now()?)
                        .is_err()
                );
            }
        }
        fs::remove_dir_all(home)?;
        Ok(())
    }

    #[test]
    fn a_refusal_never_widens_publication() -> Result<()> {
        let home = std::env::temp_dir().join(format!("supplier-{}", Id::new()?));
        let owner = Wallet::new()?;
        let network = Authority::local(Wallet::new()?.credential(), &home.join("offline"))?;
        let a = Id::new()?;
        let route = discovery::Context {
            lookup: false,
            publish: true,
            hashes: BTreeSet::new(),
            merkle: false,
            roots: BTreeSet::new(),
            groups: vec![],
            segments: vec![],
            fallbacks: vec![Id::new()?],
            lease: 60,
        };
        let p = Publisher {
            home: &home,
            network: &network,
            owner: &owner,
            market: archive::Market::at(&home, &owner, 4096),
        };
        let mut destinations = vec![];
        let result = p.announce(
            a,
            Address::of(b"record"),
            &route,
            Some((vec![1], types::now()? + 600)),
            &Breakers::default(),
            &delivery(|dest, _| {
                destinations.push(dest);
                Err(transport::Refusal::new("denied".into()).into())
            }),
        );
        assert!(result.is_err());
        assert_eq!(destinations, [a]);
        fs::remove_dir_all(home)?;
        Ok(())
    }

    #[test]
    fn linked_masks_follow_verified_positions_across_restart_and_corruption() -> Result<()> {
        let home = std::env::temp_dir().join(format!("mask-{}", Id::new()?));
        let owner = Wallet::new()?;
        let network = Authority::local(Wallet::new()?.credential(), &home.join("offline"))?;
        let primary = Id::new()?;
        let route = discovery::Context {
            lookup: false,
            publish: true,
            hashes: BTreeSet::new(),
            merkle: false,
            roots: BTreeSet::new(),
            groups: vec![],
            segments: vec![],
            fallbacks: vec![],
            lease: 60,
        };
        let open = || Publisher {
            home: &home,
            network: &network,
            owner: &owner,
            market: archive::Market::at(&home, &owner, 4096),
        };
        let now = types::now()?;
        let data: Vec<_> = (0..64u8).map(|i| [i]).collect();
        let layout = market::Layout {
            blocks: 64,
            width: 32,
            double: true,
        };
        let segment = market::Segment {
            root: Address::of(b"index"),
            layout,
            first: 0,
            hashes: data.iter().map(|b| Address::of(b)).collect(),
        };
        let key = tracker_key(primary, market::resource_key(segment.root));
        let install = |i: usize| {
            open().market.acquired_for(
                segment.hashes[i],
                &data[i],
                now + 60 + i as u64,
                now,
                Some(market::Description::Resource(segment.clone())),
                primary,
            )
        };
        let mask = || -> Result<_> {
            let (bytes, end) = open()
                .inventory(primary, &route, now)?
                .remove(&key)
                .context("missing mask")?;
            Ok((serde_json::from_slice::<market::ResourceMask>(&bytes)?, end))
        };
        install(0)?;
        assert_eq!(mask()?.0.status(0)?, (true, false));
        install(1)?;
        assert_eq!(mask()?.0.status(0)?, (true, true));
        assert_eq!(mask()?.1, now + 60);
        assert!(open().inventory(Id::new()?, &route, now)?.is_empty());
        assert!(open().market.automatic_candidates(now)?.is_empty());
        open().market.evict(segment.hashes[0], now)?;
        assert_eq!(mask()?.0.status(0)?, (true, false));
        assert_eq!(mask()?.1, now + 61);
        fs::write(
            home.join(owner.id().to_string())
                .join("market/blocks")
                .join(segment.hashes[1].to_string()),
            b"corrupt",
        )?;
        assert!(open().inventory(primary, &route, now)?.is_empty());
        fs::remove_dir_all(home)?;
        Ok(())
    }
}
