//! Only the operator harness opens provider homes. Devices use restricted
//! circuits, and each offline review lives under its own installation key.
use super::*;
use crate::resource_operators::SECOND;
use anyhow::Context;
use devices::{storage, traffic};
use identity::collections::Collections;
use local_storage::Installation;
use std::process::Command;
use trust_network::{
    Address, Credential,
    activity::{
        Capture, Category, Direction, Guest, Operation, Outcome, Recipient, Scope, Snapshot, Source,
    },
    activity_sync::{
        self, Outbox, Status, Stream,
        retained::{self, Coverage, History, Key},
    },
    contributions::retention::{Range, Retention},
};

// The producer clock is simulated. Receipt dates come from the running IDS.
const TUESDAY: u64 = 1_797_292_800; // 2026-12-15 UTC
const DAY: u64 = 86_400;

fn decide(ops: &Operators, route: Route, command: &Signed<Change>) -> Result<Signed<Decision>> {
    let operation = Request::Change(Box::new(command.clone())).operation();
    apply(&mut open(ops, &ops.mira, route, &[operation])?, command)
}

fn retention(expected: u64, require_summary: bool) -> Action {
    Action::Retention {
        expected,
        terms: Retention {
            bytes: 256 * 1024,
            minimum_batches: 0,
            minimum_seconds: 0,
            expire_seconds: None,
            require_summary,
        },
    }
}

fn grant(ops: &Operators, actor: &Wallet, route: Route) -> Result<Signed<Change>> {
    let approval = approve(
        ops,
        actor,
        route,
        Terms {
            stream: Id::new()?,
            bytes: 128 * 1024,
            per_minute: 10,
        },
    )?;
    decide(ops, route, &approval)?;
    Ok(approval)
}

fn stream(ops: &Operators, t: &Trial, i: usize) -> Result<Stream> {
    let writer = &t.writers[i];
    Stream::new(
        t.route.pin(ops.network.credential())?,
        ops.mira.credential(),
        writer.actor.credential(),
        &t.policy,
        &writer.approval,
    )
}

fn queue(ops: &Operators, t: &Trial, i: usize, mut report: Snapshot) -> Result<Signed<Batch>> {
    report.started = Some(TUESDAY);
    for event in &mut report.events {
        event.time = TUESDAY + event.sequence;
    }
    let writer = &t.writers[i];
    let space = storage(&ops.root, ops, ["laptop", "phone"][i])?;
    let _lock = space.lock()?;
    let mut out = Outbox::new(&stream(ops, t, i)?, 1)?;
    out.enqueue(&writer.actor, &report)?;
    space.save("outbox", &out.encode()?)?;

    let mut signer = ContributionSigner::new(
        &ops.mira,
        t.route.pin(ops.network.credential())?,
        &t.policy,
        &writer.approval,
        writer.actor.credential(),
        activity_sync::SCHEMA,
        &writer.key,
    )?;
    let batch = activity_sync::sign(types::now()?, &mut signer, &out.signing_request()?)?;
    storage(&ops.root, ops, "signer")?.save(&writer.actor.id().to_string(), &batch)?;
    out.signed(batch)?;
    space.save("outbox", &out.encode()?)?;
    let signed = out.attempt(types::now()?)?;
    space.save("outbox", &out.encode()?)?;
    Ok(signed)
}

