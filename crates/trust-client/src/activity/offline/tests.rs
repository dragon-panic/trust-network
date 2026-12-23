use super::*;
use protocol::resources::Collection;

// March 2026 in UTC. Stamp a complete session at each observation time so
// replay is independent of the test clock, local timezone and import order.
const MARCH: u64 = 1_772_323_200;
const DAY: u64 = 86_400;

fn append(month: &mut Snapshot, capture: Capture, time: u64) {
    for mut event in capture.snapshot().events {
        event.time = time;
        month.events.push(event);
    }
}

#[test]
fn march_review_and_session_only_retention() -> Result<()> {
    let (network, subject) = (Id::new()?, Id::new()?);
    let service = Id::new()?;
    let ids = Recipient::Ids(service);
    let exact = Exact {
        item: Collection::named(subject, "notes").item(Address::of(b"Friday")),
        schema: "personal/note/1".into(),
        revision: 2,
        digest: Address::of(b"one exact proposal"),
    };
    let scope = Scope::item(exact.item);
    let mut history = Snapshot::default();
    let capture = || Capture::new(Source::Desktop, 64);
    let action = |session: &Capture, guest, op| {
        session.action(Some(guest), op, Some(network), Some(subject))
    };
    let previous = capture();
    let edit = action(&previous, Guest::Notes, Operation::Save);
    edit.permission(Operation::ReviseText, scope, Rule::HostPolicy, false);
    edit.finish(Outcome::Refused);
    let read = action(&previous, Guest::Notes, Operation::Read);
    let fetch = read.attempt(Operation::Read, ids, scope);
    fetch.sent(Direction::Out, Category::Identifier);
    fetch.finish(Outcome::Acknowledged);
    read.finish(Outcome::Acknowledged);
    append(&mut history, previous, MARCH - 1);

    // A missing reply and one accepted retry of the exact proposal.
    let notes = capture();
    let save = action(&notes, Guest::Notes, Operation::Save);
    save.permission(Operation::ReviseText, scope, Rule::HostPolicy, true);
    for retry in [false, true] {
        let send = save.attempt(Operation::Submit, ids, scope);
        send.proposed(&exact);
        send.sent(Direction::Out, Category::Record);
        if retry {
            send.accepted(&exact)
        } else {
            send.finish(Outcome::Unknown)
        }
    }
    save.finish(Outcome::Acknowledged);
    append(&mut history, notes, MARCH);

    let panels = capture();
    let sale = action(&panels, Guest::Panels, Operation::Purchase);
    let desk = Recipient::SimulatedDesk(Id::new()?);
    let order = Scope::order(Id::new()?);
    let buy = sale.attempt(Operation::Purchase, desk, order);
    buy.sent(Direction::Out, Category::OrderFields);
    buy.charge(49);
    sale.attempt(Operation::OrderStatus, desk, order).charge(49);
    sale.finish(Outcome::Simulated);
    append(&mut history, panels, MARCH + 12 * DAY);

    let last = capture();
    let refresh = action(&last, Guest::Reader, Operation::Refresh);
    refresh.authority(Operation::Read, scope, Authority::Expired);
    let query = refresh.attempt(Operation::Discover, Recipient::Directory(Id::new()?), scope);
    query.sent(Direction::Out, Category::Identifier);
    query.finish(Outcome::Unknown);
    refresh.finish(Outcome::Unknown);
    let mut session = Snapshot::default();
    append(&mut session, last, MARCH + 31 * DAY - 1);
    history.events.extend(session.events.clone());
    let next = capture();
    action(&next, Guest::Notes, Operation::Read).finish(Outcome::Refused);
    append(&mut history, next, MARCH + 31 * DAY);

    let mut month = Filter::new(network, subject);
    month.from = Some(MARCH);
    month.until = Some(MARCH + 31 * DAY);
    month.trace = true;
    let report = month.summarize(&history)?;
    assert_eq!(
        report.totals,
        Totals {
            actions: 3,
            attempts: 5,
            sent: 4,
            recipients: 3,
            accepted: 1,
            simulated_orders: 1,
            simulated_credits: 49
        }
    );
    assert_eq!(report.changes.as_ref().unwrap().len(), 1);
    assert_eq!(report.first_seen.len(), 2);
    assert_eq!(report.disclosures.len(), 3);
    assert_eq!(report.unresolved.len(), 1);
    assert_eq!(report.unresolved[0].operation, Operation::Discover);
    assert_eq!(report.expired.len(), 1);
    for row in report
        .first_seen
        .iter()
        .chain(&report.disclosures)
        .chain(&report.charges)
        .chain(&report.expired)
        .chain(&report.unresolved)
        .chain(&report.accepted)
    {
        assert!(report.events.iter().any(|e| e.source == row.source
            && e.session.to_string() == row.session
            && e.sequence == row.sequence
            && e.action == row.action
            && e.detail == row.detail));
    }
    let now = month.summarize(&session)?;
    assert_eq!(now.coverage.earlier, "Unavailable");
    assert_eq!(now.totals.actions, 1);
    assert!(now.changes.is_none());
    history.events.extend(history.events.clone());
    history.events.reverse();
    assert_eq!(month.summarize(&history)?, report);
    history.gaps = 1;
    assert!(month.summarize(&history)?.changes.is_none());

    month.guest = Some(Guest::Notes);
    month.operation = Some(Operation::Submit);
    month.provider = Some(service);
    month.resource = Some(scope);
    month.decision = Some(Authority::Exercised);
    let save = month.summarize(&history)?;
    assert_eq!(save.totals.sent, 2);
    assert!(save.events.iter().all(|e| e.guest == Some(Guest::Notes)));
    month.subject = Id::new()?;
    assert!(month.summarize(&history)?.events.is_empty());
    Ok(())
}

