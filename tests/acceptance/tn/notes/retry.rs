//! Drop exactly one encrypted reply between the provider and the SDK.
//! The client must learn the outcome independently after a provider restart.
use super::{NOTES, SCHEMA, path, refused};
use crate::{
    World,
    resource_operators::{FIRST, Operators},
    tn::tn,
};
use anyhow::{Context, Result, ensure};
use cucumber::{given, then, when};
use serde::{Deserialize, Serialize};
use std::io::{self, Read};
use trust_network::{
    Address, Channel, ConnectionMethod, Credential, ResourceClient, Wallet,
    activity::{Capture, Detail, Operation, Outcome, Review, Snapshot, Source, Trace},
    profiles,
    resources::{
        Change, Collection, Content, Cursor, Exact, Notice, Record, Request, Submission, Target,
    },
};

#[derive(Serialize, Deserialize)]
struct Pending {
    destination: Credential,
    request: Submission,
    cursor: Cursor,
}

fn pending(w: &World) -> Result<Pending> {
    store::load(&w.temp.0.join("pending.json"))
}

// Count calls at the SDK boundary independently of the participant's observer.
fn submit(
    network: Credential,
    destination: Credential,
    channel: &mut Channel<impl Read, impl io::Write>,
    saved: &Submission,
    trace: &Trace,
) -> Result<Exact> {
    let mut attempts = 0;
    let result = ResourceClient::with_dispatch(network, destination, |request, sent| {
        attempts += 1;
        let Request::Submit(actual) = &request else {
            panic!("unexpected SDK request");
        };
        assert_eq!(actual.as_ref(), saved);
        channel.call_with_dispatch(request.pattern(), &request, sent)
    })
    .observed(trace)
    .submit(saved.assignment_revision, saved.record.clone());
    assert_eq!(attempts, 1);
    result
}

// The transport hands over the signed welcome, then loses the next packet
// without giving the SDK even the first byte of the service reply.
struct LoseReply<'a, R> {
    input: R,
    armed: &'a std::cell::Cell<bool>,
    discarded: bool,
}

impl<R: Read> Read for LoseReply<'_, R> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        if self.armed.get() {
            let packet = transport::packet(&mut self.input).map_err(io::Error::other)?;
            self.discarded = packet.is_some();
            return Ok(0);
        }
        self.input.read(bytes)
    }
}

fn stream(ops: &Operators) -> Result<transport::endpoint::Stream> {
    let locator = ops.locator(FIRST);
    transport::routes::Policy::Local(&[]).open(
        locator.ids,
        profiles::IDS,
        &ConnectionMethod::decode(&locator.access_point)?,
        ops.authority.delivery(),
    )
}

#[given("the confined worker reads Friday at revision one")]
fn original(w: &mut World) -> Result<()> {
    let note = tn(&w.temp.0, &["get", "--confined", &path("Friday")])?;
    assert_eq!(note["revision"], 1);
    assert_eq!(note["value"], NOTES[0].1);
    Ok(())
}

#[given(regex = r"^the SDK caller has activity recording (on|off)$")]
fn recording(w: &mut World, mode: String) {
    if mode == "on" {
        let ops = w.operators.as_ref().unwrap();
        let capture = Capture::new(Source::SdkTrial, 64);
        let trace = capture.action(
            None,
            Operation::Save,
            Some(ops.authority.issuer.id),
            Some(ops.mira.id()),
        );
        w.friday = Some((capture, trace));
    }
}

fn observer(w: &World) -> Trace {
    w.friday
        .as_ref()
        .map(|(_, t)| t.clone())
        .unwrap_or_default()
}

#[when("the reply to Friday's signed second revision disappears in transit")]
fn lose_reply(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let collection = Collection::named(ops.mira.id(), "notes");
    let item = collection.item(Address::of(b"Friday"));
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    let destination = route
        .resolution()
        .body
        .assignment
        .as_ref()
        .unwrap()
        .locator
        .ids;
    assert_eq!(destination, ops.locator(FIRST).ids);
    let cursor = route.client().snapshot(Target::Item(item))?.cursor;
    let request = Submission {
        provider: destination.id,
        assignment_revision: route.revision(),
        expected_revision: 1,
        record: ops.mira.sign(Record {
            item,
            schema: SCHEMA.into(),
            revision: 2,
            content: Content::Value(b"Meet by the gate".to_vec()),
        })?,
    };
    drop(route);
    store::install_or_compare(
        &w.temp.0.join("pending.json"),
        &serde_json::to_vec(&Pending {
            destination,
            request: request.clone(),
            cursor,
        })?,
    )?;

    discard_reply(ops, &ops.mira, &request, &observer(w), None)
}