fn read_log(ops: &Operators, route: Route) -> Result<History> {
    let mut owner = open(ops, &ops.mira, route, &["History"])?;
    History::read(
        route.pin(ops.network.credential())?,
        ops.mira.credential(),
        |request| owner.call(request),
    )
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Compactor {
    approval: Signed<Change>,
    key: [u8; 32],
}

impl Compactor {
    fn load(ops: &Operators) -> Result<Self> {
        storage(&ops.root, ops, "signer")?
            .load("compactor")?
            .context("missing compactor")
    }

    fn keys<'a>(&'a self, ops: &Operators, t: &'a Trial) -> Result<[Key<'a>; 3]> {
        Ok([
            Key::activity(&stream(ops, t, 0)?, &t.writers[0].key),
            Key::activity(&stream(ops, t, 1)?, &t.writers[1].key),
            Key::summary(
                t.route.pin(ops.network.credential())?,
                ops.mira.credential(),
                t.writers[0].actor.credential(),
                &t.policy,
                &self.approval,
                &self.key,
            )?,
        ])
    }

    fn replace(&self, ops: &mut Operators, t: &Trial, sequence: u64) -> Result<()> {
        let route = t.route;
        let actor = &t.writers[0].actor;
        let vault = storage(&ops.root, ops, "signer")?;
        let input = read_log(ops, route)?;
        let before = page(ops, route, 0)?;
        let mut signer = ContributionSigner::new(
            &ops.mira,
            route.pin(ops.network.credential())?,
            &t.policy,
            &self.approval,
            actor.credential(),
            retained::SCHEMA,
            &self.key,
        )?;
        if sequence == 2 {
            signer.restore(&vault.load("summary")?.context("first summary")?)?;
        }
        let (summary, batch) = input.seal(
            &self.keys(ops, t)?,
            actor,
            &mut signer,
            sequence,
            types::now()?,
        )?;
        assert_eq!(input.preview().unwrap().range, Some(summary.range));
        vault.save("summary", &batch)?;
        let digest = batch.reference()?;
        let prepare = change(
            ops,
            route,
            Action::Prepare {
                grant: batch.body.grant,
                batch: digest,
                summary: summary.clone(),
            },
        )?;
        let retire = change(
            ops,
            route,
            Action::Retire {
                range: summary.range,
                replacement: Some(digest),
            },
        )?;
        vault.save("retire", &retire)?;
        decide(ops, route, &prepare)?;
        if sequence == 1 {
            ops.stop(FIRST)?;
            ops.start(FIRST)?;
            assert_eq!(page(ops, route, 0)?.entries, before.entries);
            refused(decide(ops, route, &retire));
            retry::Wire::open(ops, actor, route)?.lose(batch)?;
            ops.stop(FIRST)?;
            ops.start(FIRST)?;
        }
        let staged: Signed<Batch> = vault.load("summary")?.context("pending summary")?;
        let receipt = append(&mut t.writer(ops, 0)?, &staged)?;
        assert_eq!(receipt.body.batch, digest);
        let pending = page(ops, route, 0)?;
        assert_eq!(pending.head, before.head + 2);
        assert_eq!(pending.entries, before.entries);
        assert_eq!(pending.summaries, before.summaries);
        let mut jo = readers::follow(ops, &ops.jo, route)?;
        let cursor = readers::poll(&mut jo, None, None)?.through;
        let decision = decide(ops, route, &retire)?;
        assert_eq!(decision.body.index, pending.head + 1);
        assert_eq!(decide(ops, route, &retire)?, decision);
        refused(readers::read(&mut jo, None, Some(cursor), None));
        refused(readers::poll(&mut jo, None, Some(cursor)));
        let current = readers::read(&mut jo, None, None, None)?;
        assert!(current.retired);
        assert_eq!(current.summaries, [digest]);
        assert_eq!(current.entries.len(), 1);
        assert_eq!(current.entries[0].batch, staged);
        Ok(())
    }
}

