use super::*;
use crate::{
    Wallet,
    activity::{Capture, Category, Direction, Outcome},
    authorization::{Grant, Permission, Rights},
    contributions::{Action, Terms},
    profiles,
    resources::{Collection, Exact, private},
};

const DAY: u64 = 86400;
const TUESDAY: u64 = 1_735_603_200; // 2024-12-31
const FRIDAY: u64 = TUESDAY + 3 * DAY;

struct Log<'a> {
    owner: &'a Wallet,
    ids: Wallet,
    network: Credential,
    route: Route,
    page: Page,
}

impl<'a> Log<'a> {
    fn new(owner: &'a Wallet) -> Result<Self> {
        let ids = Wallet::new()?;
        let network = Wallet::new()?.credential();
        let route = Route {
            network: network.id,
            collection: Collection::named(owner.id(), "activity"),
            provider: ids.credential(),
            assignment: 1,
        };
        Ok(Self {
            owner,
            ids,
            network,
            route,
            page: Page {
                request: Address::of(b""),
                head: 4,
                policy: Policy {
                    schema: private::SCHEMA.into(),
                    capacity: 64,
                    retry_seconds: 60,
                },
                policy_revision: 1,
                entries: vec![],
                epoch: None,
                summaries: vec![],
                preview: None,
                omitted: false,
            },
        })
    }

    fn approval(&self, producer: &Wallet) -> Result<Signed<Change>> {
        let grant = self.owner.sign(Grant {
            issuance: Id::new()?,
            network: self.network,
            subject: producer.id().into(),
            service: self.ids.id(),
            profile: profiles::CONTRIBUTIONS.into(),
            scope: self.route.collection.scope()?,
            rights: Rights::Direct(vec![Permission::Command("Append".into())]),
            through: FRIDAY + 31 * DAY,
        })?;
        self.owner.sign(Change {
            route: self.route,
            id: Id::new()?,
            action: Action::Grant {
                grant: Box::new(grant),
                terms: Terms {
                    stream: Id::new()?,
                    bytes: 256 * 1024,
                    per_minute: 64,
                },
            },
        })
    }

    fn record(&mut self, producer: &Wallet, snap: &Snapshot, now: u64) -> Result<Key<'static>> {
        let approval = self.approval(producer)?;
        let policy = &self.page.policy;
        let stream = Stream::new(
            self.route.pin(self.network)?,
            self.owner.credential(),
            producer.credential(),
            policy,
            &approval,
        )?;
        let key = &[7; 32];
        let mut signer = ContributionSigner::new(
            self.owner,
            self.route.pin(self.network)?,
            policy,
            &approval,
            producer.credential(),
            super::super::SCHEMA,
            key,
        )?;
        let mut out = Outbox::new(&stream, 1)?;
        out.enqueue(producer, snap)?;
        out.seal(now, &mut signer)?;
        self.append(out.attempt(now)?, now)?;
        Ok(Key::activity(&stream, key))
    }

    fn append(&mut self, batch: Signed<Batch>, accepted_at: u64) -> Result<()> {
        self.page.head += 1;
        let receipt = self.ids.sign(Receipt {
            batch: batch.reference()?,
        })?;
        self.page.entries.push(Entry {
            index: self.page.head,
            accepted_at,
            batch,
            receipt,
        });
        Ok(())
    }

    fn replace(&mut self, summary: Summary, batch: Signed<Batch>, now: u64) -> Result<()> {
        let digest = batch.reference()?;
        self.append(batch, now)?;
        self.page.head += 1;
        self.page
            .entries
            .retain(|e| e.index > summary.range.through);
        self.page.epoch = Some(digest);
        self.page.summaries = vec![(digest, summary)];
        Ok(())
    }

    fn read(&self) -> Result<History> {
        History::read(
            self.route.pin(self.network)?,
            self.owner.credential(),
            |request| self.reply(request, false),
        )
    }

    fn reply(&self, request: Request, change: bool) -> Result<Reply> {
        let mut page = self.page.clone();
        page.request = request.digest()?;
        let Request::History { after, limit, .. } = request else {
            unreachable!()
        };
        page.entries.retain(|e| e.index > after);
        page.entries.truncate(limit.into());
        if change && after > 0 {
            page.head += 1;
        }
        Ok(Reply::History(Box::new(self.ids.sign(page)?)))
    }

    fn save(&self, lost_reply: bool) -> Snapshot {
        let capture = Capture::new(Source::Desktop, 32);
        let trace = capture.action(
            Some(Guest::Notes),
            Operation::Save,
            Some(self.route.network),
            Some(self.owner.id()),
        );
        let item = Collection::named(self.owner.id(), "letters").item(Address::of(b"one"));
        let exact = Exact {
            item,
            revision: 1,
            schema: "note/1".into(),
            digest: Address::of(b"revision"),
        };
        for lost in [true, false] {
            if lost && !lost_reply {
                continue;
            }
            let a = trace.attempt(
                Operation::Submit,
                Recipient::Ids(self.ids.id()),
                Scope::item(item),
            );
            a.proposed(&exact);
            a.sent(Direction::Out, Category::Record);
            if lost {
                a.finish(Outcome::Unknown);
            } else {
                a.accepted(&exact);
            }
        }
        trace
            .attempt(
                Operation::Purchase,
                Recipient::SimulatedDesk(self.ids.id()),
                Scope::Order(Address::of(b"order")),
            )
            .charge(49);
        let mut s = capture.snapshot();
        s.started = Some(TUESDAY);
        for e in &mut s.events {
            e.time = TUESDAY + 123;
        }
        s
    }
}

