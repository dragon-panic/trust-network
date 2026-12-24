use super::*;
use crate::activity::{Capture, Source};
use crypto::Wallet;
use protocol::{
    channel::{Header, Kind},
    resolution::{Locator, Lookup, Resolution},
    resources::Acceptance,
};

#[test]
fn a_colliding_network_and_an_unassigned_opening_stop_before_lookup() -> Result<()> {
    let network = Wallet::new()?.credential();
    let actor = Wallet::new()?;
    let service = Wallet::new()?.credential();
    let capture = Capture::new(Source::SdkTrial, 16);
    let trace = capture.action(
        None,
        Operation::ObserveChannel,
        Some(network.id),
        Some(actor.id()),
    );
    let authority = Authority::local(network, "/unused/endpoint".as_ref())?.observed(&trace);
    let before = capture.snapshot();
    let request = Request {
        channel: Channel {
            network: Wallet::for_id(network.id)?.credential(),
            id: Id::new()?,
        },
        action: Action::Observe,
    };
    assert!(authority.channel_request(&actor, None, &request).is_err());
    assert!(
        authority
            .channel(&actor, service, profiles::CHANNEL)
            .is_err()
    );
    assert!(
        authority
            .limited_channel(&actor, service, profiles::CHANNEL, &request.limit()?)
            .is_err()
    );
    assert_eq!(before, capture.snapshot());
    Ok(())
}

#[test]
fn after_handoff_check_the_old_receipt_and_the_requested_stream() -> Result<()> {
    let network = Wallet::new()?;
    let channel = Channel {
        network: network.credential(),
        id: Id::new()?,
    };
    let actor = Wallet::new()?;
    let old = Wallet::new()?;
    let author = actor.id();
    let collection = channel.source(author)?.collection;
    let lookup = Lookup::new(author, Some(collection))?;
    let assignment = |provider: &Wallet, revision| Assignment {
        collection,
        locator: Locator {
            ids: provider.credential(),
            access_point: "local".into(),
        },
        revision,
    };
    let resolution = network.sign(Resolution {
        request: lookup.reference()?,
        credential: actor.credential(),
        credential_revision: 1,
        assignment: Some(assignment(&old, 1)),
        service_revision: 0,
        services: vec![],
    })?;
    let current = assignment(&Wallet::new()?, 2);
    let key = [33; 32];
    let accepted = |sequence| -> Result<Stored> {
        let header = Header {
            channel,
            author,
            sequence,
            key: Address::of(&key),
            operation: Id::new()?,
            terms: Address::of(b"terms"),
            attachment: None,
            kind: Kind::Post {
                work: Id::new()?,
                revision: 1,
                reply: None,
            },
        };
        let record = Event::seal(&actor, header, &key, "Friday", None)?.record;
        let receipt = old.sign(Acceptance {
            record: record.reference()?,
            resolution: resolution.reference()?,
        })?;
        Ok(Stored {
            record,
            receipt,
            lookup: lookup.clone(),
            resolution: resolution.clone(),
        })
    };
    let first = accepted(1)?;
    let second = accepted(2)?;
    let request = Request {
        channel,
        action: Action::Page {
            author,
            after: None,
        },
    };
    let page = Reply::Page(vec![first.clone(), second.clone()]);
    check_reply(&request, &current, &page)?;
    let post = Request {
        channel,
        action: Action::Append(Box::new(first.record.clone())),
    };
    check_reply(&post, &current, &Reply::Accepted(Box::new(first.clone())))?;
    assert!(check_reply(&post, &current, &Reply::Accepted(Box::new(second.clone()))).is_err());
    assert!(check_reply(&request, &current, &Reply::Page(vec![second])).is_err());
    assert!(check_reply(&request, &current, &Reply::Staged).is_err());
    let mut other = request.clone();
    other.channel.id = Id::new()?;
    assert!(check_reply(&other, &current, &page).is_err());
    let mut tampered = first;
    tampered.receipt.body.record = Address::of(b"unrelated");
    assert!(check_reply(&request, &current, &Reply::Page(vec![tampered])).is_err());
    Ok(())
}