#[when("the provider stops before and after accepting Tuesday's summary")]
fn interrupted(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    readers::share(ops, t.route, &ops.jo, None, true)?;
    decide(ops, t.route, &change(ops, t.route, retention(1, true))?)?;
    let compactor = Compactor {
        approval: grant(ops, &t.writers[0].actor, t.route)?,
        key: crypto::random()?,
    };
    storage(&ops.root, ops, "signer")?.save("compactor", &compactor)?;
    let capture = Capture::new(Source::Desktop, 16);
    let trace = capture.action(
        Some(Guest::Notes),
        Operation::ReadText,
        Some(ops.network.id()),
        Some(ops.mira.id()),
    );
    let request = trace.attempt(
        Operation::Read,
        Recipient::Ids(t.route.provider.id),
        Scope::Item(Address::of(b"Friday")),
    );
    request.sent(Direction::Out, Category::Identifier);
    request.finish(Outcome::Unknown);
    trace.finish(Outcome::Unknown);
    let batch = queue(ops, t, 0, capture.snapshot())?;
    let receipt = append(&mut t.writer(ops, 0)?, &batch)?;
    let laptop = storage(&ops.root, ops, "laptop")?;
    let _lock = laptop.lock()?;
    let mut out = Outbox::decode(
        &stream(ops, t, 0)?,
        &laptop.load::<Vec<u8>>("outbox")?.unwrap(),
    )?;
    out.confirm(&receipt)?;
    laptop.save("outbox", &out.encode()?)?;
    let view = read_log(ops, t.route)?.review(&compactor.keys(ops, t)?, types::now()?)?;
    assert_eq!(view.day(TUESDAY).coverage, Coverage::Detail);
    laptop.save("detail", &view)?;
    compactor.replace(ops, t, 1)
}

#[then("Tuesday's unanswered request survives as a total and the old cursor expires")]
fn totals(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let view =
        read_log(ops, t.route)?.review(&Compactor::load(ops)?.keys(ops, t)?, types::now()?)?;
    let detail: retained::Copy = storage(&ops.root, ops, "laptop")?.load("detail")?.unwrap();
    assert!(detail.stale(view.route, view.head, view.epoch));
    assert!(!detail.events.is_empty() && view.events.is_empty());
    let day = view.day(TUESDAY);
    assert_eq!(day.coverage, Coverage::Totals);
    assert_eq!(day.totals, detail.day(TUESDAY).totals);
    assert_eq!((day.totals.actions, day.totals.unresolved), (1, 1));
    assert_eq!(view.day(TUESDAY + DAY).coverage, Coverage::Missing);
    Ok(())
}

#[when("the phone delivers Tuesday's purchase late and loses the answer")]
fn late(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let batch = queue(ops, t, 1, devices::purchase(ops)?)?;
    retry::Wire::open(ops, &t.writers[1].actor, t.route)?.lose(batch.clone())?;
    t.before = page(ops, t.route, 0)?.entries;
    assert_eq!(t.before.len(), 2);
    assert_eq!(t.before[1].batch, batch);
    Ok(())
}

fn check_purchase(view: &retained::Copy, t: &Trial, coverage: Coverage) {
    let day = view.day(TUESDAY);
    assert_eq!(day.coverage, coverage);
    assert_eq!(day.totals.actions, 2);
    assert_eq!(day.totals.simulated_credits, 49);
    assert_eq!(day.totals.unresolved, 1);
    let charge = day
        .rows
        .iter()
        .find(|row| row.totals.simulated_credits == 49)
        .unwrap();
    assert_eq!(charge.device, t.writers[1].actor.id());
    assert_eq!(charge.received, t.before[1].accepted_at / DAY * DAY);
    assert!(matches!(charge.recipient, Recipient::SimulatedDesk(_)));
    let lookup = view.select(
        TUESDAY,
        Some(Scope::Item(Address::of(b"Friday"))),
        Some(Recipient::Ids(t.route.provider.id)),
    );
    assert_eq!(lookup.rows.len(), 1);
    assert!(lookup.rows[0].disclosed.contains(&Category::Identifier));
    assert_eq!(lookup.totals.unresolved, 1);
    assert_eq!(lookup.totals.simulated_credits, 0);
}