#[test]
fn fixed_month_late_visit_replacement_and_provider_switch() -> Result<()> {
    let owner = Wallet::new()?;
    let mut log = Log::new(&owner)?;
    let laptop = Wallet::new()?;
    let phone = Wallet::new()?;
    let summary_writer = Wallet::new()?;
    let mut month = log.save(true);
    for i in 1..31 {
        let mut action = month.events[0].clone();
        action.sequence += month.events.len() as u64;
        action.action = action.sequence;
        action.time -= DAY * i;
        if i != 8 {
            month.events.push(action);
        }
    }
    month.started = Some(TUESDAY - 30 * DAY);
    month.gaps = 1;
    let key = log.record(&laptop, &month, TUESDAY + 500)?;
    let history = log.read()?;
    let approval = log.approval(&summary_writer)?;
    let secret = [3; 32];
    let summary_key = Key::summary(
        log.route.pin(log.network)?,
        log.owner.credential(),
        summary_writer.credential(),
        &log.page.policy,
        &approval,
        &secret,
    )?;
    let keys = [key, summary_key];
    let before = history.review(&keys, TUESDAY + 500)?;
    let t = before.day(TUESDAY);
    assert_eq!(t.coverage, Coverage::Detail);
    assert_eq!(
        t.totals,
        Totals {
            actions: 1,
            sent: 2,
            accepted: 1,
            simulated_credits: 49,
            unresolved: 0
        }
    );
    let compactor = || {
        ContributionSigner::new(
            &owner,
            approval.body.route.pin(log.network)?,
            &history.page.policy,
            &approval,
            summary_writer.credential(),
            SCHEMA,
            &secret,
        )
    };
    let mut signer = compactor()?;
    assert!(
        history
            .seal(&[], &summary_writer, &mut signer, 1, FRIDAY)
            .is_err()
    );
    assert!(history.seal(&keys, &phone, &mut signer, 1, FRIDAY).is_err());
    let (claim, batch) = history.seal(&keys, &summary_writer, &mut signer, 1, FRIDAY)?;
    let mut restored = compactor()?;
    restored.restore(&batch)?;
    assert_eq!(
        history
            .seal(&keys, &summary_writer, &mut restored, 1, FRIDAY)?
            .1,
        batch
    );
    let inner = String::from_utf8(restored.open(&batch)?.remove(0))?;
    for name in ["participant/activity/1", "Notes", "guest", "release"] {
        assert!(!inner.contains(name));
    }

    // The phone's Tuesday visit commits on Friday, after the cutoff and
    // before acceptance of the replacement. It reports the same charge.
    let visit = log.save(false);
    let late = log.record(&phone, &visit, FRIDAY)?;
    let [laptop_key, summary_key] = keys;
    let keys = [laptop_key, summary_key, late];
    let full = log.read()?.review(&keys, FRIDAY)?;
    log.replace(claim, batch, FRIDAY + 1)?;
    let mixed = log.read()?;
    let combined = mixed.review(&keys, FRIDAY + 2)?;
    let tue = combined.day(TUESDAY);
    assert_eq!(tue.coverage, Coverage::Mixed);
    assert_eq!(tue.totals, full.day(TUESDAY).totals);
    assert_eq!(
        (
            tue.totals.sent,
            tue.totals.accepted,
            tue.totals.simulated_credits
        ),
        (3, 1, 49)
    );
    assert!(
        tue.rows
            .iter()
            .any(|r| r.device == phone.id() && r.received == FRIDAY && r.totals.sent == 1)
    );
    let (claim, batch) = mixed.seal(&keys, &summary_writer, &mut restored, 2, FRIDAY + 3)?;
    log.replace(claim, batch, FRIDAY + 4)?;
    let mut invalid = log.page.summaries[0].1.clone();
    invalid.range.inputs = Address::of(b"substitution");
    let mut bad = log.read()?;
    bad.page.summaries[0].1 = invalid;
    assert!(bad.review(&keys, FRIDAY + 5).is_err());

    log.ids = Wallet::new()?;
    log.route.provider = log.ids.credential();
    log.route.assignment += 1;
    log.page.head += 1;
    assert!(combined.stale(log.route, log.page.head, log.page.epoch));
    let copy = log.read()?.refresh(&combined, &keys[1..2], FRIDAY + 5)?;
    assert!(history.refresh(&copy, &keys, FRIDAY + 6).is_err());
    assert_eq!(copy.age(FRIDAY + 10), Some(5));
    let saved = serde_json::to_vec(&copy)?;
    assert!(Copy::decode_for(&saved, phone.credential(), log.route).is_err());
    let offline = Copy::decode_for(&saved, owner.credential(), log.route)?;
    assert!(offline.events.is_empty());
    assert_eq!(offline.evidence[0].provider, history.route.provider);
    assert_eq!(offline.evidence[0].author, summary_writer.credential());
    for i in 0..31 {
        let day = TUESDAY - i * DAY;
        let review = offline.day(day);
        assert!(review.incomplete);
        assert_eq!(review.totals, full.day(day).totals);
        assert_eq!(
            review.coverage,
            if i == 8 {
                Coverage::Missing
            } else {
                Coverage::Totals
            }
        );
    }
    Ok(())
}

