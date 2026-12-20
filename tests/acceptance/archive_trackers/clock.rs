//! Run the node's tracker cycle at every scheduled second, including the
//! uneventful seconds between assertions. Each tracker owns its own journal.
use super::*;
use ::archive::Market;
use anyhow::Context;
use std::cell::{Cell, RefCell};
use std::path::Path;
use tn_node::{Distribution, Publisher, TrackerIo};
use trust_network::{
    Authority, Signed,
    directory::{Busy, Overloaded, Record},
};

struct Tracker {
    wallet: Wallet,
    directory: records::Directory,
    busy: Cell<bool>,
    offset: Cell<i64>,
    probes: RefCell<Vec<u64>>,
    submissions: RefCell<Vec<Signed<Record>>>,
}

impl Tracker {
    fn calls(&self) -> usize {
        self.probes.borrow().len() + self.submissions.borrow().len()
    }

    fn at(&self, second: u64) -> u64 {
        second.checked_add_signed(self.offset.get()).unwrap()
    }

    fn lookup(&self, key: Address, second: u64) -> Result<Option<Signed<Record>>> {
        let page = self.directory.lookup(key, None, self.at(second))?;
        ensure!(
            page.records.len() <= 1 && page.next.is_none(),
            "unexpected seller"
        );
        Ok(page.records.into_iter().next())
    }
}

struct Lab<'a> {
    publisher: Publisher<'a>,
    distribution: Distribution,
    second: u64,
    primary: Tracker,
    near: Tracker,
    far: Tracker,
    lose_reply: Cell<bool>,
}

impl TrackerIo for Lab<'_> {
    fn now(&self) -> Result<u64> {
        Ok(self.second)
    }

    fn health(&self, destination: Id) -> Result<()> {
        let tracker = self.tracker(destination)?;
        tracker.probes.borrow_mut().push(self.second);
        self.admit(tracker)
    }

    fn submit(&self, destination: Id, record: &Signed<Record>) -> Result<()> {
        let tracker = self.tracker(destination)?;
        tracker.submissions.borrow_mut().push(record.clone());
        self.admit(tracker)?;
        let digest = tracker.directory.apply(
            self.publisher.owner.credential(),
            record,
            tracker.at(self.second),
        )?;
        assert_eq!(digest, record.reference()?);
        if self.lose_reply.replace(false) {
            return Err(std::io::Error::from(std::io::ErrorKind::TimedOut).into());
        }
        Ok(())
    }
}

impl<'a> Lab<'a> {
    fn new(
        home: &'a Path,
        owner: &'a Wallet,
        network: &'a Authority,
        cascade: bool,
    ) -> Result<Self> {
        let tracker = |name: &str| -> Result<Tracker> {
            // Stable IDs fix routing order and renewal jitter. Each run signs with new keys.
            let wallet = Wallet::for_id(Id::for_obligation(Address::of(name.as_bytes())))?;
            Ok(Tracker {
                wallet,
                directory: records::Directory::at(&home.join(name), network.issuer.id),
                busy: Cell::new(false),
                offset: Cell::new(0),
                probes: RefCell::default(),
                submissions: RefCell::default(),
            })
        };
        let primary = tracker("primary")?;
        let near = tracker("near")?;
        let far = tracker("second")?;
        let fallbacks = if cascade {
            vec![far.wallet.id().to_string(), near.wallet.id().to_string()]
        } else {
            Vec::new()
        };
        let policy = home.join("policy.json");
        store::save(
            &policy,
            &json!({
                "upstreams": [], "group_width":32, "ttl":3600, "max_block_bytes":4096, "concurrency":4,
                "trackers":[{"primary":primary.wallet.id().to_string(), "publish":true,
                    "lease":12, "fallbacks":fallbacks}]
            }),
        )?;
        let distribution = Distribution::load(home, &policy, owner.id())?;
        let market = Market::at(home, owner, 4096);
        market.acquired_for(
            Address::of(b"index"),
            b"index",
            200,
            100,
            None,
            primary.wallet.id(),
        )?;
        Ok(Self {
            publisher: Publisher {
                home,
                owner,
                network,
                market,
            },
            distribution,
            second: 99,
            primary,
            near,
            far,
            lose_reply: Cell::new(false),
        })
    }