#[then("the mixed history and the revised summary each show one 49 credit purchase")]
fn revised(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let compactor = Compactor::load(ops)?;
    let keys = compactor.keys(ops, t)?;
    let mixed = read_log(ops, t.route)?.review(&keys, types::now()?)?;
    check_purchase(&mixed, t, Coverage::Mixed);
    assert!(!mixed.events.is_empty());
    compactor.replace(ops, t, 2)?;
    let revised = read_log(ops, t.route)?.review(&keys, types::now()?)?;
    check_purchase(&revised, t, Coverage::Totals);
    assert!(revised.events.is_empty());
    assert_eq!(revised.summaries.len(), 1);
    assert_eq!(revised.summaries[0].1.range.through, t.before[1].index);
    Ok(())
}

#[when("the first station loses a reply and Mira retires that reading but keeps the next one")]
fn weather(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let route = t.route;
    readers::share(ops, route, &ops.jo, None, true)?;
    t.policy.retry_seconds = 1;
    let policy = change(
        ops,
        route,
        Action::Policy {
            expected: 1,
            policy: t.policy.clone(),
        },
    )?;
    decide(ops, route, &policy)?;
    decide(ops, route, &change(ops, route, retention(2, false))?)?;
    t.prepare(ops, 0, 2)?;
    retry::Wire::open(ops, &t.writers[0].actor, route)?.lose(saved(ops, 0, 1)?)?;
    append(&mut t.writer(ops, 0)?, &saved(ops, 0, 2)?)?;
    let full = page(ops, route, 0)?;
    t.before = full.entries;
    assert_eq!(t.before.len(), 2);
    let range = Range::new(full.policy_revision, full.epoch, &t.before[..1])?;
    decide(
        ops,
        route,
        &change(
            ops,
            route,
            Action::Retire {
                range,
                replacement: None,
            },
        )?,
    )?;
    let partial = page(ops, route, 0)?;
    assert!(partial.omitted);
    assert_eq!(partial.entries, t.before[1..]);
    Ok(())
}

fn destination(ops: &Operators, route: Route) -> Route {
    Route {
        provider: ops.locator(SECOND).ids,
        assignment: route.assignment + 1,
        ..route
    }
}

#[when(
    "Mira moves the retained log with a writer circuit open and retries the interrupted handoff"
)]
fn handoff(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let route = t.route;
    let collection = route.collection;
    let next = destination(ops, route);
    let before = page(ops, route, 0)?;
    assert_eq!(before.entries.len(), 1);
    let original = &t.before[0].batch;
    let old = service_host::Network::open(&ops.root.join(FIRST))?;
    let host = old.wallet("ids")?;
    let source = Collections::new(&old.providers, &host, ops.network.credential());
    // Restart between logical retirement and physical cleanup.
    ops.stop(FIRST)?;
    source.maintain_contributions(collection)?;
    ops.start(FIRST)?;
    assert_eq!(page(ops, route, 0)?, before);
    let mut reader = readers::follow(ops, &ops.jo, route)?;
    let cursor = readers::poll(&mut reader, None, None)?.through;
    let mut writer = t.writer(ops, 0)?;
    let freeze = change(
        ops,
        route,
        Action::Freeze {
            expected: before.head,
            destination: Some(ops.locator(SECOND)),
        },
    )?;
    let frozen = decide(ops, route, &freeze)?.body.index;
    assert_eq!(frozen, before.head + 1);
    assert!(refused(append(&mut writer, original)).contains("frozen"));
    let package =
        source.export_contributions(collection, |l| ops.directory.answer(&ops.network, l))?;
    let checkpoint = package.checkpoint.clone();
    checkpoint.verify(route.provider)?;
    assert_eq!(checkpoint.body.index, frozen);
    assert_eq!(package.batches, [before.entries[0].batch.clone()]);
    let new = service_host::Network::open(&ops.root.join(SECOND))?;
    let replacement = new.wallet("ids")?;
    let target = Collections::new(&new.providers, &replacement, ops.network.credential());
    let mut wrong = package.clone();
    wrong.batches[0] = original.clone();
    assert!(
        target
            .import_contributions(wrong, |l| ops.directory.answer(&ops.network, l))
            .is_err()
    );
    let first =
        target.import_contributions(package.clone(), |l| ops.directory.answer(&ops.network, l))?;
    ops.stop(SECOND)?;
    ops.start(SECOND)?;
    assert_eq!(page(ops, route, 0)?.head, frozen);
    let proof =
        target.import_contributions(package.clone(), |l| ops.directory.answer(&ops.network, l))?;
    assert_eq!(proof, first);
    assert_eq!(proof.checkpoint, checkpoint);
    assert_eq!(proof.import.body.verified_index, frozen);
    let switched = ops
        .directory
        .switch_contributions(&ops.network, proof.clone())?;
    switched.verify(ops.network.credential())?;
    assert_eq!(
        target.import_contributions(package, |l| ops.directory.answer(&ops.network, l))?,
        proof
    );
    refused(append(&mut writer, original));
    refused(readers::poll(&mut reader, None, Some(cursor)));
    let installed = page(ops, next, 0)?;
    assert_eq!(installed.head, frozen);
    assert_eq!(installed.entries, before.entries);
    assert_eq!(installed.epoch, before.epoch);
    assert_eq!(installed.summaries, before.summaries);
    assert_eq!(installed.preview, before.preview);
    let mut jo = readers::follow(ops, &ops.jo, next)?;
    refused(readers::read(&mut jo, None, None, None));
    readers::share(ops, next, &ops.jo, None, true)?;
    assert_eq!(page(ops, next, 0)?.head, frozen + 1);
    refused(readers::poll(&mut jo, None, Some(cursor)));
    let refreshed = readers::read(&mut jo, None, None, None)?;
    assert!(refreshed.retired);
    assert_eq!(refreshed.entries[0].batch, before.entries[0].batch);
    Ok(())
}

