//! The same two bursts, once as live replies and once as a cold feed.
//! Invoke the IDS handlers in-process. Count the outer application JSON
//! separately from placement, admission, storage and transport.
use anyhow::{Result, ensure};
use identity::collections::Collections;
use serde_json::json;
use std::{path::Path, time::Instant};
use trust_network::{
    Address, Id, Wallet,
    channel::{
        Action, Audience, Channel, Definition, Event, Header, History, Kind, Order, Pin, Reply,
        Request, Secrets, Status,
    },
    channels::{self, Source},
    resolution::{Assignment, Locator, Resolution},
    resources::Stored,
};

fn run(root: &Path, count: usize) -> Result<()> {
    let wallets = |n| (0..n).map(|_| Wallet::new()).collect::<Result<Vec<_>>>();
    let workshop = Wallet::new()?;
    let operators = wallets(count.min(12))?;
    let authors = wallets(count)?;
    let network = workshop.credential();
    let reader = authors[0].id();
    let channel = Channel {
        network,
        id: Id::new()?,
    };
    let secrets = Secrets::fresh()?;
    let audience = Audience {
        identities: authors.iter().map(Wallet::id).collect(),
        groups: vec![],
    };
    let mut definition = Definition {
        channel,
        provider: operators[0].credential(),
        actor: network.id,
        title: "#water".into(),
        revision: 1,
        administrator: reader,
        moderators: vec![],
        readers: audience.clone(),
        writers: audience.clone(),
        observers: audience,
        discovery: Wallet::new()?.credential(),
        history: History::IncludeEarlier,
        order: Order::AuthorStreams,
        retention_days: 30,
        key: Address::of(&[]),
        topic: Address::of(&[]),
        status: Status::Active,
        hidden: vec![],
    };
    secrets.bind(&mut definition);
    let terms = definition.approve(&workshop, None)?;
    let reference = terms.reference()?;
    let call = |i: usize, action: Action, bytes: &mut usize| -> Result<Reply> {
        let writer = authors[i].credential();
        let provider = &operators[i % operators.len()];
        let actor = if matches!(action, Action::Append(_)) {
            writer
        } else {
            authors[0].credential()
        };
        let request = Request { channel, action };
        *bytes += serde_json::to_vec(&request)?.len();
        let response = Collections::new(root, provider, network).channel(
            actor,
            request,
            |lookup| {
                workshop.sign(Resolution {
                    request: lookup.reference()?,
                    credential: writer,
                    credential_revision: 1,
                    assignment: Some(Assignment {
                        collection: channel.source(writer.id)?.collection,
                        revision: 1,
                        locator: Locator {
                            ids: provider.credential(),
                            access_point: "trial".into(),
                        },
                    }),
                    service_revision: 0,
                    services: vec![],
                })
            },
            |_, _| anyhow::bail!("unexpected group"),
            |target, subject, author, _| {
                ensure!(
                    target == channel
                        && writer.id == author
                        && terms.body.readers.identities.contains(&subject),
                    "not a participant"
                );
                Ok(terms.clone())
            },
        )?;
        *bytes += serde_json::to_vec(&response)?.len();
        Ok(response)
    };
    let page = |i: usize, after: Option<Pin>, bytes: &mut usize| -> Result<Vec<Stored>> {
        let author = authors[i].id();
        let Reply::Page(records) = call(i, Action::Page { author, after }, bytes)? else {
            anyhow::bail!("missing page")
        };
        for stored in &records {
            let h = Event::decode(&stored.record)?.header;
            ensure!(h.author == author && h.channel == channel, "wrong source");
            stored.verify(
                network,
                operators[i % operators.len()].credential(),
                h.item()?,
                trust_network::channel::EVENT,
            )?;
        }
        Ok(records)
    };
    let mut heads = vec![];
    let mut live = vec![];
    let mut delays = vec![];
    let (mut writes, mut chat, mut cold, mut repeat, mut idle) = (0, 0, 0, 0, 0);
    let mut peak = 0;
    for sequence in [1, 2] {
        for (i, writer) in authors.iter().enumerate() {
            let start = Instant::now();
            let reply = (sequence == 2).then(|| heads[(i + 1) % count]);
            let header = Header {
                channel,
                author: writer.id(),
                key: terms.body.key,
                terms: reference,
                sequence,
                operation: Id::new()?,
                kind: Kind::Post {
                    work: Id::new()?,
                    revision: 1,
                    reply,
                },
                attachment: None,
            };
            let pending =
                Event::seal(writer, header, &secrets.key, "Water crossed the road", None)?;
            peak = peak.max(serde_json::to_vec(&pending)?.len());
            let request = Action::Append(Box::new(pending.record));
            let Reply::Accepted(receipt) = call(i, request.clone(), &mut writes)? else {
                anyhow::bail!("missing receipt")
            };
            let after = (sequence == 2).then(|| heads[i]);
            let records = page(i, after, &mut chat)?;
            ensure!(
                records == [*receipt.clone()],
                "duplicate or missed live message"
            );
            let pin = Event::pin(&receipt.record)?;
            let event = Event::decode(&receipt.record)?;
            ensure!(
                event.open(&secrets.key)? == "Water crossed the road",
                "wrong plaintext"
            );
            if sequence == 1 {
                heads.push(pin)
            } else {
                delays.push(start.elapsed().as_micros());
            }
            live.push(pin);
            if sequence == 1 && i == 0 {
                let Reply::Accepted(second) = call(i, request, &mut writes)? else {
                    anyhow::bail!("lost retry")
                };
                ensure!(second == receipt, "retry changed acceptance");
            }
        }
    }
    let mut sources = vec![];
    for (i, author) in authors.iter().enumerate() {
        let records = page(i, None, &mut cold)?;
        ensure!(records.len() == 2, "incomplete cold page");
        let last = Event::pin(&records[1].record)?;
        ensure!(
            page(i, Some(last), &mut repeat)?.is_empty(),
            "duplicate alert"
        );
        ensure!(
            matches!(
                call(
                    i,
                    Action::Follow {
                        author: author.id(),
                        after: Some(last)
                    },
                    &mut idle
                )?,
                Reply::Changed(None)
            ),
            "unexpected change"
        );
        // Restore the same private journal shape the host uses after restart.
        let source: Source = serde_json::from_value(
            json!({"channel":channel,"reader":reader,"author":author.id(),"entries":records,"read":1,"gap":false}),
        )?;
        ensure!(source.read == 1, "lost position");
        sources.push(source);
    }
    let view = channels::merge(&terms, &sources, true)?;
    ensure!(
        view.len() == live.len()
            && view
                .iter()
                .all(|e| live.contains(&e.pin) && !e.missing_parent),
        "views diverged"
    );
    delays.sort();
    println!(
        "{}",
        json!({"writers":count,"providers":operators.len(),"events":live.len(),
        "append_bytes_including_retry":writes,"targeted_refresh_bytes":chat,"cold_bytes":cold,
        "repeat_bytes":repeat,"idle_follow_bytes":idle,"max_single_pending_bytes":peak,
        "reply_us_p50":delays[count.div_ceil(2)-1],"reply_us_p95":delays[(count*95).div_ceil(100)-1]})
    );
    Ok(())
}

fn main() -> Result<()> {
    for count in [3, 10, 100] {
        let root = std::env::temp_dir().join(format!("tn-channel-{}", Id::new()?));
        std::fs::create_dir(&root)?;
        let result = run(&root, count);
        std::fs::remove_dir_all(&root)?;
        result?;
    }
    Ok(())
}
