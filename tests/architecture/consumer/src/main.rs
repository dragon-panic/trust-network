//! An independent consumer using only an attachment, a signer and a transport command.
use std::{env, fs};
use trust_network::{
    Attachment, Pattern, Result, Signer, Wallet,
    agent::{Agent, Key},
    resource_channel,
    resources::Collection,
    with_channel,
};

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let pins = Attachment::from_json(&fs::read(args.next().expect("public attachment"))?)?;
    let source = args.next().expect("client wallet or --agent");
    if source == "--agent" {
        let agent = Agent::new(args.next().expect("agent socket"));
        let actor = agent.signer(Key {
            identity: "mira".into(),
            name: "initial".into(),
            credential: pins.role("mira")?,
        });
        return query(pins, actor, args.collect());
    }
    query(pins, Wallet::from_json(&fs::read(source)?)?, args.collect())
}

fn query(pins: Attachment, actor: impl Signer, peer: Vec<std::ffi::OsString>) -> Result<()> {
    if peer.first().is_some_and(|arg| arg == "--watchlist") {
        let key = peer
            .get(1)
            .expect("edition reference")
            .to_string_lossy()
            .parse()?;
        let item = Collection::named(pins.role("mira")?.id, "media/watchlist/1").item(key);
        let network = pins.role("network")?;
        let provider = pins.role("ids")?;
        let stored = with_channel(&peer[2..], network.id, &actor, provider, |channel| {
            resource_channel(network, provider, channel).read(item, "media/watchlist-entry/1")
        })?;
        let entry = stored.record.body.content.json()?;
        let pinned = entry["edition"].as_array().is_some_and(|bytes| {
            bytes.len() == 32
                && bytes
                    .iter()
                    .zip(key.as_bytes())
                    .all(|(v, b)| v.as_u64() == Some(u64::from(*b)))
        });
        let supported = matches!(
            entry["edition_schema"].as_str(),
            Some("kerux/vod-mpegts/1" | "kerux/vod-mpegts/2")
        );
        let valid_note = entry
            .get("note")
            .is_some_and(|v| v.is_null() || v.as_str().is_some_and(|note| note.len() <= 4096));
        if !pinned || !supported || !valid_note {
            return Err(trust_network::Error::msg("invalid watchlist entry"));
        }
        println!("{entry}");
        return Ok(());
    }
    let answer: i64 = with_channel(
        &peer,
        pins.role("network")?.id,
        &actor,
        pins.role("calculator")?,
        |channel| channel.call(Pattern::Query, &(19_i64, 23_i64)),
    )?;
    assert_eq!(answer, 42);
    println!("{answer}");
    Ok(())
}