fn recover(ops: &Operators, batch: &Signed<Batch>) -> Result<Signed<Receipt>> {
    let home = service_host::Network::open(&ops.root.join(SECOND))?;
    let host = home.wallet("ids")?;
    Collections::new(&home.providers, &host, ops.network.credential())
        .recover_contribution(batch, |l| ops.directory.answer(&ops.network, l))
}

#[then("the phone recovers the original receipt without restoring detail")]
fn phone(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let next = destination(ops, t.route);
    let phone = storage(&ops.root, ops, "phone")?;
    let _lock = phone.lock()?;
    let old = stream(ops, t, 1)?;
    let mut out = Outbox::decode(&old, &phone.load::<Vec<u8>>("outbox")?.unwrap())?;
    assert_eq!(out.status(), Status::Unknown);
    let exact = out.attempt(types::now()?)?;
    phone.save("outbox", &out.encode()?)?;
    assert_eq!(exact, t.before[1].batch);
    let head = page(ops, next, 0)?.head;
    let receipt = recover(ops, &exact)?;
    assert_eq!(receipt, t.before[1].receipt);
    out.confirm(&receipt)?;
    phone.save("outbox", &out.encode()?)?;
    assert_eq!(out.status(), Status::Confirmed);
    let keys = Compactor::load(ops)?;
    for name in ["phone", "laptop"] {
        let view = read_log(ops, next)?.review(&keys.keys(ops, t)?, types::now()?)?;
        check_purchase(&view, t, Coverage::Totals);
        assert_eq!(view.head, head);
        assert!(view.events.is_empty());
        assert_eq!(view.evidence.len(), 1);
        assert_eq!(view.evidence[0].provider, t.route.provider);
        assert_eq!(view.evidence[0].batch, view.summaries[0].0);
        storage(&ops.root, ops, name)?.save("copy", &serde_json::to_vec(&view)?)?;
    }
    Ok(())
}