pub(crate) fn discard_reply(
    ops: &Operators,
    actor: &Wallet,
    request: &Submission,
    trace: &Trace,
    limit: Option<&trust_network::authorization::CircuitLimit>,
) -> Result<()> {
    discard_reply_on(stream(ops)?, ops, actor, request, trace, limit)
}

pub(crate) fn discard_reply_on(
    stream: transport::endpoint::Stream,
    ops: &Operators,
    actor: &Wallet,
    request: &Submission,
    trace: &Trace,
    limit: Option<&trust_network::authorization::CircuitLimit>,
) -> Result<()> {
    let destination = ops.locator(FIRST).ids;
    let (input, output) = stream.split();
    let armed = std::cell::Cell::new(false);
    let mut link = LoseReply {
        input,
        armed: &armed,
        discarded: false,
    };
    let network = ops.authority.issuer;
    let opening = if limit.is_some() {
        trust_network::Opening::restricted(network, actor, destination, profiles::IDS)?
    } else {
        trust_network::Opening::begin(network, actor, destination, profiles::IDS)?
    };
    let mut channel = Channel::open_with_dispatch(&mut link, output, opening, limit, || {}, || {})?;
    armed.set(true);
    let result = submit(network, destination, &mut channel, request, trace);
    let error = result.unwrap_err();
    assert_eq!(
        error
            .downcast_ref::<io::Error>()
            .context("expected transport loss")?
            .kind(),
        io::ErrorKind::UnexpectedEof
    );
    drop(channel);
    assert!(link.discarded);
    Ok(())
}

#[when("the provider restarts before the client recovers the outcome")]
fn restart(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    ops.stop(FIRST)?;
    ops.start(FIRST)
}

fn retry(ops: &Operators, actor: &Wallet, pending: &Pending, trace: &Trace) -> Result<Exact> {
    let (input, output) = stream(ops)?.split();
    let network = ops.authority.issuer;
    let mut channel = Channel::connect(
        input,
        output,
        network,
        actor,
        pending.destination,
        profiles::IDS,
    )?;
    let request = &pending.request;
    ensure!(
        request.provider == pending.destination.id
            && request.expected_revision + 1 == request.record.body.revision,
        "inconsistent pending submission"
    );
    submit(network, pending.destination, &mut channel, request, trace)
}

#[then("only an authorized retry returns the original signed reference")]
fn recover(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let proposal = pending(w)?;
    let record = &proposal.request.record;
    let item = record.body.item;
    let mut route =
        ops.authority
            .open_collection_at(&ops.mira, item.collection, Some(proposal.destination))?;
    assert_eq!(route.revision(), proposal.request.assignment_revision);
    // Check the actual committed bytes and acceptance *before* any retry.
    let before = route.client().read(item, SCHEMA)?;
    assert_eq!(before.record, *record);
    refused(
        retry(ops, &ops.jo, &proposal, &Trace::default()),
        "resource permission denied",
    );
    let accepted = retry(ops, &ops.mira, &proposal, &observer(w))?;
    accepted.verify(record, ops.mira.credential())?;
    assert_eq!(accepted.digest, before.receipt.body.record);
    if let Some((capture, trace)) = &w.friday {
        trace.finish(Outcome::Acknowledged);
        let bytes = capture.snapshot().encode()?;
        let snapshot = Snapshot::decode(&bytes)?;
        let mut review = Review::default();
        review.import(&snapshot)?;
        review.import(&snapshot)?;
        let totals = review.totals(|e| e.operation == Operation::Submit);
        assert_eq!((totals.attempts, totals.sent, totals.accepted), (2, 2, 1));
        let proposals = review
            .events()
            .filter(|e| {
                e.detail
                    == Detail::Proposed {
                        revision: 2,
                        digest: accepted.digest,
                    }
            })
            .count();
        assert_eq!(proposals, 2);
        assert!(
            review
                .events()
                .any(|e| e.detail == Detail::Outcome(Outcome::Unknown))
        );
        assert!(!String::from_utf8(bytes)?.contains("Meet by the gate"));
    }
    assert_eq!(route.client().read(item, SCHEMA)?, before);
    Ok(())
}

