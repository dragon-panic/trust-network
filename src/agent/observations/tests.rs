use super::*;
use crate::{
    Address, Id, Wallet,
    activity::{Detail, Guest, Snapshot},
    agent::verified,
    resources::{Collection, Content, Record},
};
use std::io::{self, Cursor};

struct Connection(Cursor<Vec<u8>>);
impl Read for Connection {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        self.0.read(dst)
    }
}
impl Write for Connection {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn only_a_verified_record_signature_acknowledges_the_attempt() -> Result<()> {
    let owner = Wallet::new()?;
    let record = Record {
        item: Collection::named(owner.id(), "notes").item(Address::of(b"Friday")),
        schema: "private/note/1".into(),
        revision: 2,
        content: Content::Value(b"letter for Friday".to_vec()),
    };
    let signature = owner.sign(record.clone())?.signature;
    let handle = Id::new()?;
    let request = || -> Result<_> {
        Ok(Request::SignAs {
            handle,
            schema: Record::SCHEMA.into(),
            body: serde_json::to_string(&record)?,
        })
    };
    let call = |trace: &Trace, response: Option<Response>| {
        exchange(
            trace,
            || {
                let mut bytes = vec![];
                if let Some(reply) = response {
                    transport::send(&mut bytes, &serde_json::to_vec(&reply)?)?;
                }
                Ok(Connection(Cursor::new(bytes)))
            },
            request()?,
            |reply| verified(owner.credential(), record.clone(), reply),
        )
    };
    let capture = Capture::new(Source::Desktop, 64);
    let trace = capture.action(Some(Guest::Notes), Operation::Save, None, Some(owner.id()));
    let good = || Some(Ok(Reply::Signature(signature.clone())));
    assert!(call(&trace, Some(Err("/private/untrusted-error".into()))).is_err());
    assert!(call(&trace, None).is_err());
    let wrong = owner.sign(Record {
        revision: 3,
        ..record.clone()
    })?;
    assert!(call(&trace, Some(Ok(Reply::Signature(wrong.signature)))).is_err());
    assert_eq!(call(&trace, good())?.1.body, record);
    let view = capture.snapshot();
    let encoded = view.encode()?;
    assert_eq!(Snapshot::decode(&encoded)?, view);
    let text = String::from_utf8(encoded)?;
    for private in [
        "untrusted-error".into(),
        record.schema.clone(),
        serde_json::to_string(&handle)?,
        serde_json::to_string(&record.item.key)?,
        serde_json::to_string(&record.content)?,
        serde_json::to_string(&signature)?,
        serde_json::to_string(&owner.credential().key)?,
    ] {
        assert!(!text.contains(&private));
    }
    let events = &view.events[1..];
    assert!(events.iter().all(|e| e.operation == Operation::SignRecord
        && e.scope == Scope::item(record.item)
        && e.recipient == Recipient::Agent
        && e.guest == Some(Guest::Notes)
        && e.peer.is_none()));
    let attempts: Vec<_> = events
        .iter()
        .filter(|e| e.detail == Detail::Attempted)
        .collect();
    assert_eq!(attempts.len(), 4);
    for (attempt, outcome) in attempts.iter().zip([
        Outcome::Refused,
        Outcome::Unknown,
        Outcome::Unknown,
        Outcome::Acknowledged,
    ]) {
        let details: Vec<_> = events
            .iter()
            .filter(|e| e.attempt == attempt.attempt)
            .map(|e| e.detail)
            .collect();
        let mut expected = vec![
            Detail::Attempted,
            Detail::Sent {
                direction: Direction::Out,
                category: Category::Record,
            },
        ];
        if outcome == Outcome::Acknowledged {
            expected.push(Detail::Trust {
                claim: Claim::Record,
                evidence: Evidence::OwnerSignature,
            });
        }
        expected.push(Detail::Outcome(outcome));
        assert_eq!(details, expected);
    }

    // A failed optional writer must neither suppress a valid result nor
    // turn a refusal into permission.
    let broken = Capture::new(Source::Desktop, 0);
    let trace = broken.action(Some(Guest::Notes), Operation::Save, None, None);
    assert_eq!(call(&trace, good())?.1.body, record);
    assert!(call(&trace, Some(Err("denied".into()))).is_err());
    assert!(broken.snapshot().gaps > 0);
    Ok(())
}

#[test]
fn local_failure_precedes_any_disclosure() -> Result<()> {
    let capture = Capture::new(Source::Cli, 8);
    let trace = capture.action(None, Operation::Get, None, None);
    let result = exchange(
        &trace,
        || -> Result<Connection> { anyhow::bail!("private socket path") },
        Request::List,
        Ok,
    );
    assert!(result.is_err());
    let view = capture.snapshot();
    assert_eq!(view.events[1].operation, Operation::ListKeys);
    assert_eq!(view.events[1].detail, Detail::Attempted);
    assert_eq!(
        view.events[2].detail,
        Detail::Outcome(Outcome::LocalFailure)
    );
    assert_eq!(view.events.len(), 3);
    Ok(())
}

#[test]
fn private_observations_never_retain_input_or_refusal_text() -> Result<()> {
    use crate::agent::private::{Access, Domain};
    let issuer = Wallet::new()?.credential();
    let collection = Collection::named(issuer.id, "private");
    let key = Address::of(b"merchant");
    let handle = Id::new()?;
    let secret = b"personal merchant details";
    let capture = Capture::new(Source::Desktop, 16);
    let trace = capture.action(Some(Guest::Reader), Operation::Save, None, None);
    let mut bytes = vec![];
    let refused: Response = Err("personal merchant details".into());
    transport::send(&mut bytes, &serde_json::to_vec(&refused)?)?;
    let result = exchange(
        &trace,
        || Ok(Connection(Cursor::new(bytes))),
        Request::PrivateAs {
            handle,
            domain: Domain { issuer, collection },
            operation: Access::Seal {
                key,
                expected: 3,
                schema: "personal/secret/1".into(),
                value: secret.to_vec(),
            },
        },
        Ok,
    );
    assert!(result.is_err());
    let view = capture.snapshot();
    let text = String::from_utf8(view.encode()?)?;
    for private in [
        "personal merchant details".into(),
        "personal/secret/1".into(),
        serde_json::to_string(&secret)?,
        serde_json::to_string(&handle)?,
        serde_json::to_string(&key)?,
    ] {
        assert!(!text.contains(&private));
    }
    assert_eq!(view.events.len(), 4);
    assert_eq!(view.events[3].operation, Operation::PrivateValue);
    assert_eq!(view.events[3].scope, Scope::item(collection.item(key)));
    assert_eq!(view.events[3].detail, Detail::Outcome(Outcome::Refused));
    Ok(())
}
