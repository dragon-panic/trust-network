//! Run the same interrupted edit and signed desk decision under three
//! recording policies. All providers use local FIFOs in this disposable lab.
use super::*;
use crate::{resource_operators::SECOND, tn::notes::discard_reply};
use anyhow::Context;
use local_storage::{Installation, Space};
use std::{fs, path::Path};
use trust_network::{
    Address, Statement,
    activity::{
        Capture, Claim, Detail, Evidence, Guest, Operation, Outcome, Recipient, Scope, Snapshot,
        Source,
        offline::{Filter, ReviewCopy},
    },
    activity_sync::{self, Cache, Outbox, Status, Stream},
    resources::{Content, Record, Submission},
};

const NOTE: &str = "personal/note/1";

fn save(ops: &Operators, request: &Submission) -> Result<Snapshot> {
    let capture = Capture::new(Source::Desktop, 64);
    let trace = capture.action(
        Some(Guest::Notes),
        Operation::Save,
        Some(ops.network.id()),
        Some(ops.mira.id()),
    );
    let prior = ops.evidence()?.len();
    discard_reply(ops, &ops.mira, request, &trace, None)?;
    let mut route = ops
        .authority
        .open_collection(&ops.mira, request.record.body.item.collection)?;
    assert_eq!(route.revision(), request.assignment_revision);
    let mut client = route.client();
    let accepted = client.read(request.record.body.item, NOTE)?;
    assert_eq!(accepted.record, request.record);
    let retry = client
        .observed(&trace)
        .submit(request.assignment_revision, request.record.clone())?;
    assert_eq!(retry.digest, accepted.receipt.body.record);
    trace.finish(Outcome::Acknowledged);
    let visits = ops.evidence()?;
    assert_eq!(
        visits[prior..]
            .iter()
            .filter(|v| v.ok && v.operation == "Submit")
            .count(),
        2
    );
    let report = capture.snapshot();
    let proposed = Detail::Proposed {
        revision: 2,
        digest: retry.digest,
    };
    assert_eq!(
        report
            .events
            .iter()
            .filter(|e| e.detail == proposed)
            .count(),
        2
    );
    assert!(
        report
            .events
            .iter()
            .any(|e| e.detail == Detail::Outcome(Outcome::Unknown))
    );
    Ok(report)
}

#[derive(serde::Serialize)]
struct Purchase {
    order: Id,
    customer: Id,
    credits: u64,
}
impl Statement for Purchase {
    const SCHEMA: &'static str = "trial/parts-purchase/1";
}

// The phone learns the cost from a signed simulated desk decision.
pub(super) fn purchase(ops: &Operators) -> Result<Snapshot> {
    let desk = Wallet::new()?;
    let order = Id::new()?;
    let receipt = desk.sign(Purchase {
        order,
        customer: ops.mira.id(),
        credits: 49,
    })?;
    let capture = Capture::new(Source::Desktop, 32);
    let trace = capture.action(
        Some(Guest::Panels),
        Operation::OrderStatus,
        Some(ops.network.id()),
        Some(ops.mira.id()),
    );
    let check = trace.attempt(
        Operation::Purchase,
        Recipient::SimulatedDesk(desk.id()),
        Scope::order(order),
    );
    receipt.verify(desk.credential())?;
    assert_eq!(
        (receipt.body.customer, receipt.body.order),
        (ops.mira.id(), order)
    );
    check.trust(Claim::Receipt, Evidence::SupplierSignature);
    check.charge(receipt.body.credits);
    check.finish(Outcome::Acknowledged);
    trace.finish(Outcome::Recovered);
    Ok(capture.snapshot())
}

pub(super) fn storage(root: &Path, ops: &Operators, device: &str) -> Result<Space> {
    Installation::open(&root.join(device).join("activity"))?.scope(
        ops.network.credential(),
        ops.mira.id(),
        "host/activity",
    )
}

struct Producer {
    actor: Wallet,
    stream: Stream,
    space: Space,
}

impl Producer {
    fn queue(&self, report: &Snapshot) -> Result<()> {
        let _lock = self.space.lock()?;
        let mut q = Outbox::new(&self.stream, 1)?;
        q.enqueue(&self.actor, report)?;
        assert_eq!(q.status(), Status::AwaitingSignature);
        let pending = q.encode()?;
        self.space.save("outbox", &pending)?;
        assert!(
            q.enqueue(&self.actor, report)
                .unwrap_err()
                .to_string()
                .contains("full")
        );
        assert_eq!(q.encode()?, pending);
        Ok(())
    }

    fn reload(&self) -> Result<Outbox> {
        Outbox::decode(
            &self.stream,
            &self
                .space
                .load::<Vec<u8>>("outbox")?
                .context("missing outbox")?,
        )
    }