#[test]
fn scope_precedes_action_expansion_and_bad_rows_are_never_projected() -> Result<()> {
    let network = Id::new()?;
    let subject = Id::new()?;
    let capture = Capture::new(Source::Desktop, 16);
    let trace = capture.action(Some(Guest::Notes), Operation::Save, None, None);
    trace.context(network, subject).permission(
        Operation::Read,
        Scope::Session,
        Rule::HostPolicy,
        true,
    );
    trace.context(network, Id::new()?).finish(Outcome::Refused);
    trace.context(Id::new()?, subject).finish(Outcome::Unknown);
    trace.finish(Outcome::Acknowledged);
    let mut wire = serde_json::to_value(capture.snapshot())?;
    wire["events"][4]["detail"] = serde_json::json!({"Future": "secret"});
    let snapshot = Snapshot::decode(&serde_json::to_vec(&wire)?)?;
    let mut filter = Filter::new(network, subject);
    filter.trace = true;
    let through = Address::of(b"checked cutoff");
    let mut copy = ReviewCopy {
        network,
        subject,
        through,
        unavailable: vec![Id::new()?],
        devices: vec![(snapshot.events[1].session, Id::new()?)],
        snapshot,
    };
    assert_eq!(ReviewCopy::decode(&serde_json::to_vec(&copy)?)?, copy);
    let review = filter.summarize_copy(&copy)?;
    assert_eq!(review.coverage.gaps, 1);
    assert_eq!(review.coverage.through, Some(through.to_string()));
    assert_eq!(review.coverage.unavailable.as_ref().unwrap().len(), 1);
    assert_eq!(review.events.len(), 1);
    assert!(!serde_json::to_string(&review)?.contains("secret"));
    copy.subject = Id::new()?;
    assert!(filter.summarize_copy(&copy).is_err());
    Ok(())
}

#[test]
fn only_explicit_live_delivery_counts_as_a_continuing_subscription() -> Result<()> {
    use crate::{ResourceClient, launch::subscription::Subscription};
    use crypto::Wallet;
    use protocol::resources::{Changes, Cursor, Reply, Target};

    let network = Wallet::new()?.credential();
    let provider = Wallet::new()?.credential();
    let collection = Collection::named(Id::new()?, "photos");
    let target = Target::Collection(collection);
    let cursor = Cursor(Address::of(b"private cursor"));
    let capture = Capture::new(Source::Desktop, 64);
    let trace = capture.action(
        Some(Guest::Reader),
        Operation::Follow,
        Some(network.id),
        Some(collection.subject),
    );
    let mut client = ResourceClient::new(network, provider, |_| {
        Ok(Reply::Changes(Changes {
            cursor,
            notices: vec![],
        }))
    })
    .observed(&trace);
    let mut filter = Filter::new(network.id, collection.subject);
    filter.provider = Some(provider.id);
    client.poll(target, cursor)?;
    let once = filter.summarize(&capture.snapshot())?;
    assert_eq!(once.coverage.continuing_subscriptions, "Unobserved");
    assert!(once.continuing_subscriptions.is_empty());

    let mut first = Subscription::start(&mut client, target, cursor)?;
    first.poll()?;
    first.stop();
    let mut next = Subscription::start(&mut client, target, cursor)?;
    next.poll()?;
    let bytes = capture.snapshot().encode()?;
    assert!(!String::from_utf8(bytes.clone())?.contains(&serde_json::to_string(&cursor)?));
    let mut snapshot = Snapshot::decode(&bytes)?;
    snapshot.events.reverse();
    let report = filter.summarize(&snapshot)?;
    let [live] = &report.continuing_subscriptions[..] else {
        panic!("expected one local subscription")
    };
    assert_eq!(live.scope, Scope::Collection(collection.collection));
    assert_eq!(live.operation, Operation::CollectionChanged);
    assert_eq!(live.sequence, snapshot.events[0].sequence);
    assert_eq!(report.totals.sent, 0);
    assert!(report.unresolved.is_empty());
    drop(next);
    let stopped = filter.summarize(&capture.snapshot())?;
    assert_eq!(
        stopped.coverage.continuing_subscriptions,
        "Last observed local state"
    );
    assert!(stopped.continuing_subscriptions.is_empty());
    Ok(())
}

