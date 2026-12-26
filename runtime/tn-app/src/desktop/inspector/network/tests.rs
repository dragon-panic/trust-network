use super::super::{Inspector, Route, Tab};
use super::*;
use crate::desktop::{
    Home,
    files::{Options, Settings},
    work::Work,
};
use std::{path::Path, time::Duration};
use trust_network::{
    Address, Authority, Wallet,
    activity::{
        Category, DeskReceipt, DeskResult, Direction, Guest, Operation, Outcome, ResolutionInfo,
    },
};

fn panel(desk: &Desktop, panel: Panel) -> Frame {
    let mut inspector = Inspector::new(Tab::Network, Filter::All);
    inspector.current.route = Some(Route::Network(panel));
    inspector.render(
        Some(desk),
        desk.library.capture.as_ref(),
        desk.library.activity_context(),
        desk.labels(),
    )
}

#[test]
fn callers_reconcile_to_a_provider_even_after_closing_and_losing_a_reply() {
    let desk = Desktop::new(Home::None);
    let capture = desk.library.capture.as_ref().unwrap();
    let ids = Id::from_bytes([1; 16]);
    let actor = Id::from_bytes([2; 16]);
    let item = Address::of(b"Friday");
    let editor = Address::of(b"editor");
    let browser = Address::of(b"browser");
    for (guest, release, subject) in [
        (Guest::Reader, browser, None),
        (Guest::Notes, editor, None),
        (Guest::Notes, editor, Some(actor)),
    ] {
        let trace =
            capture.action_for_release(Some(guest), Some(release), Operation::Read, None, subject);
        let call = trace.attempt(Operation::Read, Recipient::Ids(ids), Scope::Item(item));
        call.sent(Direction::Out, Category::Identifier);
        if guest == Guest::Reader {
            call.finish(Outcome::Unknown);
        } else {
            call.trust(Claim::Record, Evidence::OwnerSignature);
            call.trust(Claim::Record, Evidence::Acceptance);
            call.finish(Outcome::Acknowledged);
        }
    }
    let traffic = panel(&desk, Panel::Traffic);
    let providers = panel(&desk, Panel::Providers);
    assert_eq!(providers.rows.len(), 1);
    assert_eq!(traffic.rows.len(), 2);
    assert_eq!(&providers.rows[0].cells[4..6], ["2", "2"]);
    for row in traffic.rows {
        assert_eq!(&row.cells[2..4], ["1", "1"]);
        assert_eq!(row.cells[1], ids.to_string());
        assert!(row.cells[7] == editor.to_string() || row.cells[7] == browser.to_string());
    }
    let release = Inspector::new(Tab::Network, Filter::Release(editor)).render(
        Some(&desk),
        Some(capture),
        (None, None),
        desk.labels(),
    );
    assert!(
        release
            .details
            .join(" ")
            .contains("1 attempts · 1 outbound sends")
    );
    assert!(!release.details.join(" ").contains("Reader"));
    assert!(
        matches!(providers.commands[providers.rows[0].id], Command::Filter(Filter::Provider(id)) if id == ids)
    );

    let (snapshot, mut measures) = capture.inspect();
    let events: Vec<_> = snapshot
        .events
        .into_iter()
        .filter(|e| e.subject.is_none())
        .collect();
    let attempt = events
        .iter()
        .find(|e| e.detail == Detail::Attempted && e.guest == Some(Guest::Notes))
        .unwrap();
    let info = measures.get_mut(&attempt.sequence).unwrap();
    info.actor = Some(actor);
    info.signer = Some(actor);
    let prior_ids = Id::from_bytes([3; 16]);
    info.acceptor = Some(prior_ids);
    info.schema = Some("personal/note/1".into());
    info.sent_bytes = Some(44);
    info.received_bytes = Some(133);
    info.elapsed = Duration::from_millis(12);
    info.verified_after = Some(info.elapsed);
    // A checked receipt may come from a different IDS. Only the contacted
    // endpoint appears in provider traffic.
    assert!(Filter::Identity(prior_ids).matches(attempt, &measures));
    assert!(!Filter::Provider(prior_ids).matches(attempt, &measures));
    let mut frame = panel(&desk, Panel::Connection);
    frame.identities(&desk, &events, &measures);
    assert!(
        frame
            .rows
            .iter()
            .any(|r| r.cells == [prior_ids.to_string(), "Receipt issuer".to_string()])
    );
    assert!(
        frame
            .rows
            .iter()
            .any(|r| r.cells[1] == "Circuit identity, Record signer")
    );
    frame.links(attempt, &events, &measures);
    assert!(
        frame
            .tools
            .iter()
            .any(|tool| tool.label == "Receipt issuer")
    );
    let mut frame = panel(&desk, Panel::Connection);
    frame.providers(&desk, &events, &measures);
    assert_eq!(&frame.rows[0].cells[4..], ["2", "2", "1", "1"]);
    let mut inspector = Inspector::new(Tab::Services, Filter::Provider(ids));
    inspector.current.profile = Some(profiles::IDS.into());
    frame.services(Some(&desk), &inspector.current, None, &events, &measures);
    let details = frame.details.join(" ");
    for term in [
        "schema personal/note/1",
        "sent 44 B",
        "received 133 B",
        "12.00 ms",
        "Submit",
    ] {
        assert!(details.contains(term), "{term}");
    }
}

