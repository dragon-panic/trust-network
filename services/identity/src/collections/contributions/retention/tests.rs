use super::*;
use protocol::{
    authorization::Rights,
    resources::{Content, Record},
};
use std::{os::unix::fs::MetadataExt, path::Path};

// Include locks, staged data, journal bounds and every recovery file.
fn footprint(root: &Path) -> Result<(u64, u64, u64)> {
    let mut usage = (0, 0, 0);
    for child in root.read_dir()? {
        let path = child?.path();
        let (count, bytes, disk) = if path.is_dir() {
            footprint(&path)?
        } else {
            let m = path.metadata()?;
            (1, m.len(), m.blocks() * 512)
        };
        usage.0 += count;
        usage.1 += bytes;
        usage.2 += disk;
    }
    Ok(usage)
}

const SCHEMA: &str = "weather/rain/1";
const TERMS: Retention = Retention {
    bytes: 4,
    minimum_batches: 1,
    minimum_seconds: 20,
    expire_seconds: Some(60),
    require_summary: false,
};

struct Weather {
    root: PathBuf,
    owner: Wallet,
    provider: Wallet,
    network: Credential,
    route: Route,
}

impl Weather {
    fn new(capacity: u64) -> Result<Self> {
        let owner = Wallet::new()?;
        let provider = Wallet::new()?;
        let network = Wallet::new()?.credential();
        let route = Route {
            provider: provider.credential(),
            network: network.id,
            collection: Collection::named(owner.id(), "weather"),
            assignment: 1,
        };
        let weather = Self {
            root: std::env::temp_dir().join(Id::new()?.to_string()),
            owner,
            provider,
            network,
            route,
        };
        weather.change(
            Action::Define(Policy {
                schema: SCHEMA.into(),
                capacity,
                retry_seconds: 90,
            }),
            80,
        )?;
        weather.change(
            Action::Retention {
                expected: 1,
                terms: TERMS,
            },
            80,
        )?;
        Ok(weather)
    }

    fn reopen(&self) -> Collections<'_> {
        Collections::new(&self.root, &self.provider, self.network)
    }

    fn state(&self) -> Result<Log> {
        self.reopen()
            .stream(self.route.collection)
            .state()?
            .log
            .context("missing weather")
    }

    fn change(&self, action: Action, now: u64) -> Result<Reply> {
        let instruction = self.owner.sign(Change {
            id: Id::new()?,
            route: self.route,
            action,
        })?;
        self.control(instruction, now)
    }

    fn control(&self, instruction: Signed<Change>, now: u64) -> Result<Reply> {
        self.reopen().stream(self.route.collection).decide(|s, _| {
            s.log.as_ref().unwrap_or(&Log::default()).change(
                &self.reopen(),
                self.owner.credential(),
                Box::new(instruction),
                now,
            )
        })
    }

    fn writer(&self) -> Result<Station<'_>> {
        let caller = Wallet::new()?.credential();
        let stream = Id::new()?;
        let grant = self.owner.sign(Grant {
            issuance: Id::new()?,
            network: self.network,
            subject: caller.id.into(),
            service: self.provider.id(),
            profile: profiles::CONTRIBUTIONS.into(),
            scope: self.route.collection.scope()?,
            rights: Rights::Direct(vec![Permission::Command("Append".into())]),
            through: 10000,
        })?;
        let reference = grant.reference()?;
        self.change(
            Action::Grant {
                grant: Box::new(grant),
                terms: Terms {
                    stream,
                    bytes: 10000,
                    per_minute: 10,
                },
            },
            80,
        )?;
        Ok(Station {
            weather: self,
            caller,
            stream,
            reference,
        })
    }
}

struct Station<'a> {
    weather: &'a Weather,
    caller: Credential,
    stream: Id,
    reference: Address,
}

