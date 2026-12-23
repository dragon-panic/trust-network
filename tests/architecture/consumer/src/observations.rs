//! An independent host can name its callers. Its signing agent sees one executable.
use std::{ffi::OsString, sync::Barrier, thread};
use trust_network::{
    Address, Attachment, Opening, Pattern, Result, Signer,
    activity::{Capture, Detail, Guest, Operation, Outcome, Recipient, Review, Scope, Source},
    agent::Agent,
    resources::{Collection, Content, Record},
    with_channel,
};

pub fn editors(agent: Agent) -> Result<()> {
    // Two connections under the same executable and selected persona.
    let first = agent.persona(None, false)?;
    let second = agent.persona(None, false)?;
    assert_eq!(first.credential(), second.credential());
    let capture = Capture::new(Source::SdkTrial, 32);
    let barrier = Barrier::new(2);
    let notes = Collection::named(first.id(), "notes");
    let edits = [
        (&first, Guest::Notes, notes.item(Address::of(b"Friday"))),
        (&second, Guest::Quill, notes.item(Address::of(b"Saturday"))),
    ];
    let outcomes = thread::scope(|scope| {
        let workers = edits.map(|(signer, guest, item)| {
            let trace = capture.action(Some(guest), Operation::Save, None, Some(signer.id()));
            let start = &barrier;
            scope.spawn(move || {
                start.wait();
                signer
                    .observed(&trace)
                    .sign(Record {
                        item,
                        schema: "personal/note/1".into(),
                        revision: 1,
                        content: Content::Value(b"entry".to_vec()),
                    })
                    .is_ok()
            })
        });
        workers.map(|worker| worker.join().unwrap())
    });
    assert_ne!(outcomes[0], outcomes[1]);
    let mut review = Review::default();
    review.import(&capture.snapshot())?;
    assert_eq!(review.totals(|_| true).actions, 2);
    for ((_, guest, item), signed) in edits.into_iter().zip(outcomes) {
        let expected = if signed {
            Outcome::Acknowledged
        } else {
            Outcome::Refused
        };
        let action = review.related(|e| e.guest == Some(guest));
        let totals = action.totals(|_| true);
        assert_eq!((totals.actions, totals.attempts, totals.sent), (1, 1, 1));
        assert!(
            action
                .events()
                .all(|e| e.guest == Some(guest) && e.peer.is_none())
        );
        assert!(action.events().any(|e| e.recipient == Recipient::Agent
            && e.scope == Scope::item(item)
            && e.operation == Operation::SignRecord
            && e.detail == Detail::Outcome(expected)));
    }
    first.close()?;
    second.close()
}

pub fn circuit(pins: Attachment, agent: Agent, peer: Vec<OsString>, lock: bool) -> Result<()> {
    let actor = agent.persona(None, false)?;
    let network = pins.role("network")?.id;
    let service = pins.role("calculator")?;
    let capture = Capture::new(Source::SdkTrial, 32);
    let action = || capture.action(None, Operation::Open, Some(network), Some(actor.id()));
    // No transport exists for this introduction.
    drop(Opening::begin(
        network,
        &actor.observed(&action()),
        service,
        "addition/1",
    )?);
    let mut review = Review::default();
    review.import(&capture.snapshot())?;
    assert_eq!(review.totals(|e| e.recipient != Recipient::Agent).sent, 0);
    assert_eq!(review.totals(|e| e.recipient == Recipient::Agent).sent, 1);
    assert!(
        review
            .events()
            .any(|e| e.operation == Operation::SignIntroduction
                && e.detail == Detail::Outcome(Outcome::Acknowledged))
    );
    // Two confirmed replies over a single new circuit. No signing request
    // during either call, so the agent cannot count service operations.
    with_channel(
        &peer,
        network,
        &actor.observed(&action()),
        service,
        "addition/1",
        |channel| {
            let opened = capture.snapshot();
            for n in [19_i64, 20] {
                let answer: i64 = channel.call(Pattern::Query, &(n, 23_i64))?;
                assert_eq!(answer, n + 23);
                if lock && n == 19 {
                    agent.lock()?;
                    assert!(actor.check().is_err());
                    assert!(Opening::begin(network, &actor, service, "addition/1").is_err());
                }
                assert_eq!(capture.snapshot().events, opened.events);
            }
            Ok(())
        },
    )?;
    review.import(&capture.snapshot())?;
    assert_eq!(
        review
            .totals(|e| e.operation == Operation::SignIntroduction)
            .sent,
        2
    );
    if lock { Ok(()) } else { actor.close() }
}