fn offline_review(ops: &Operators, t: &Trial, view: &retained::Copy) -> Result<()> {
    let pin = |c: Credential| format!("{}:{}", c.id, Address::from_bytes(c.key));
    let network = ops.network.credential();
    let owner = ops.mira.credential();
    let collection = t.route.collection.collection;
    let command = |name: &str, net, subject, id: Id| {
        let mut cmd = Command::new(crate::binary("tn-app"));
        cmd.env_clear()
            .arg("retained")
            .arg(ops.root.join(name).join("activity"))
            .args([pin(net), pin(subject), id.to_string()]);
        cmd
    };
    let run = |args: &[&str]| -> Result<String> {
        let out = command("phone", network, owner, collection)
            .args(args)
            .output()?;
        ensure!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        Ok(String::from_utf8(out.stdout)?)
    };
    let inventory = run(&["inventory"])?;
    assert!(inventory.contains(&format!("Refreshed {}  age ", view.refreshed)));
    assert!(inventory.contains("Live rights unchecked"));
    assert!(inventory.contains("Archive agreements unknown"));
    assert!(inventory.contains("omitted without replacement false"));
    assert!(inventory.contains(&format!("Last IDS {}", view.route.provider.id)));
    let recipient = format!("Ids:{}", t.route.provider.id);
    let item = format!("Item:{}", Address::of(b"Friday"));
    assert!(inventory.contains(&format!("Possible recipient {recipient}")));
    let filtered = run(&["inventory", "--resource", &item])?;
    assert!(filtered.contains("unresolved 1") && filtered.contains(&recipient));
    assert!(!filtered.contains("SimulatedDesk") && !filtered.contains("Clear token"));
    let time = TUESDAY.to_string();
    let all = run(&["select", &time])?;
    assert!(all.contains("coverage Totals"));
    assert!(all.contains("simulated credits 49  unresolved 1"));
    assert!(all.contains(&format!("accepting IDS {}", t.route.provider.id)));
    let received = t.before[1].accepted_at / DAY * DAY;
    assert!(all.contains(&format!("observed {TUESDAY}  IDS received {received}")));
    let lookup = run(&[
        "select",
        &time,
        "--resource",
        &item,
        "--recipient",
        &recipient,
    ])?;
    assert!(lookup.contains("disclosed {Identifier}"));
    assert!(lookup.contains("simulated credits 0  unresolved 1"));
    assert!(!lookup.contains("SimulatedDesk"));
    assert!(run(&["select", &(TUESDAY + DAY).to_string()])?.contains("coverage Missing"));

    let token = |text: &str| -> Result<String> {
        Ok(text
            .lines()
            .find_map(|l| l.strip_prefix("Clear token "))
            .context("missing clear token")?
            .to_owned())
    };
    let old = token(&inventory)?;
    for mut wrong in [
        command("phone", network, ops.jo.credential(), collection),
        command(
            "phone",
            network,
            Credential {
                key: ops.jo.credential().key,
                ..owner
            },
            collection,
        ),
        command(
            "phone",
            Credential {
                key: ops.jo.credential().key,
                ..network
            },
            owner,
            collection,
        ),
        command("phone", network, owner, Id::new()?),
        command("laptop", network, owner, collection),
    ] {
        let out = wrong.args(["clear", &old]).output()?;
        assert!(!out.status.success() && out.stdout.is_empty());
    }
    let phone = storage(&ops.root, ops, "phone")?;
    {
        let _lock = phone.lock()?;
        assert!(run(&["clear", &old]).is_err());
        // Even a refresh with identical data in the same second is a new save.
        let saved = phone.load::<Vec<u8>>("copy")?.unwrap();
        assert_eq!(saved, serde_json::to_vec(view)?);
        phone.save("copy", &saved)?;
    }
    assert!(run(&["clear", &old]).is_err());
    let current = token(&run(&["inventory"])?)?;
    assert_ne!(old, current);
    assert!(run(&["clear", &current, "--resource", &item]).is_err());
    assert!(run(&["clear", &current])?.contains("Cleared this local review only"));
    assert!(run(&["inventory"]).is_err());
    Ok(())
}