impl Station<'_> {
    fn batch(&self, sequence: u64, size: usize) -> Result<Signed<Batch>> {
        let route = self.weather.route;
        self.weather.owner.sign(Batch {
            route,
            grant: self.reference,
            stream: self.stream,
            sequence,
            records: vec![self.weather.owner.sign(Record {
                item: Batch::item(route, self.stream, sequence, 0)?,
                revision: 1,
                schema: SCHEMA.into(),
                content: Content::Value(vec![7; size]),
            })?],
        })
    }

    fn append(&self, sequence: u64, size: usize, now: u64) -> Result<Reply> {
        self.submit(self.batch(sequence, size)?, now)
    }

    fn submit(&self, batch: Signed<Batch>, now: u64) -> Result<Reply> {
        let ids = self.weather.reopen();
        ids.stream(self.weather.route.collection).decide(|s, _| {
            s.log.as_ref().unwrap().append(
                &ids,
                self.caller,
                self.weather.owner.credential(),
                batch,
                now,
            )
        })
    }
}

#[test]
fn expiry_and_summary_preparation_respect_the_first_decision_at_capacity() -> Result<()> {
    // Both operations take the same stream lock. Exercise both orders at age 60.
    for expiry_first in [true, false] {
        let weather = Weather::new(2)?;
        let collection = weather.route.collection;
        let station = weather.writer()?;
        let totals = weather.writer()?;
        station.append(1, 2, 100)?;
        station.append(2, 2, 101)?;
        let before = weather.state()?;
        let range = before.preview(159)?.unwrap().range.unwrap();
        assert_eq!(before.expiring(160)?, Some(range));
        let replacement = totals.batch(1, 2)?;
        let digest = replacement.reference()?;
        let prepare = Action::Prepare {
            grant: totals.reference,
            batch: digest,
            summary: Summary {
                range,
                method: "rain/total/1".into(),
            },
        };
        let maintain = || weather.reopen().maintain_at(collection, 160);
        if expiry_first {
            maintain()?;
            assert!(weather.change(prepare, 160).is_err());
            let log = weather.state()?;
            assert_eq!(log.head, before.head + 1);
            assert!(log.omitted && log.pending.is_none());
            assert_eq!(log.entries.len(), 1);
            assert_eq!(log.entries[0].sequence, 2);
        } else {
            weather.change(prepare, 160)?;
            maintain()?;
            assert_eq!(weather.state()?.head, before.head + 1);
            let retire = Action::Retire {
                range,
                replacement: Some(digest),
            };
            assert!(weather.change(retire.clone(), 160).is_err());
            let receipt = totals.submit(replacement.clone(), 160)?;
            maintain()?;
            let staged = weather.state()?;
            assert_eq!(staged.head, before.head + 2);
            assert_eq!(staged.range(1)?, range);
            assert_eq!(staged.bytes(), TERMS.bytes);
            assert!(staged.summaries.is_empty());
            assert_eq!(totals.submit(replacement, 160)?, receipt);
            assert!(station.append(3, 1, 160).is_err());
            weather.change(retire, 160)?;
            maintain()?;
            let log = weather.state()?;
            assert_eq!(log.head, before.head + 3);
            assert!(!log.omitted && log.pending.is_none());
            assert_eq!(log.summaries[&digest].range, range);
            assert_eq!(log.entries.len(), 2);
            assert_eq!(log.entries[0].sequence, 2);
            assert_eq!(log.entries[1].receipt.body.batch, digest);
            assert_eq!(log.bytes(), TERMS.bytes);
        }
        fs::remove_dir_all(weather.root)?;
    }
    Ok(())
}