    fn deliver(&self, mut sender: RoutedContributions, signed: Signed<Batch>) -> Result<()> {
        let _lock = self.space.lock()?;
        let mut q = self.reload()?;
        assert!(q.signed(self.actor.sign(signed.body.clone())?).is_err());
        q.signed(signed)?;
        assert_eq!(q.status(), Status::AwaitingDelivery);
        self.space.save("outbox", &q.encode()?)?;
        let original = q.attempt(types::now()?)?;
        self.space.save("outbox", &q.encode()?)?;
        // A crash after acceptance, before checkpointing the reply.
        let accepted = append(&mut sender, &original)?;
        drop(q);
        let mut retry = self.reload()?;
        assert_eq!(retry.status(), Status::Unknown);
        let exact = retry.attempt(types::now()?)?;
        self.space.save("outbox", &retry.encode()?)?;
        assert_eq!(exact, original);
        let receipt = append(&mut sender, &exact)?;
        assert_eq!(receipt, accepted);
        retry.confirm(&receipt)?;
        self.space.save("outbox", &retry.encode()?)?;
        assert_eq!(self.reload()?.status(), Status::Confirmed);
        Ok(())
    }
}

// Keep the owner configuration and decryption keys out of each producer.
struct Approval {
    producer: trust_network::Credential,
    grant: Signed<Change>,
    key: [u8; 32],
    stream: Stream,
}

fn issue(
    owner: &Wallet,
    network: trust_network::Credential,
    issued: &Space,
    policy: &Policy,
    w: &Approval,
    request: &[u8],
) -> Result<Signed<Batch>> {
    let mut signer = ContributionSigner::new(
        owner,
        w.grant.body.route.pin(network)?,
        policy,
        &w.grant,
        w.producer,
        activity_sync::SCHEMA,
        &w.key,
    )?;
    let batch = activity_sync::sign(types::now()?, &mut signer, request)?;
    issued.save(&w.producer.id.to_string(), &batch)?;
    Ok(batch)
}

fn sync(ops: &Operators, route: Route, devices: &[Approval]) -> Result<ReviewCopy> {
    let mut reader = readers::follow(ops, &ops.jo, route)?;
    let mut cache = Cache::new(route.pin(ops.network.credential())?, ops.mira.credential())?;
    let mut through = None;
    for _ in 0..2 {
        let mut after = None;
        for (i, p) in devices.iter().enumerate() {
            let page = readers::read(&mut reader, None, after, through)?;
            through = Some(page.through);
            after = page.next;
            assert_eq!(after.is_some(), i + 1 < devices.len());
            assert_eq!(page.entries.len(), 1);
            let delivery = &page.entries[0];
            cache.import(
                &p.stream,
                &p.key,
                &delivery.batch,
                &delivery.receipt,
                |_| true,
            )?;
        }
    }
    let cutoff = through.context("missing cutoff")?;
    assert!(
        readers::poll(&mut reader, None, Some(cutoff))?
            .digests
            .is_empty()
    );
    Ok(cache.review(cutoff.0, vec![]))
}

pub(super) fn traffic(ops: &Operators) -> Result<u64> {
    fs::read_to_string(ops.root.join("traffic"))?
        .lines()
        .filter(|l| l.starts_with("operator_bytes "))
        .map(|l| Ok(l.split_whitespace().last().unwrap().parse::<u64>()?))
        .sum()
}