#[then("clearing one disconnected review preserves the other copy, the outbox and a private draft")]
fn disconnected(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let route = destination(ops, t.route);
    for host in [FIRST, SECOND, "network"] {
        ops.stop(host)?;
    }
    let bytes = traffic(ops)?;
    let mut phone = storage(&ops.root, ops, "phone")?;
    let draft = phone.draft(b"letter")?;
    let handle = phone.bind(draft)?;
    let saved = phone.load::<Vec<u8>>("copy")?.unwrap();
    assert!(retained::Copy::decode_for(&saved, ops.jo.credential(), route).is_err());
    let review = retained::Copy::decode_for(&saved, ops.mira.credential(), route)?;
    assert_eq!(review.age(review.refreshed + DAY), Some(DAY));
    check_purchase(&review, t, Coverage::Totals);
    let other = Installation::open(&ops.root.join("phone/activity"))?.scope(
        ops.network.credential(),
        ops.jo.id(),
        "host/activity",
    )?;
    assert!(other.load::<Vec<u8>>("copy")?.is_none());
    let outbox = phone.load::<Vec<u8>>("outbox")?.unwrap();
    offline_review(ops, t, &review)?;
    assert!(phone.load::<Vec<u8>>("copy")?.is_none());
    assert_eq!(phone.read(handle)?, b"letter");
    assert_eq!(phone.load::<Vec<u8>>("outbox")?.unwrap(), outbox);
    let out = Outbox::decode(&stream(ops, t, 1)?, &outbox)?;
    assert_eq!(out.status(), Status::Confirmed);
    let laptop = storage(&ops.root, ops, "laptop")?;
    let second = retained::Copy::decode_for(
        &laptop.load::<Vec<u8>>("copy")?.unwrap(),
        ops.mira.credential(),
        route,
    )?;
    assert_eq!(review.day(TUESDAY), second.day(TUESDAY));
    assert_eq!(review.evidence, second.evidence);
    assert_eq!(traffic(ops)?, bytes);
    Ok(())
}

#[then("the expired reading stays unresolved and the reauthorized station adds one new reading")]
fn station(w: &mut World) -> Result<()> {
    let (ops, t) = trial(w);
    let route = destination(ops, t.route);
    let actor = &t.writers[0].actor;
    let original = saved(ops, 0, 1)?;
    let end = t.before[0].accepted_at + t.policy.retry_seconds;
    if let Some(wait) = (end + 1).checked_sub(types::now()?) {
        thread::sleep(std::time::Duration::from_secs(wait));
    }
    assert!(
        recover(ops, &original)
            .unwrap_err()
            .to_string()
            .contains("unresolved")
    );
    let ncs = Ncs::at(
        &ops.root.join("network/providers"),
        ops.network.credential(),
    );
    ncs.bootstrap(&ops.network, actor.id(), route.provider.id)?;
    let mut station = open(ops, actor, route, &["Append"])?;
    let stale = ops.mira.sign(Batch {
        route,
        ..original.body
    })?;
    assert!(refused(append(&mut station, &stale)).contains("authorized"));
    let approval = grant(ops, actor, route)?;
    let (grant, terms) = approval
        .body
        .validate_grant(ops.mira.credential(), ops.network.credential())?;
    let key = crypto::random()?;
    let mut signer = ContributionSigner::new(
        &ops.mira,
        route.pin(ops.network.credential())?,
        &t.policy,
        &approval,
        actor.credential(),
        t.inner,
        &key,
    )?;
    let values = t.values(0, 3)?;
    let observation = Observation::prepare(
        actor,
        route,
        grant.reference()?,
        terms.stream,
        1,
        t.inner,
        &values,
    )?;
    let signed = signer.seal(types::now()?, &observation, &values)?;
    let receipt = append(&mut station, &signed)?;
    let result = page(ops, route, 0)?;
    assert!(result.omitted);
    assert_eq!(result.entries.len(), 2);
    assert_eq!(result.entries[0], t.before[1]);
    assert_eq!(result.entries[1].receipt, receipt);
    assert_eq!(signer.open(&result.entries[1].batch)?, values);
    Ok(())
}