#[test]
fn later_appends_preserve_space_for_an_accepted_replacement() -> Result<()> {
    let weather = Weather::new(3)?;
    let station = weather.writer()?;
    let totals = weather.writer()?;
    station.append(1, 1, 100)?;
    station.append(2, 1, 101)?;
    let range = weather.state()?.preview(120)?.unwrap().range.unwrap();
    let replacement = totals.batch(1, 2)?;
    let digest = replacement.reference()?;
    weather.change(
        Action::Prepare {
            grant: totals.reference,
            batch: digest,
            summary: Summary {
                range,
                method: "rain/total/1".into(),
            },
        },
        120,
    )?;
    totals.submit(replacement, 120)?;
    // Two more bytes fit the current view, but would overfill the next one.
    let error = station.append(3, 2, 121).unwrap_err();
    assert!(error.to_string().contains("insufficient replacement space"));
    station.append(3, 1, 121)?;
    let last = weather.state()?.head;
    weather.change(
        Action::Retire {
            range,
            replacement: Some(digest),
        },
        122,
    )?;
    let log = weather.state()?;
    assert_eq!(log.head, last + 1);
    assert_eq!(log.bytes(), TERMS.bytes);
    assert_eq!(log.entries[1].receipt.body.batch, digest);
    assert_eq!(log.entries[2].index, last);
    fs::remove_dir_all(weather.root)?;
    Ok(())
}

#[test]
fn weather_retirement_follows_acceptance_and_reclaims_replay_files() -> Result<()> {
    let weather = Weather::new(2)?;
    let collection = weather.route.collection;
    let station = weather.writer()?;
    let receipt = station.append(1, 2, 100)?;
    assert!(station.append(2, 3, 100).is_err());
    station.append(2, 2, 100)?;
    assert!(station.append(3, 1, 101).is_err());
    assert!(weather.state()?.preview(119)?.unwrap().range.is_none());
    let stale = weather.state()?.preview(120)?.unwrap().range.unwrap();
    let path = weather
        .reopen()
        .batch_path(collection, weather.state()?.entries[0].receipt.body.batch);
    let bytes = fs::read(&path)?;
    weather.reopen().maintain_at(collection, 159)?;
    assert_eq!(fs::read(&path)?, bytes);
    assert_eq!(weather.state()?.entries.len(), 2);
    weather.change(
        Action::Retention {
            expected: 2,
            terms: Retention {
                require_summary: true,
                ..TERMS
            },
        },
        159,
    )?;
    assert!(
        weather
            .change(
                Action::Retire {
                    range: stale,
                    replacement: None
                },
                160
            )
            .is_err()
    );
    weather.reopen().maintain_at(collection, 160)?;
    assert!(station.append(3, 1, 160).is_err());
    weather.change(
        Action::Retention {
            expected: 3,
            terms: TERMS,
        },
        160,
    )?;
    let log = weather.state()?;
    let index = log.head + 1;
    let range = log.expiring(160)?.unwrap();
    let expired = Commit::Expired {
        at: 160,
        range,
        index,
    };
    weather
        .reopen()
        .stream(collection)
        .decide(|_, _| Ok((Some(Event::Contribution(Box::new(expired))), ())))?;
    assert!(path.exists());
    assert_eq!(weather.state()?.entries[0].sequence, 2);
    assert!(
        weather
            .change(
                Action::Retire {
                    range,
                    replacement: None
                },
                160
            )
            .is_err()
    );
    weather.reopen().maintain_at(collection, 160)?;
    assert_eq!(weather.state()?.head, index);
    assert!(!path.exists());
    assert_eq!(station.append(1, 2, 190)?, receipt);
    assert!(
        station
            .append(1, 2, 191)
            .unwrap_err()
            .to_string()
            .contains("unresolved")
    );
    let mut peak = (0, 0, 0);
    for sequence in 3..=34 {
        let now = 100 * sequence;
        station.append(sequence, 2, now)?;
        weather.reopen().maintain_at(collection, now + 60)?;
        let fresh = weather.state()?;
        assert_eq!(fresh.entries.len(), 1);
        assert_eq!(fresh.entries[0].sequence, sequence);
        assert!(fresh.retired.is_empty());
        assert_eq!(fresh.writers[&station.reference].retired, sequence - 1);
        assert!(fresh.omitted);
        assert_eq!(fresh.bytes(), 2);
        let usage = footprint(&weather.root)?;
        peak = (
            peak.0.max(usage.0),
            peak.1.max(usage.1),
            peak.2.max(usage.2),
        );
        assert_eq!(usage.0, 4);
        assert!(usage.1 < 16384);
    }
    println!(
        "32 windows, 2 active bytes, oldest sequence 34, peak files/logical/allocated bytes {peak:?}"
    );
    fs::remove_dir_all(weather.root)?;
    Ok(())
}