#[test]
fn refresh_refuses_mixed_pages_and_suppresses_retired_replays() -> Result<()> {
    let owner = Wallet::new()?;
    let mut log = Log::new(&owner)?;
    let writer = Wallet::new()?;
    let mut snapshot = log.save(true);
    snapshot.events.truncate(5);
    let mut keys = Vec::new();
    for _ in 0..5 {
        keys.push(log.record(&writer, &snapshot, TUESDAY)?);
    }
    assert!(
        History::read(log.route.pin(log.network)?, log.owner.credential(), |r| log
            .reply(r, true))
        .is_err()
    );
    let history = log.read()?;
    let day = history.review(&keys, FRIDAY)?.day(TUESDAY);
    assert_eq!(
        (day.totals.actions, day.totals.sent, day.totals.unresolved),
        (1, 1, 1)
    );
    let actor = Wallet::new()?;
    let approval = log.approval(&actor)?;
    let key = &[3; 32];
    let mut signer = ContributionSigner::new(
        log.owner,
        log.route.pin(log.network)?,
        &log.page.policy,
        &approval,
        actor.credential(),
        SCHEMA,
        key,
    )?;
    keys.push(Key::summary(
        log.route.pin(log.network)?,
        log.owner.credential(),
        actor.credential(),
        &log.page.policy,
        &approval,
        key,
    )?);
    let (summary, batch) = history.seal_through(&keys, &actor, &mut signer, 1, FRIDAY, 5)?;
    log.replace(summary, batch, FRIDAY)?;
    let copy = log.read()?.review(&keys, FRIDAY)?;
    assert!(copy.events.is_empty());
    let sent = day.rows.iter().find(|r| r.totals.sent == 1).unwrap();
    let selected = copy.select(TUESDAY, Some(sent.scope), Some(sent.recipient));
    assert_eq!(selected.totals.unresolved, 1);
    assert_eq!(selected.coverage, Coverage::Totals);
    assert!(selected.rows[0].disclosed.contains(&Category::Record));
    let phone = Holding {
        route: log.route,
        location: Location::Installation(writer.id()),
        checked_at: TUESDAY,
        available: Some(true),
    };
    let agreement = Holding {
        location: Location::Archive {
            supplier: log.ids.id(),
            agreement: Address::of(b"backing"),
            through: TUESDAY,
            ended: true,
        },
        available: None,
        ..phone
    };
    let other = Holding {
        route: Route {
            network: Id::new()?,
            ..log.route
        },
        ..phone
    };
    let report = copy.inventory(
        FRIDAY + 30,
        Some(sent.scope),
        Some(sent.recipient),
        &[phone.clone(), agreement.clone(), other],
    );
    assert_eq!(report.independent, vec![phone, agreement]);
    assert_eq!(report.possible_recipients, BTreeSet::from([sent.recipient]));
    assert_eq!(report.unresolved, 1);
    assert_eq!(report.age, Some(30));
    assert!(report.retired);
    snapshot.events[0].time += 1;
    keys.push(log.record(&writer, &snapshot, FRIDAY)?);
    assert!(log.read()?.review(&keys, FRIDAY).is_err());
    Ok(())
}