fn run(root: &Path, mode: &str) -> Result<()> {
    let hosted = mode == "hosted";
    let durable = mode != "session";
    let services = if hosted { "operator" } else { "laptop" };
    let mut ops = Operators::new(&root.join(services))?;
    ops.enable_evidence()?;
    let notes = Collection::named(ops.mira.id(), "notes");
    ops.define(&ops.mira, notes, vec![NOTE.into()], FIRST)?;
    let item = notes.item(Address::of(b"Friday"));
    let note = |revision, value: &str| {
        ops.mira.sign(Record {
            item,
            revision,
            schema: NOTE.into(),
            content: Content::Value(value.as_bytes().to_vec()),
        })
    };
    let mut link = ops.authority.open_collection(&ops.mira, notes)?;
    let revision = link.revision();
    link.client().submit(revision, note(1, "Friday")?)?;
    drop(link);
    let request = Submission {
        provider: ops.locator(FIRST).ids.id,
        assignment_revision: revision,
        expected_revision: 1,
        record: note(2, "Meet by the gate")?,
    };
    let pending = root.join("pending");
    store::install_or_compare(&pending, &serde_json::to_vec(&request)?)?;
    let baseline = traffic(&ops)?;
    let policy = Policy {
        capacity: 9,
        retry_seconds: 3600,
        schema: private::SCHEMA.into(),
    };
    let mut devices = vec![];
    let mut approvals = vec![];
    let route = if durable {
        let route = define_at(&ops, "activity", &policy, SECOND)?;
        let recipient = crypto::EphemeralKey::from_seed(&crypto::random()?)?.public;
        for device in ["laptop", "phone"]
            .into_iter()
            .take(1 + usize::from(hosted))
        {
            let writer = enroll(&ops, route, &recipient, 2 + devices.len() as u64)?;
            let stream = Stream::new(
                route.pin(ops.network.credential())?,
                ops.mira.credential(),
                writer.actor.credential(),
                &policy,
                &writer.approval,
            )?;
            approvals.push(Approval {
                producer: writer.actor.credential(),
                grant: writer.approval,
                key: writer.key,
                stream: stream.clone(),
            });
            devices.push(Producer {
                actor: writer.actor,
                stream,
                space: storage(root, &ops, device)?,
            });
        }
        readers::share(&ops, route, &ops.jo, None, true)?;
        ops.stop(SECOND)?;
        assert!(readers::follow(&ops, &ops.jo, route).is_err());
        Some(route)
    } else {
        None
    };
    let before = traffic(&ops)?;
    let desk = purchase(&ops)?;
    let edit = save(&ops, &store::load(&pending)?)?;
    let cost = traffic(&ops)? - before;
    let mut combined = edit.clone();
    combined.events.extend_from_slice(&desk.events);
    let filter = Filter::new(ops.network.id(), ops.mira.id());
    let session = filter.summarize(&combined)?;
    if let Some(route) = route {
        devices[0].queue(if hosted { &edit } else { &combined })?;
        if hosted {
            devices[1].queue(&desk)?;
        }
        let vault = storage(root, &ops, "signer")?;
        let issued: Vec<_> = devices
            .iter()
            .zip(&approvals)
            .map(|(p, w)| {
                issue(
                    &ops.mira,
                    ops.network.credential(),
                    &vault,
                    &policy,
                    w,
                    &p.reload()?.signing_request()?,
                )
            })
            .collect::<Result<_>>()?;
        ops.start(SECOND)?;
        for (producer, batch) in devices.iter().zip(issued) {
            producer.deliver(open(&ops, &producer.actor, route, &["Append"])?, batch)?;
        }
        assert_eq!(page(&ops, route, 0)?.entries.len(), devices.len());
        for device in &devices {
            let mut writer = readers::follow(&ops, &device.actor, route)?;
            refused(readers::read(&mut writer, None, None, None));
            let copy = sync(&ops, route, &approvals)?;
            device.space.save("copy", &serde_json::to_vec(&copy)?)?;
        }
        ops.stop(SECOND)?;
    }
    ops.stop(FIRST)?;
    ops.stop("network")?;
    let disconnected = traffic(&ops)?;
    let extra = disconnected - baseline - cost;
    assert_eq!(extra > 0, durable);
    println!(
        "{mode}  {cost} save bytes  {extra} recording bytes incl. setup, outage and retries  {} accepted batches  0 recording credits",
        devices.len()
    );

    let mut offline = vec![];
    for device in ["laptop", "phone"].into_iter().take(devices.len()) {
        let space = storage(root, &ops, device)?;
        let copy = ReviewCopy::decode(
            &space
                .load::<Vec<u8>>("copy")?
                .context("missing protected copy")?,
        )?;
        let summary = filter.summarize_copy(&copy)?;
        assert_eq!(summary.totals, session.totals);
        assert_eq!(summary.coverage.devices.len(), 2);
        offline.push(summary);
    }
    assert_eq!(traffic(&ops)?, disconnected);
    offline.push(session);
    store::save(&root.join("results"), &offline)
}

#[when("Mira repeats the work with session recording, laptop storage and a hosted two-device log")]
fn repeat(w: &mut World) -> Result<()> {
    for mode in ["session", "local", "hosted"] {
        run(&w.temp.0.join(mode), mode).with_context(|| format!("recording policy {mode}"))?;
    }
    Ok(())
}

fn results(w: &World, mode: &str) -> Result<Vec<serde_json::Value>> {
    store::load(&w.temp.0.join(mode).join("results"))
}

#[then(
    "every offline review counts two save attempts, one accepted edit and one 49 credit purchase"
)]
fn compare(w: &mut World) -> Result<()> {
    let session = results(w, "session")?;
    assert_eq!(session.len(), 1);
    let expected = &session[0]["totals"];
    assert_eq!(expected["actions"], 2);
    assert_eq!(expected["sent"], 2);
    assert_eq!(expected["accepted"], 1);
    assert_eq!(expected["simulated_credits"], 49);
    for mode in ["session", "local", "hosted"] {
        for summary in results(w, mode)? {
            assert_eq!(&summary["totals"], expected);
            assert_eq!(summary["charges"].as_array().unwrap().len(), 1);
            assert_eq!(summary["accepted"].as_array().unwrap().len(), 1);
            assert_eq!(summary["unresolved"], serde_json::json!([]));
        }
    }
    Ok(())
}

#[then("the hosted readers agree after repeated synchronization without another call")]
fn same(w: &mut World) -> Result<()> {
    let copies = results(w, "hosted")?;
    assert_eq!(copies.len(), 3);
    assert_eq!(copies[0], copies[1]);
    assert!(copies[0]["coverage"]["through"].is_string());
    assert!(copies[2]["coverage"]["through"].is_null());
    Ok(())
}