#[test]
#[ignore = "tests/sandbox/retention-full.sh creates a private 256 KiB tmpfs"]
fn full_filesystem() -> Result<()> {
    use std::io::{ErrorKind, Write};

    assert_eq!(std::env::temp_dir(), Path::new("/small"));
    let weather = Weather::new(2)?;
    let collection = weather.route.collection;
    let station = weather.writer()?;
    let totals = weather.writer()?;
    station.append(1, 2, 100)?;
    station.append(2, 2, 101)?;
    let range = weather.state()?.preview(120)?.unwrap().range.unwrap();
    let batch = totals.batch(1, 2)?;
    let digest = batch.reference()?;
    weather.change(
        Action::Prepare {
            grant: totals.reference,
            batch: digest,
            summary: Summary {
                range,
                method: "rain/total/1".into(),
            },
        },
        120,
    )?;
    let maintain = || weather.reopen().maintain_at(collection, 120);
    maintain()?;
    let head = weather.state()?.head;
    let fill = || -> Result<fs::File> {
        let mut file = fs::File::create(weather.root.join("pressure"))?;
        // Never allocate more than the size of the dedicated test volume.
        let err = file.write_all(&vec![1; 256 * 1024]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::StorageFull);
        Ok(file)
    };
    let full = |err: anyhow::Error| {
        assert_eq!(
            err.downcast_ref::<std::io::Error>().unwrap().kind(),
            ErrorKind::StorageFull
        );
    };
    let pressure = fill()?;
    full(totals.submit(batch.clone(), 120).unwrap_err());
    let log = weather.state()?;
    assert_eq!(log.head, head);
    assert!(log.pending.unwrap().accepted.is_none());
    assert!(!weather.reopen().batch_path(collection, digest).exists());
    pressure.set_len(0)?;
    let receipt = totals.submit(batch.clone(), 120)?;
    weather.change(
        Action::Retire {
            range,
            replacement: Some(digest),
        },
        120,
    )?;
    let pressure = fill()?;
    let failure = maintain().unwrap_err();
    assert!(
        failure.to_string().contains("reserving journal checkpoint"),
        "{failure:#}"
    );
    full(failure);
    let log = weather.state()?;
    assert_eq!(log.head, head + 2);
    assert_eq!(log.summaries[&digest].range, range);
    assert_eq!(totals.submit(batch.clone(), 120)?, receipt);
    pressure.set_len(0)?;
    maintain()?;
    assert_eq!(weather.state()?.head, log.head);
    assert_eq!(totals.submit(batch, 120)?, receipt);
    fs::remove_dir_all(weather.root)?;
    Ok(())
}