#[test]
fn omitted_dates_and_unavailable_sources_are_never_empty_days() -> Result<()> {
    let owner = Wallet::new()?;
    let mut log = Log::new(&owner)?;
    log.page.epoch = Some(Address::of(b"retirement"));
    log.page.omitted = true;
    let snap = log.save(false);
    let phone = Wallet::new()?;
    let key = log.record(&phone, &snap, FRIDAY)?;
    let history = log.read()?;
    let keys = [key];
    let cache = history.review(&keys, FRIDAY)?;
    assert!(cache.omitted);
    assert!(cache.day(TUESDAY).incomplete);
    assert_eq!(cache.day(TUESDAY - DAY).coverage, Coverage::Missing);
    assert!(history.review(&[], FRIDAY + 1).is_err());
    assert_eq!(cache.refreshed, FRIDAY);
    // A signed IDS page cannot quietly supply another producer as compactor.
    log.page.summaries.push((
        log.page.entries[0].receipt.body.batch,
        Summary {
            range: Range {
                revision: 1,
                through: 1,
                prior: None,
                inputs: Address::of(b"bogus"),
            },
            method: SCHEMA.into(),
        },
    ));
    assert!(log.read()?.review(&keys, FRIDAY).is_err());
    Ok(())
}

#[test]
fn preview_commits_to_receipt_order_dates_and_retained_storage() -> Result<()> {
    let owner = Wallet::new()?;
    let mut log = Log::new(&owner)?;
    let writer = Wallet::new()?;
    let report = log.save(false);
    log.record(&writer, &report, TUESDAY)?;
    let p = &mut log.page;
    let bytes = p.entries[0]
        .batch
        .body
        .validate(owner.credential(), &p.policy)?;
    let range = Range::new(p.policy_revision, None, &p.entries)?;
    p.preview = Some(crate::contributions::retention::Preview {
        terms: Retention {
            bytes: 32768,
            minimum_batches: 0,
            minimum_seconds: 0,
            expire_seconds: None,
            require_summary: true,
        },
        range: Some(range),
        earliest: Some(TUESDAY),
        bytes,
        available_batches: p.policy.capacity - 1,
        available_bytes: 32768 - bytes,
    });
    assert_eq!(log.read()?.preview().unwrap().range, Some(range));
    log.page.entries[0].accepted_at = FRIDAY;
    assert!(log.read().is_err());
    log.page.entries[0].accepted_at = TUESDAY;
    let preview = log.page.preview.as_mut().unwrap();
    preview.bytes += 1;
    preview.available_bytes -= 1;
    assert!(log.read().is_err());
    Ok(())
}
