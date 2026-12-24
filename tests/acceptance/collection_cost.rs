//! Matched operator processes and identical requests. No shared home between trials.
use super::{
    World,
    resource_operators::{FIRST, Operators, SECOND},
};
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use serde::Serialize;
use std::{fs, path::Path, time::Instant};
use trust_network::{
    Address, Id,
    authorization::{Grant, Rights},
    resources::{Collection, Content, Record, Target},
};
use trust_tests::media::{
    Edition, Segment,
    watchlist::{self, Entry},
};

#[derive(Default, Serialize)]
pub struct Measurement {
    private_lookups: u64,
    admissions: u64,
    directory_bytes: u64,
    ids_bytes: u64,
    package_bytes: u64,
    journal_bytes: u64,
    elapsed_us: u128,
}
#[derive(Serialize)]
pub struct Trial {
    providers: usize,
    round: usize,
    workload: Measurement,
    player: Measurement,
    handoff: Measurement,
}

fn journal(path: &Path) -> Result<u64> {
    let mut total = 0;
    for entry in fs::read_dir(path)? {
        let path = entry?.path();
        if path.is_dir() {
            total += journal(&path)?;
        } else if path.extension().is_some_and(|ext| ext == "json") {
            total += path.metadata()?.len();
        }
    }
    Ok(total)
}
fn size(root: &Path) -> Result<u64> {
    let mut bytes = 0;
    for role in ["network", FIRST, SECOND] {
        let path = root.join(role).join("providers");
        if path.is_dir() {
            bytes += journal(&path)?;
        }
    }
    Ok(bytes)
}
fn measure(ops: &Operators, task: impl FnOnce() -> Result<()>) -> Result<Measurement> {
    let trace = ops.root.join("traffic");
    let start = size(&ops.root)?;
    let offset = fs::metadata(&trace)?.len() as usize;
    let timer = Instant::now();
    task()?;
    let mut result = Measurement {
        elapsed_us: timer.elapsed().as_micros(),
        journal_bytes: size(&ops.root)? - start,
        ..Default::default()
    };
    let text = fs::read_to_string(trace)?;
    for line in text[offset..].lines() {
        let fields: Vec<_> = line.split_whitespace().collect();
        ensure!(fields.len() == 3, "incomplete trace");
        let n = fields[2].parse::<u64>()?;
        match (fields[0], fields[1]) {
            ("directory_calls", "private") => result.private_lookups += n,
            ("directory_calls", "admit") => result.admissions += n,
            ("operator_bytes", "network") => result.directory_bytes += n,
            ("operator_bytes", "ids") => result.ids_bytes += n,
            _ => {}
        }
    }
    Ok(result)
}