    fn tracker(&self, id: Id) -> Result<&Tracker> {
        [&self.primary, &self.near, &self.far]
            .into_iter()
            .find(|t| t.wallet.id() == id)
            .context("unexpected destination")
    }

    fn admit(&self, tracker: &Tracker) -> Result<()> {
        if tracker.busy.get() {
            let network = self.publisher.network.issuer.id;
            let issued = tracker.at(self.second);
            let notice = tracker.wallet.sign(Busy {
                network,
                key: None,
                issued,
                retry: issued + 4,
            })?;
            Busy::check(
                &notice,
                tracker.wallet.credential(),
                network,
                None,
                self.second,
            )?;
            return Err(Overloaded(notice).into());
        }
        Ok(())
    }

    fn advance_to(&mut self, until: u64) -> Result<()> {
        ensure!(until >= self.second, "backwards scheduler");
        while self.second < until {
            self.second += 1;
            self.publisher.tracked_with(&self.distribution, self, Err)?;
        }
        Ok(())
    }

    fn index(&self) -> Address {
        tracker_key(
            self.primary.wallet.id(),
            archive::availability_key(Address::of(b"index")),
        )
    }

    fn revisions(&self, tracker: &Tracker, group: Address) -> Result<[u64; 2]> {
        let index = tracker.lookup(self.index(), self.second)?;
        let coverage = tracker.lookup(group, self.second)?;
        if let Some(r) = &index {
            let offer: archive::Availability =
                serde_json::from_slice(r.body.value.as_ref().unwrap())?;
            assert_eq!(offer.provider, self.publisher.owner.id());
            assert_eq!(offer.hash, Address::of(b"index"));
        }
        if let Some(r) = &coverage {
            let mask: archive::Coverage = serde_json::from_slice(r.body.value.as_ref().unwrap())?;
            assert!(mask.includes(0));
        }
        Ok([index, coverage].map(|record| record.map_or(0, |r| r.body.revision)))
    }
}

fn actors(home: &Path) -> Result<(Wallet, Authority)> {
    let owner = Wallet::for_id(Id::for_obligation(Address::of(b"supplier")))?;
    let network = Authority::local(Wallet::new()?.credential(), &home.join("offline"))?;
    Ok((owner, network))
}

#[then(
    expr = "the supplier recovers through the {word} first and lets both fallback leases expire"
)]
fn cascade(w: &mut World, tier: String) -> Result<()> {
    let home = &w.temp.0;
    let (owner, network) = actors(home)?;
    let mut lab = Lab::new(home, &owner, &network, true)?;
    let primary = lab.primary.wallet.id();
    let hash = Address::of(b"payload");
    let group = Group::new(32, &[hash])?;
    let key = tracker_key(primary, group.id);
    lab.publisher.market.acquired_for(
        hash,
        b"payload",
        200,
        100,
        Some(market::Description::Group(group)),
        primary,
    )?;

    lab.advance_to(100)?;
    assert_eq!(lab.revisions(&lab.primary, key)?, [1, 1]);
    lab.primary.busy.set(true);
    lab.near.busy.set(true);
    lab.advance_to(106)?;
    assert_eq!(lab.primary.calls(), 2);
    assert_eq!(lab.near.calls() + lab.far.calls(), 0);
    // With these IDs the two renewals are due one second apart. The first
    // busy reply suppresses both keys, including calls to the nearer fallback.
    lab.advance_to(107)?;
    assert_eq!(lab.revisions(&lab.far, key)?, [2, 0]);
    lab.advance_to(108)?;
    let mirror = lab.revisions(&lab.far, key)?;
    assert_eq!(mirror, [2, 2]);
    assert_eq!((lab.primary.calls(), lab.near.calls()), (3, 1));
    assert_eq!(lab.revisions(&lab.primary, key)?, [1, 1]);

    let fallback = tier == "fallback";
    ensure!(fallback || tier == "primary", "unknown recovery order");
    lab.primary.busy.set(fallback);
    lab.near.busy.set(!fallback);
    lab.advance_to(113)?;
    assert_eq!(lab.revisions(&lab.primary, key)?, [0, 0]);
    assert!(lab.primary.probes.borrow().is_empty());
    lab.advance_to(114)?;
    let first = if fallback { &lab.near } else { &lab.primary };
    assert_eq!(lab.revisions(first, key)?, [3, 0]);
    // The index renews every seven seconds and the group every eight.
    // Their gap grows after each renewal.
    lab.advance_to(116)?;
    let first = if fallback { &lab.near } else { &lab.primary };
    let fresh = lab.revisions(first, key)?;
    assert_eq!(fresh, [3, 3]);
    assert!(renewal::renewed(fresh, mirror));
    assert_eq!(*lab.primary.probes.borrow(), [114]);
    lab.primary.busy.set(false);
    lab.near.busy.set(false);
    if fallback {
        assert_eq!(*lab.near.probes.borrow(), [114]);
        lab.advance_to(124)?;
        assert_eq!(*lab.primary.probes.borrow(), [114, 121]);
        assert!(renewal::renewed(lab.revisions(&lab.primary, key)?, fresh));
    } else {
        assert!(lab.near.probes.borrow().is_empty());
    }
    let quiet = (lab.near.calls(), lab.far.calls());
    lab.advance_to(lab.second + 13)?;
    assert_eq!(quiet, (lab.near.calls(), lab.far.calls()));
    assert_eq!(lab.revisions(&lab.near, key)?, [0, 0]);
    assert_eq!(lab.revisions(&lab.far, key)?, [0, 0]);
    assert!(renewal::renewed(lab.revisions(&lab.primary, key)?, fresh));
    assert_eq!(
        lab.publisher.market.local_block(hash, lab.second)?,
        b"payload"
    );
    Ok(())
}

