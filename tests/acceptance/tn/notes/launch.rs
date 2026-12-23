//! Drive the trusted SDK with the same owner on all three paths. The actual
//! workers and independent signing peer are tested separately in the app lab.
use super::*;
use trust_network::{
    activity::{Capture, Detail, Operation, Outcome, Source},
    launch::{Destination, ReadSession, Request, Selection},
};

fn selected(ops: &Operators, destination: Destination) -> Selection {
    Selection {
        release: Address::of(b"Friday reader"),
        actor: ops.mira.credential(),
        network: ops.authority.issuer,
        provider: Some(ops.locator(FIRST).ids),
        item: Collection::named(ops.mira.id(), "notes").item(Address::of(b"Friday")),
        destination,
    }
}

#[then("stdout, a view and a task each consume only their own Friday reference")]
fn hosts(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    ops.enable_evidence()?;
    let mut previous = None;
    let mut accepted = None;
    for output in [Destination::Stdout, Destination::View, Destination::Task] {
        let current = selected(ops, output);
        let mut openings = vec![];
        let mut session = ReadSession::prepare(&ops.authority, &ops.mira, current, |r| {
            if let Some(pair) = r.opening().unwrap() {
                openings.push(pair);
            }
            current.permits(r)
        })?;
        assert_eq!(openings.len(), 2);
        assert_ne!(openings[0], openings[1]);
        assert_eq!(accepted.get_or_insert(openings.clone()), &openings);
        let reference = session.reference();
        assert_ne!(Some(reference), previous);
        let stored = session.read(reference, current, Some(SCHEMA), |r| current.permits(r))?;
        assert_eq!(
            stored.record.body.content,
            Content::Value(NOTES[0].1.as_bytes().to_vec())
        );
        assert!(session.read(reference, current, None, |_| true).is_err());
        previous = Some(reference);
    }
    let current = selected(ops, Destination::View);
    let open = || ReadSession::prepare(&ops.authority, &ops.mira, current, |_| true);
    let mut a = open()?;
    let mut b = open()?;
    assert!(a.read(b.reference(), current, None, |_| true).is_err());
    b.stop();
    assert!(b.read(b.reference(), current, None, |_| true).is_err());
    for switched in [
        Selection {
            destination: Destination::Task,
            ..current
        },
        Selection {
            release: Address::of(b"new release"),
            ..current
        },
        Selection {
            actor: ops.jo.credential(),
            ..current
        },
        Selection {
            item: current.item.collection.item(Address::of(b"Saturday")),
            ..current
        },
    ] {
        let mut session = open()?;
        assert!(
            session
                .read(session.reference(), switched, None, |_| true)
                .is_err()
        );
    }
    let mut broad = CircuitLimit::item(current.item)?;
    broad
        .capabilities
        .push((Target::Item(current.item).submit(), current.item.scope()?));
    let request = |service, profile| Request::Open {
        service,
        profile,
        limit: &broad,
    };
    assert!(!current.permits(request(ops.locator(FIRST).ids, profiles::IDS)));
    assert!(!current.permits(request(ops.authority.issuer, profiles::IRS)));
    assert!(!current.permits(Request::Open {
        service: ops.jo.credential(),
        profile: profiles::IDS,
        limit: &CircuitLimit::item(current.item)?
    }));
    for profile in [profiles::RUNTIME, profiles::AGENT] {
        assert!(Opening::begin(current.network.id, &ops.mira, current.network, profile).is_err());
        assert!(
            Opening::restricted(current.network.id, &ops.mira, current.network, profile).is_err()
        );
    }
    let evidence = ops.evidence()?;
    assert_eq!(evidence.len(), 3);
    assert!(
        evidence
            .iter()
            .all(|e| e.caller == ops.mira.id() && e.limited && e.ok && e.operation == "Read")
    );
    Ok(())
}

#[then("cancelling setup, access or delivery closes every prepared child circuit")]
fn cancel(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let current = selected(ops, Destination::Task);
    let before = ops.evidence()?.len();
    // Output, read admission, IRS, IDS, access, handoff.
    for cancel_at in 1..=6 {
        let capture = Capture::new(Source::SdkTrial, 128);
        let trace = capture.action(None, Operation::Get, None, None);
        let network = ops.authority.observed(&trace);
        let mut count = 0;
        let mut check = |r: Request<'_>| {
            count += 1;
            count != cancel_at && current.permits(r)
        };
        let prepared = ReadSession::prepare(&network, &ops.mira, current, &mut check);
        if cancel_at <= 4 {
            assert!(prepared.is_err());
        } else {
            let mut session = prepared?;
            assert!(
                session
                    .read(session.reference(), current, None, &mut check)
                    .is_err()
            );
            assert!(
                session
                    .read(session.reference(), current, None, |_| true)
                    .is_err()
            );
        }
        assert_eq!(count, cancel_at);
        let events = capture.snapshot().events;
        let opened = events
            .iter()
            .filter(|e| e.operation == Operation::OpenLimited && e.detail == Detail::Attempted)
            .count();
        let closed = events
            .iter()
            .filter(|e| {
                e.operation == Operation::Close && e.detail == Detail::Outcome(Outcome::Stopped)
            })
            .count();
        assert_eq!(
            opened,
            match cancel_at {
                1..=3 => 0,
                4 => 1,
                _ => 2,
            }
        );
        assert_eq!(closed, opened);
        assert_eq!(ops.evidence()?.len(), before + usize::from(cancel_at == 6));
    }
    Ok(())
}