#[test]
fn saved_choices_and_verified_offers_do_not_create_contacts_offline() -> anyhow::Result<()> {
    let mut desk = Desktop::new(Home::None);
    let dir = std::env::temp_dir().join(format!("tn-offline-view-{}", Id::new()?));
    let mut work = Work::open(&dir, &dir, None, false, Default::default())?;
    let issuer = Wallet::new()?.credential();
    let supplier = Id::new()?;
    work.files = Some(Settings {
        network: Authority::local(issuer, Path::new("/private/unreachable"))?,
        home: dir.clone(),
        options: Options {
            offline: true,
            suppliers: vec![supplier],
            ..Default::default()
        },
        signer: None,
        pins: vec![],
    });
    desk.library.work = Some(work);
    let capture = desk.library.capture.as_ref().unwrap();
    capture
        .action(None, Operation::Resolve, Some(issuer.id), None)
        .attempt(
            Operation::Resolve,
            Recipient::Irs(issuer.id),
            Scope::Persona,
        );
    let (snapshot, mut measures) = capture.inspect();
    measures
        .get_mut(&snapshot.events[1].sequence)
        .unwrap()
        .resolution = Some(ResolutionInfo {
        subject: supplier,
        credential_revision: 1,
        offerings: vec![(profiles::ARCHIVE.into(), 2)],
    });
    let mut frame = panel(&desk, Panel::Connection);
    assert!(frame.details.join(" ").contains("Offline mode"));
    frame.providers(&desk, &snapshot.events, &measures);
    let supplier_row = frame
        .rows
        .iter()
        .find(|row| row.cells[0] == supplier.to_string())
        .unwrap();
    assert_eq!(
        &supplier_row.cells[2..],
        ["Selected Archive", "1", "0", "0", "0", "0"]
    );
    assert!(!frame.details.join(" ").contains("unreachable"));
    for section in Panel::ALL {
        panel(&desk, section);
    }
    assert_eq!(capture.snapshot(), snapshot);
    desk.library.capture = None;
    let frame = panel(&desk, Panel::Providers);
    assert!(frame.status.contains("off"));
    assert!(frame.rows.iter().all(|r| r.cells[3..] == ["—"; 5]));
    assert!(panel(&desk, Panel::Traffic).rows.is_empty());
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn queued_terms_survive_missing_replies_and_matching_checks_count_once() {
    let desk = Desktop::new(Home::None);
    let capture = desk.library.capture.as_ref().unwrap();
    let provider = Id::from_bytes([3; 16]);
    let recipient = Recipient::SimulatedDesk(provider);
    let order = Scope::order(Id::from_bytes([4; 16]));
    let trace = capture.action(Some(Guest::Panels), Operation::Purchase, None, None);
    let outbox = trace.attempt(Operation::Purchase, recipient, order);
    outbox.order_terms(40, 50, 9999);
    outbox.finish(Outcome::Pending);
    let pending = panel(&desk, Panel::Costs);
    assert_eq!(
        &pending.rows[0].cells[1..4],
        ["40 credits", "50 credits", "—"]
    );
    assert!(pending.rows[0].cells[4].contains("Pending"));
    assert!(panel(&desk, Panel::Identities).rows.is_empty());
    for _ in 0..2 {
        let trace = capture.action(Some(Guest::Panels), Operation::OrderStatus, None, None);
        let check = trace.attempt(Operation::Purchase, recipient, order);
        check.trust(Claim::Receipt, Evidence::SupplierSignature);
        check.checked_desk_receipt(DeskReceipt {
            result: DeskResult::Purchased,
            price: 40,
            ceiling: 50,
            charged: 40,
            through: 9999,
        });
        check.charge(40);
    }
    // Even the same reference at another desk cannot inherit this charge.
    let foreign = trace.attempt(
        Operation::Purchase,
        Recipient::SimulatedDesk(Id::from_bytes([9; 16])),
        order,
    );
    foreign.order_terms(99, 100, 9999);
    let mut costs = panel(&desk, Panel::Costs);
    assert_eq!(costs.rows.len(), 2);
    let paid = costs
        .rows
        .iter()
        .find(|r| r.cells[3] == "40 credits")
        .unwrap();
    assert!(
        costs
            .details
            .join(" ")
            .contains("1 verified decisions · 40 credits")
    );
    let Command::Select(seq) = costs.commands[paid.id] else {
        panic!("charge not linked")
    };
    let (snapshot, measures) = capture.inspect();
    let e = snapshot.events.iter().find(|e| e.sequence == seq).unwrap();
    assert!(Filter::Identity(provider).matches(e, &measures));
    costs.links(e, &snapshot.events, &measures);
    let order_link = costs
        .tools
        .iter()
        .find(|t| t.label == "Same order")
        .unwrap();
    let Command::Filter(filter) = costs.commands[order_link.id] else {
        panic!("missing order link");
    };
    assert!(filter.matches(e, &measures));
    assert!(!filter.matches(snapshot.events.last().unwrap(), &measures));
    let details = costs.details.join(" ");
    assert!(details.contains("quoted 40 · ceiling 50 credits"));
    assert!(!details.contains("quoted 99"));
    assert!(costs.tools.iter().any(|t| t.label == "Agreed terms"));
    assert!(costs.tools.iter().any(|t| t.label == "Receipt issuer"));
}

#[test]
fn trust_reuses_the_current_view_and_back_restores_the_permission() {
    let mut desk = Desktop::new(Home::None);
    desk.graphical = true;
    desk.playground = true;
    desk.permission_log
        .push_front("Auto-approved · Notes · Create text".into());
    let capture = desk.library.capture.clone().unwrap();
    let provider = Id::from_bytes([3; 16]);
    let trace = capture.action(Some(Guest::Notes), Operation::Read, None, None);
    let check = |trace: &trust_network::activity::Trace| {
        trace
            .attempt(Operation::Read, Recipient::Ids(provider), Scope::Session)
            .trust(Claim::Record, Evidence::Acceptance);
    };
    check(&trace);
    check(&trace.context(provider, provider));
    desk.open_system(Route::Permissions);
    desk.inspect_command(Command::Select(3));
    let permissions = desk.inspector_frame().unwrap();
    let details = permissions.details.join(" ");
    assert!(details.contains("Temporary desktop"));
    assert!(details.contains("Auto-approved"));
    let button = permissions
        .tools
        .iter()
        .find(|b| b.label == "Inspect Trust")
        .unwrap();
    desk.inspect_command(permissions.commands[button.id].clone());
    let trust = desk.inspector_frame().unwrap();
    assert_eq!(trust.rows.len(), 1);
    assert_eq!(trust.rows[0].key, "3");
    desk.inspect_command(trust.commands[trust.rows[0].id].clone());
    assert_eq!(
        desk.inspector_frame().unwrap().selected.as_deref(),
        Some("3")
    );
    desk.inspect_command(Command::Back);
    assert_eq!(desk.inspector_frame().unwrap().active, "Inspect Trust");
    desk.inspect_command(Command::Back);
    let restored = desk.inspector_frame().unwrap();
    assert_eq!(restored.selected, permissions.selected);
    assert_eq!(restored.selection_id, permissions.selection_id);
    desk.inspect_command(Command::Clear);
    desk.inspect_command(Command::Route(Route::Trust));
    let cleared = desk.inspector_frame().unwrap();
    assert!(cleared.rows.is_empty());
    assert!(!cleared.details.join(" ").contains(&provider.to_string()));
    assert_eq!(capture.snapshot().events.len(), 5);
}