#[then("the restarted supplier retries the exact signed listing and stops after acknowledgment")]
fn restart(w: &mut World) -> Result<()> {
    let home = &w.temp.0;
    let (owner, network) = actors(home)?;
    let mut lab = Lab::new(home, &owner, &network, false)?;
    lab.lose_reply.set(true);
    lab.advance_to(100)?;
    let first = lab.primary.lookup(lab.index(), 100)?.unwrap();
    assert_eq!(first.body.issued, 100);
    assert_eq!(first.body.expires, 112);
    lab.distribution = Distribution::load(home, &home.join("policy.json"), owner.id())?;
    lab.publisher.market = Market::at(home, &owner, 4096);
    lab.advance_to(106)?;
    assert_eq!(*lab.primary.submissions.borrow(), [first.clone(), first]);
    assert!(lab.primary.lookup(lab.index(), 111)?.is_some());
    assert!(lab.primary.lookup(lab.index(), 112)?.is_none());
    Ok(())
}

#[then("the tracker rejects a future issue and accepts the same bytes when its clock catches up")]
fn skew(w: &mut World) -> Result<()> {
    let home = &w.temp.0;
    let (owner, network) = actors(home)?;
    let mut lab = Lab::new(home, &owner, &network, false)?;
    lab.primary.offset.set(-1);
    let error = lab.advance_to(100).unwrap_err();
    assert_eq!(error.root_cause().to_string(), "invalid directory record");
    assert!(lab.primary.lookup(lab.index(), 100)?.is_none());
    lab.advance_to(101)?;
    let accepted = lab.primary.lookup(lab.index(), 101)?.unwrap();
    let sent = lab.primary.submissions.borrow();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0], accepted);
    assert_eq!(sent[1], accepted);
    // Stop publishing and compare both tracker views at supplier second 111.
    assert!(lab.primary.lookup(lab.index(), 111)?.is_some());
    lab.primary.offset.set(1);
    assert!(lab.primary.lookup(lab.index(), 111)?.is_none());
    Ok(())
}

#[then("the supplier waits through the signed cooldown and probes once at its deadline")]
fn cooldown(w: &mut World) -> Result<()> {
    let home = &w.temp.0;
    let (owner, network) = actors(home)?;
    let mut lab = Lab::new(home, &owner, &network, false)?;
    lab.primary.busy.set(true);
    lab.advance_to(100)?;
    lab.primary.busy.set(false);
    lab.advance_to(103)?;
    assert_eq!(lab.primary.calls(), 1);
    assert!(lab.primary.lookup(lab.index(), 103)?.is_none());
    lab.advance_to(104)?;
    assert_eq!(*lab.primary.probes.borrow(), [104]);
    let accepted = lab.primary.lookup(lab.index(), 104)?.unwrap();
    assert_eq!(
        *lab.primary.submissions.borrow(),
        [accepted.clone(), accepted]
    );
    lab.advance_to(106)?;
    assert_eq!(lab.primary.calls(), 3);
    Ok(())
}
