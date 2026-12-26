use super::*;
use anyhow::Result;
use crypto::Wallet;
use protocol::{
    Opening, Pattern, Session, Welcome,
    resolution::{Assignment, Locator, Lookup, Resolution},
    resources::{Acceptance, Collection, Content, Data, Record, Reply, Stored},
};

#[test]
fn in_flight_details_stop_with_the_last_handle_and_expire_with_the_start() {
    let capture = Capture::new(Source::Desktop, 3);
    let trace = capture
        .action(None, Operation::Save, None, None)
        .with_page(73);
    let attempt = trace.attempt(Operation::Submit, Recipient::Local, Scope::Unknown);
    let other = attempt.clone();
    drop(attempt);
    let (_, live) = capture.inspect();
    assert!(live[&1].pending && live[&2].pending);
    assert_eq!(live[&2].page, Some(73));
    drop(other);
    let (_, done) = capture.inspect();
    assert!(!done[&2].pending);
    assert!(done[&2].elapsed >= live[&2].elapsed);
    assert_eq!(capture.inspect().1[&2], done[&2]);
    trace.finish(Outcome::Unknown);
    assert!(!capture.inspect().1[&1].pending);

    let next = capture
        .action(None, Operation::Save, None, None)
        .with_page(74);
    let latest = next.attempt(Operation::Submit, Recipient::Local, Scope::Unknown);
    let (snapshot, details) = capture.inspect();
    assert_eq!(snapshot.truncated, 2);
    assert_eq!(details.keys().copied().collect::<Vec<_>>(), [4, 5]);
    assert_eq!(details[&5].page, Some(74));
    latest.sent_frame(123, Category::Record);
    latest.finish(Outcome::Unknown);
    let (_, details) = capture.inspect();
    assert!(!details[&5].pending);
    assert_eq!(details[&5].sent_bytes, Some(123));
    assert_eq!(details[&5].received_bytes, None);
    assert_eq!(details[&5].verified_after, None);
    next.finish(Outcome::Unknown);
    assert!(capture.inspect().1.is_empty());
}

#[test]
fn read_and_submit_measure_actual_frames_without_exporting_details() -> Result<()> {
    let owner = Wallet::new()?;
    let ids = Wallet::new()?;
    let network = Wallet::new()?;
    let collection = Collection::named(owner.id(), "notes");
    let item = collection.item(Address::of(b"test key"));
    let schema = "personal/note/1";
    let record = owner.sign(Record {
        item,
        schema: schema.into(),
        revision: 1,
        content: Content::Value(b"private letter".to_vec()),
    })?;
    let exact = Record::verify(&record, owner.credential(), item, schema)?;
    let lookup = Lookup::new(owner.id(), Some(collection.collection))?;
    let resolution = network.sign(Resolution {
        request: lookup.reference()?,
        credential: owner.credential(),
        credential_revision: 1,
        assignment: Some(Assignment {
            collection: collection.collection,
            locator: Locator {
                ids: ids.credential(),
                access_point: "test".into(),
            },
            revision: 1,
        }),
        service_revision: 0,
        services: Vec::new(),
    })?;
    let receipt = ids.sign(Acceptance {
        record: exact.digest,
        resolution: resolution.reference()?,
    })?;
    let read = Reply::Item {
        metadata: Box::new(Stored {
            record: record.clone(),
            lookup,
            resolution,
            receipt,
        }),
        data: Data::ByteStream,
        tracker_v1: None,
    };

    let actor = Wallet::new()?;
    let opening = Opening::begin(
        network.credential(),
        &actor,
        ids.credential(),
        protocol::profiles::IDS,
    )?;
    let key = crypto::random()?;
    let server = Session::server(Id::new()?, key);
    let welcome = ids.sign(Welcome {
        request: opening.request.reference()?,
        circuit: server.id(),
        sealed_key: crypto::deliver_key(&opening.request.body.recipient, &key)?,
    })?;
    let mut input = Vec::new();
    transport::send(&mut input, &serde_json::to_vec(&Ok::<_, String>(welcome))?)?;
    let mut replies = Vec::new();
    for (i, pattern, reply) in [
        (1, Pattern::Query, read.clone()),
        (2, Pattern::Query, read),
        (3, Pattern::Command, Reply::Committed(exact.clone())),
    ] {
        let start = input.len();
        transport::send(
            &mut input,
            &server.reply(i, pattern, Ok::<_, String>(reply))?,
        )?;
        replies.push(input.len() - start);
    }

    let capture = Capture::new(Source::Desktop, 64);
    let trace = capture
        .action(
            Some(Guest::Notes),
            Operation::Save,
            Some(network.id()),
            Some(owner.id()),
        )
        .with_page(984271);
    let mut output = Vec::new();
    {
        let mut channel = transport::Channel::open_with_dispatch(
            input.as_slice(),
            &mut output,
            opening,
            None,
            || {},
            || {},
        )?;
        let mut client =
            crate::resource_channel(network.credential(), ids.credential(), &mut channel)
                .observed(&trace);
        assert!(client.read(item, "wrong/1").is_err());
        client.read(item, schema)?;
        client.submit(1, record.clone())?;
        assert!(client.submit(1, record).is_err()); // EOF after sending
    }
    trace.finish(Outcome::Unknown);
    let (snapshot, details) = capture.inspect();
    let mut wire = output.as_slice();
    transport::packet(&mut wire)?.unwrap(); // Introduction
    let attempts: Vec<_> = snapshot
        .events
        .iter()
        .filter(|e| e.detail == Detail::Attempted)
        .map(|e| &details[&e.sequence])
        .collect();
    assert_eq!(attempts.len(), 4);
    for (index, info) in attempts.iter().enumerate() {
        assert_eq!(info.page, Some(984271));
        assert_eq!(info.actor, Some(actor.id()));
        assert!(!info.pending);
        let before = wire.len();
        transport::packet(&mut wire)?.unwrap();
        assert_eq!(info.sent_bytes, Some(before - wire.len()));
        assert_eq!(info.received_bytes, replies.get(index).copied());
        assert!(info.sent_after.unwrap() <= info.elapsed);
        if index < 3 {
            assert!(info.sent_after.unwrap() <= info.received_after.unwrap());
        }
        if matches!(index, 1 | 2) {
            assert!(info.received_after.unwrap() <= info.verified_after.unwrap());
            assert!(info.verified_after.unwrap() <= info.elapsed);
        } else {
            assert!(info.verified_after.is_none());
        }
        if index == 0 {
            assert!(info.signer.is_none() && info.schema.is_none());
        } else {
            assert_eq!(info.signer, Some(owner.id()));
            assert_eq!(info.schema.as_deref(), Some(schema));
        }
        assert_eq!(info.acceptor, (index == 1).then_some(ids.id()));
    }
    assert!(wire.is_empty());
    let report = String::from_utf8(snapshot.encode()?)?;
    assert!(!report.contains(&serde_json::to_string(&actor.id())?));
    for private in [
        schema,
        "sent_bytes",
        "\"page\"",
        "verified_after",
        "private letter",
    ] {
        assert!(!report.contains(private));
    }
    assert_eq!(capture.snapshot(), snapshot);
    Ok(())
}