#[test]
fn continuous_retirement_keeps_the_retry_window_and_replays_the_same_control() -> Result<()> {
    let weather = Weather::new(2)?;
    let collection = weather.route.collection;
    let station = weather.writer()?;
    let instruction = weather.owner.sign(Change {
        id: Id::new()?,
        route: weather.route,
        action: Action::Retention {
            expected: 2,
            terms: Retention {
                minimum_seconds: 6,
                expire_seconds: Some(6),
                ..TERMS
            },
        },
    })?;
    let decision = weather.control(instruction.clone(), 90)?;
    let mut peak = (0, 0);
    // Ten batches per minute. The latest payload survives, but fifteen
    // retired batches still need exact receipts at the inclusive deadline.
    for sequence in 1..=48 {
        let now = 100 + 6 * sequence;
        station.append(sequence, 2, now)?;
        let staged = footprint(&weather.root)?;
        weather.reopen().maintain_at(collection, now)?;
        let log = weather.state()?;
        assert_eq!(log.entries.len(), 1);
        assert_eq!(log.entries[0].sequence, sequence);
        assert_eq!(log.bytes(), 2);
        assert_eq!(log.writers[&station.reference].bytes, 2 * sequence);
        assert_eq!(log.retired.len() as u64, (sequence - 1).min(15));
        assert_eq!(log.decisions.len(), 4);
        let clean = footprint(&weather.root)?;
        assert_eq!(clean.0, 4);
        peak = (peak.0.max(staged.1), peak.1.max(clean.1));
        if sequence >= 17 {
            assert_eq!(staged.0, 6);
            assert_eq!(log.retired[0].sequence, sequence - 15);
            assert_eq!(
                station.append(sequence - 15, 2, now)?,
                Reply::Appended(log.retired[0].receipt.clone()),
            );
            assert!(
                station
                    .append(sequence - 16, 2, now)
                    .unwrap_err()
                    .to_string()
                    .contains("unresolved")
            );
            // Control retries outlive append recovery. No fresh position or
            // journal file, even when the original precondition is stale.
            assert_eq!(weather.control(instruction.clone(), now)?, decision);
            assert_eq!(footprint(&weather.root)?, clean);
        }
    }
    let log = weather.state()?;
    let payload = weather
        .reopen()
        .batch_path(collection, log.entries[0].receipt.body.batch);
    let batch = fs::metadata(payload)?.len();
    let retries = serde_json::to_vec(&log.retired)?.len() as u64;
    let controls = log.decisions.values().try_fold(0u64, |size, d| {
        serde_json::to_vec(d).map(|v| size + v.len() as u64)
    })?;
    let (_, bytes, allocated) = footprint(&weather.root)?;
    let metadata = bytes - batch - retries - controls;
    println!(
        "48 batches, oldest readable 48. Signed batch {batch} (2 value bytes), retired entries {retries}, control decisions {controls}, other metadata {metadata}, total {bytes}, allocated {allocated}. Peak before/after maintenance {peak:?}"
    );
    fs::remove_dir_all(weather.root)?;
    Ok(())
}

#[test]
fn administrative_receipts_remain_when_payload_usage_is_constant() -> Result<()> {
    let weather = Weather::new(2)?;
    let collection = weather.route.collection;
    let station = weather.writer()?;
    station.append(1, 2, 100)?;
    weather.reopen().maintain_at(collection, 100)?;
    let before = weather.state()?;
    let initial = footprint(&weather.root)?;
    let values = footprint(
        &weather
            .root
            .join(weather.provider.id().to_string())
            .join("contributions"),
    )?;
    assert_eq!(values.0, 1);
    // Distinct successful no-ops need distinct control receipts. They cannot
    // advance the collection or disappear when the journal is repacked.
    for _ in 0..16 {
        weather.change(
            Action::Retention {
                expected: before.revision,
                terms: TERMS,
            },
            101,
        )?;
        weather.reopen().maintain_at(collection, 101)?;
    }
    let after = weather.state()?;
    assert_eq!(after.head, before.head);
    assert_eq!(after.bytes(), before.bytes());
    assert_eq!(after.decisions.len(), before.decisions.len() + 16);
    let total = footprint(&weather.root)?;
    assert_eq!(total.0, initial.0);
    assert!(total.1 > initial.1);
    let evidence = |log: &Log| -> Result<usize> {
        Ok(serde_json::to_vec(&log.decisions.values().collect::<Vec<_>>())?.len())
    };
    println!(
        "2 value bytes, signed payload {values:?}, whole log {initial:?} to {total:?}, signed decisions {} to {} bytes",
        evidence(&before)?,
        evidence(&after)?
    );
    fs::remove_dir_all(weather.root)?;
    Ok(())
}