const CALENDAR: &str = "calendar/event/1";
fn trial(root: &Path, providers: usize, round: usize) -> Result<Trial> {
    let ops = Operators::new(root)?;
    let watch = watchlist::collection(ops.mira.id());
    let calendar = Collection::named(ops.mira.id(), "calendar");
    ops.define(&ops.mira, watch, vec![Entry::SCHEMA.into()], FIRST)?;
    ops.define(
        &ops.mira,
        calendar,
        vec![CALENDAR.into()],
        if providers == 1 { FIRST } else { SECOND },
    )?;
    let edition = ops.mira.sign(Edition {
        title: "Ferry".into(),
        root: Address::of(b"Ferry"),
        segments: vec![Segment {
            bytes: 188,
            duration_us: 1_000_000,
        }],
    })?;
    let mut entry = Entry::new(&edition, ops.mira.credential(), Some("Friday".into()))?;
    let item = watch.item(entry.edition);
    let event = calendar.item(Address::of(b"Friday"));
    let calendar_record = |revision| {
        ops.mira.sign(Record {
            item: event,
            schema: CALENDAR.into(),
            revision,
            content: Content::Value(format!("Showing {revision}").into_bytes()),
        })
    };
    ops.authority
        .open_collection(&ops.mira, watch)?
        .client()
        .submit(1, entry.sign(&ops.mira, 0)?)?;
    ops.authority
        .open_collection(&ops.mira, calendar)?
        .client()
        .submit(1, calendar_record(1)?)?;
    entry.note = Some("Sunday".into());
    let updated = entry.sign(&ops.mira, 1)?;
    let workload = measure(&ops, || {
        let targets = [
            Target::schema(watch, Entry::SCHEMA),
            Target::schema(calendar, CALENDAR),
        ];
        let sources = ops.authority.snapshots(&ops.mira, targets);
        for (source, record) in sources
            .into_iter()
            .zip([updated.clone(), calendar_record(2)?])
        {
            let snapshot = source.result?;
            assert_eq!(snapshot.page.unwrap().records.len(), 1);
            let mut route = ops
                .authority
                .open_collection(&ops.mira, source.target.collection())?;
            let mut client = route.client();
            client.submit(1, record.clone())?;
            let notice = client.poll(source.target, snapshot.cursor)?;
            assert_eq!(notice.notices.len(), 1);
            assert_eq!(
                client.read(record.body.item, &record.body.schema)?.record,
                record
            );
        }
        Ok(())
    })?;
    let authorize = |host: &str| -> Result<()> {
        let target = Target::Item(item);
        let grant = ops.mira.sign(Grant {
            issuance: Id::new()?,
            network: ops.network.credential(),
            subject: ops.jo.id().into(),
            service: ops.locator(host).ids.id,
            profile: "ids/2".into(),
            scope: target.scope()?,
            rights: Rights::Direct(vec![target.read()]),
            through: u64::MAX,
        })?;
        ops.authority
            .open_collection(&ops.mira, watch)?
            .client()
            .grant(target, grant)?;
        let opened = ops
            .authority
            .open_collection(&ops.jo, watch)?
            .client()
            .read(item, Entry::SCHEMA)?;
        assert_eq!(opened.record, updated);
        Ok(())
    };
    let player = measure(&ops, || {
        ops.directory.permit_lookup(
            &ops.network,
            trust_network::Id::new()?,
            watch,
            ops.jo.id(),
            true,
        )?;
        authorize(FIRST)
    })?;
    let mut handoff = measure(&ops, || {
        let package = ops.export(watchlist::COLLECTION, Some(SECOND))?;
        let evidence = ops.stage(watchlist::COLLECTION, SECOND, &package)?;
        ops.switch(&evidence)?;
        authorize(SECOND)?;
        let fresh = ops
            .authority
            .open_collection(&ops.mira, watch)?
            .client()
            .snapshot(Target::Collection(watch))?;
        assert_eq!(fresh.page.unwrap().records[0].record, updated);
        Ok(())
    })?;
    handoff.package_bytes = ops.root.join("package.json").metadata()?.len();
    Ok(Trial {
        providers,
        round,
        workload,
        player,
        handoff,
    })
}

#[given("five paired installations with one and two active storage providers")]
fn prepare(w: &mut World) -> Result<()> {
    for round in 1..=5 {
        for count in 1..=2 {
            fs::create_dir(w.temp.0.join(format!("pair-{round}-{count}")))?;
        }
    }
    Ok(())
}
#[when("the clients edit and follow both sources, replace a player and move the watchlist")]
fn compare(w: &mut World) -> Result<()> {
    for round in 1..=5 {
        for count in if round % 2 == 0 { [2, 1] } else { [1, 2] } {
            let root = w.temp.0.join(format!("pair-{round}-{count}"));
            w.measurements.push(trial(&root, count, round)?);
        }
    }
    Ok(())
}
#[then("the measured calls, bytes, journal growth and latency cover every operation")]
fn report(w: &mut World) -> Result<()> {
    assert_eq!(w.measurements.len(), 10);
    for trial in &w.measurements {
        assert_eq!(trial.workload.private_lookups, 12);
        assert_eq!(trial.workload.admissions, 12);
        assert_eq!(trial.player.private_lookups, 4);
        assert_eq!(trial.player.admissions, 4);
        assert_eq!(trial.handoff.private_lookups, 10);
        assert_eq!(trial.handoff.admissions, 9);
        assert!(trial.handoff.package_bytes > 0);
        for result in [&trial.workload, &trial.player, &trial.handoff] {
            assert!(
                result.directory_bytes > 0
                    && result.ids_bytes > 0
                    && result.journal_bytes > 0
                    && result.elapsed_us > 0
            );
        }
    }
    let json = serde_json::to_string_pretty(&w.measurements)?;
    if let Some(path) = std::env::var_os("TRUST_COLLECTION_REPORT") {
        store::install_or_compare(Path::new(&path), json.as_bytes())?;
    } else {
        println!("{json}");
    }
    Ok(())
}