#[then("different text at revision two conflicts and Friday has one change notice")]
fn conflict(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let mut proposal = pending(w)?;
    let record = &mut proposal.request.record;
    let item = record.body.item;
    let original = record.clone();
    record.body.content = Content::Value(b"Late change".to_vec());
    *record = ops.mira.sign(record.body.clone())?;
    refused(
        retry(ops, &ops.mira, &proposal, &Trace::default()),
        "revision conflict",
    );
    let mut route = ops.authority.open_collection(&ops.mira, item.collection)?;
    let mut client = route.client();
    let target = Target::Item(item);
    let changes = client.poll(target, proposal.cursor)?;
    assert_eq!(
        changes.notices,
        [Notice {
            item,
            revision: 2,
            change: Change::Replaced
        }]
    );
    assert!(client.poll(target, changes.cursor)?.notices.is_empty());
    assert_eq!(client.read(item, SCHEMA)?.record, original);
    Ok(())
}

const REVISED: &[u8] = b"Friday at the red gate";

#[when("Mira saves a revised Friday note through an observed collection client")]
fn inspect_revision(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let collection = Collection::named(ops.mira.id(), "notes");
    let item = collection.item(Address::of(b"Friday"));
    let capture = Capture::new(Source::SdkTrial, 64);
    let trace = capture
        .action(
            None,
            Operation::Save,
            Some(ops.authority.issuer.id),
            Some(ops.mira.id()),
        )
        .with_page(12);
    let mut route = ops.authority.open_collection(&ops.mira, collection)?;
    let assignment = route.revision();
    let mut client = route.client().observed(&trace);
    let previous = client.read(item, SCHEMA)?;
    let edit = ops.mira.sign(Record {
        item,
        schema: SCHEMA.into(),
        revision: previous.record.body.revision + 1,
        content: Content::Value(REVISED.to_vec()),
    })?;
    client.submit(assignment, edit)?;
    trace.finish(Outcome::Acknowledged);
    w.friday = Some((capture, trace));
    Ok(())
}

#[then("inspection shows the reader, signer, schema and two measured exchanges")]
fn observed_exchanges(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let (capture, trace) = w.friday.as_ref().unwrap();
    let (snapshot, details) = capture.inspect();
    let calls: Vec<_> = snapshot
        .events
        .iter()
        .filter(|e| e.detail == Detail::Attempted)
        .collect();
    assert_eq!(
        calls.iter().map(|e| e.operation).collect::<Vec<_>>(),
        [Operation::Read, Operation::Submit]
    );
    for call in calls {
        assert_eq!(trace.action_id(), Some((call.session, call.action)));
        let info = &details[&call.sequence];
        assert_eq!(info.page, Some(12));
        assert_eq!(info.actor, Some(ops.mira.id()));
        assert_eq!(info.signer, Some(ops.mira.id()));
        assert_eq!(info.schema.as_deref(), Some(SCHEMA));
        assert_eq!(
            info.acceptor,
            (call.operation == Operation::Read).then_some(ops.locator(FIRST).ids.id)
        );
        assert!(info.sent_bytes.unwrap() > 0 && info.received_bytes.unwrap() > 0);
        assert!(info.sent_after.unwrap() <= info.received_after.unwrap());
        assert!(info.received_after.unwrap() <= info.verified_after.unwrap());
        assert!(info.verified_after.unwrap() <= info.elapsed && !info.pending);
    }
    Ok(())
}

#[then("the provider holds the inspected revision and the activity report omits the letter")]
fn check_revision(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let collection = Collection::named(ops.mira.id(), "notes");
    let item = collection.item(Address::of(b"Friday"));
    let stored = ops
        .authority
        .open_collection(&ops.mira, collection)?
        .client()
        .read(item, SCHEMA)?;
    assert_eq!(stored.record.body.content, Content::Value(REVISED.to_vec()));
    let report = w.friday.as_ref().unwrap().0.snapshot();
    let accepted: Vec<_> = report
        .events
        .iter()
        .filter_map(|e| match e.detail {
            Detail::Accepted { revision, digest } => Some((revision, digest)),
            _ => None,
        })
        .collect();
    assert_eq!(accepted, [(2, stored.receipt.body.record)]);
    let encoded = String::from_utf8(report.encode()?)?;
    assert!(!encoded.contains(std::str::from_utf8(REVISED)?) && !encoded.contains("sent_bytes"));
    Ok(())
}