#[test]
fn queued_terms_are_comparable_but_only_matching_receipts_settle_orders() -> Result<()> {
    let (network, subject) = (Id::new()?, Id::new()?);
    let mut month = Filter::new(network, subject);
    month.from = Some(MARCH);
    let desk = Recipient::SimulatedDesk(Id::new()?);
    let request = |capture: &Capture, desk, order| {
        capture
            .action(
                Some(Guest::Panels),
                Operation::Purchase,
                Some(network),
                Some(subject),
            )
            .attempt(Operation::Purchase, desk, order)
    };
    let mut history = Snapshot::default();
    let order = Scope::order(Id::new()?);
    for (time, scope, price) in [
        (MARCH - 1, Scope::order(Id::new()?), 42),
        (MARCH, order, 49),
    ] {
        let capture = Capture::new(Source::Desktop, 8);
        let queued = request(&capture, desk, scope);
        queued.order_terms(price, 50, MARCH + DAY);
        queued.finish(Outcome::Pending);
        append(&mut history, capture, time);
    }
    let report = month.summarize(&history)?;
    assert_eq!(report.terms.len(), 1);
    assert_eq!(report.terms[0].scope, order);
    let changes = report.changes.unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].1, report.terms[0]);
    assert_ne!(changes[0].0.scope, order);
    assert!(report.charges.is_empty());
    assert_eq!(report.unresolved.len(), 1);
    let other = Capture::new(Source::Desktop, 8);
    request(&other, Recipient::SimulatedDesk(Id::new()?), order).charge(42);
    append(&mut history, other, MARCH + 1);
    assert_eq!(month.summarize(&history)?.unresolved.len(), 1);
    let receipt = Capture::new(Source::Desktop, 8);
    request(&receipt, desk, order).charge(49);
    append(&mut history, receipt, MARCH + 2);
    history.events.reverse();
    assert!(month.summarize(&history)?.unresolved.is_empty());
    Ok(())
}

#[test]
fn compare_host_decisions_only_at_matching_boundaries_and_device_coverage() -> Result<()> {
    let (network, subject) = (Id::new()?, Id::new()?);
    let mut month = Filter::new(network, subject);
    month.from = Some(MARCH);
    let mut snapshot = Snapshot::default();
    let mut devices = Vec::new();
    let device = Id::new()?;
    let scope = Scope::Item(Address::of(b"Friday"));
    let ids = Recipient::Ids(Id::new()?);
    for before in [true, false] {
        let capture = Capture::new(Source::Desktop, 16);
        let read = capture.action(
            Some(Guest::Notes),
            Operation::Read,
            Some(network),
            Some(subject),
        );
        if before {
            read.permission(Operation::ReadText, scope, Rule::Once, true);
            read.permission(Operation::ReviseText, scope, Rule::HostPolicy, true);
            read.permission(Operation::ListItems, scope, Rule::Manifest, true);
        } else {
            read.permission(Operation::ReadText, scope, Rule::RememberedAllow, true);
            read.permission(Operation::ReadText, scope, Rule::BlockProvider, false);
            read.permission(Operation::ReviseText, scope, Rule::SessionAllow, true);
            read.permission(Operation::ListItems, scope, Rule::BlockRelease, false);
        }
        read.attempt(Operation::Read, ids, scope).trust(
            Claim::Record,
            if before {
                Evidence::OwnerSignature
            } else {
                Evidence::CircuitReply
            },
        );
        devices.push((capture.snapshot().events[0].session, device));
        append(
            &mut snapshot,
            capture,
            if before { MARCH - 1 } else { MARCH },
        );
    }
    let mut copy = ReviewCopy {
        network,
        subject,
        snapshot,
        devices,
        unavailable: vec![],
        through: Address::of(b"cutoff"),
    };
    let report = month.summarize_copy(&copy)?;
    assert_eq!(report.coverage.terms, "Unobserved");
    let changes = report.changes.unwrap();
    assert_eq!(changes.len(), 2);
    assert!(changes.iter().any(|(_, row)| row.detail
        == Detail::Permission {
            rule: Rule::BlockProvider,
            allowed: false
        }));
    assert!(
        changes
            .iter()
            .any(|(_, row)| matches!(row.detail, Detail::Trust { .. }))
    );
    copy.devices[1].1 = Id::new()?;
    assert!(month.summarize_copy(&copy)?.changes.is_none());
    Ok(())
}
