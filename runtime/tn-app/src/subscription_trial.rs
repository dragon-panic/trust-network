//! Test-only host adapter. A synthetic IDS answers real SDK polls. The sink
//! models the last local handoff, without adding a guest subscription effect.
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use trust_network::{
    Address, Id, ResourceClient, Wallet,
    launch::subscription::Subscription,
    resources::{Change, Changes, Collection, Cursor, Notice, Reply, Request, Target},
};

fn cursor(revision: u64) -> Cursor {
    Cursor(Address::of(&revision.to_le_bytes()))
}

fn position(value: Cursor) -> Result<u64> {
    (1..=3)
        .find(|&n| cursor(n) == value)
        .context("unknown trial cursor")
}

pub fn run(sessions: Vec<Vec<String>>) -> Result<Value> {
    let network = Wallet::new()?.credential();
    let provider = Wallet::new()?.credential();
    let collection = Collection::named(Id::new()?, "photos");
    let item = collection.item(Address::of(b"Friday"));
    let target = Target::Collection(collection);
    let (mut polls, mut deliveries, mut stops) = (vec![], vec![], vec![]);
    let mut client = ResourceClient::new(network, provider, |request| {
        let Request::Poll(scope, after) = request else {
            anyhow::bail!("unexpected IDS request")
        };
        ensure!(scope == target, "different collection");
        let after = position(after)?;
        polls.push(after);
        Ok(Reply::Changes(Changes {
            cursor: cursor(after + 1),
            notices: vec![Notice {
                item,
                revision: after + 1,
                change: Change::Replaced,
            }],
        }))
    });
    let mut resume = cursor(1);
    let mut queued = None;
    for session in sessions {
        let mut watch = Subscription::start(&mut client, target, resume)?;
        for event in session {
            match event.as_str() {
                "poll" => {
                    if let Ok(reply) = watch.poll() {
                        ensure!(queued.replace(reply).is_none(), "overwrote a pending reply");
                    }
                }
                "deliver" => {
                    let mut received = None;
                    let reply = queued.take().context("no pending reply")?;
                    let result = watch.deliver(reply, |batch| {
                        received = Some(batch.notices[0].revision);
                        Ok(())
                    });
                    ensure!(result.is_ok() == received.is_some(), "handoff mismatch");
                    deliveries.push(received);
                }
                "stop" => {
                    resume = watch.stop();
                    stops.push(position(resume)?);
                }
                _ => anyhow::bail!("unknown subscription event"),
            }
        }
    }
    Ok(json!({"polls":polls, "deliveries":deliveries, "stops":stops}))
}

#[test]
fn checked_notices_require_the_original_live_session() -> Result<()> {
    let bundle: Value = serde_json::from_str(include_str!("../../../guest-kit/compat/cases.json"))?;
    let case = &bundle["subscription"];
    let observed = run(serde_json::from_value(case["sessions"].clone())?)?;
    assert_eq!(observed, case["expect"]);
    Ok(())
}
