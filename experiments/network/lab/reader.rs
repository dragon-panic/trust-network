//! Guest process. Keep a single IDS circuit open through withdrawal.
use anyhow::{Result, ensure};
use client::{
    Authority, Decision,
    direct::{Attached, Installation},
};
use std::{
    fs,
    io::{self, Write},
};
use trust_network::{
    Opening, Refusal, agent::Agent, profiles, resources::address::ResourceAddress,
};

fn main() -> Result<()> {
    let saved = fs::read("client/networks/home")?;
    let pin = serde_json::from_slice::<Authority>(&saved)?;
    let record: serde_json::Value = serde_json::from_slice(&saved)?;
    let attachment: Attached = serde_json::from_value(record["direct"].clone())?;
    let link: Installation = serde_json::from_slice(&fs::read("client/links/home")?)?;
    let net = link.connect(&pin, &attachment)?;
    let agent = Agent::new("client/agent.sock");
    let name = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("expected a reader"))?;
    if name == "race" {
        let offer = std::env::args()
            .nth(2)
            .ok_or_else(|| anyhow::anyhow!("missing offer"))?
            .parse()?;
        return race(&net, &agent, offer);
    }
    let reader = agent.select(&name, "initial")?;
    let address: ResourceAddress = fs::read_to_string("friday")?.parse()?;
    let item = address.link.item();
    let schema = address.link.schema();

    // The same registered actor can open the IDS but cannot ask the IRS to
    // admit someone else's session on a provider's behalf.
    let storage = attachment.access.body.storage;
    let opening = Opening::begin(net.issuer.id, &reader, storage, profiles::IDS)?;
    let error = net
        .ask(Decision::Admit(Box::new(opening.request)))
        .err()
        .ok_or_else(|| anyhow::anyhow!("admission callback exposed"))?;
    ensure!(
        error.is::<Refusal>() && error.to_string() == "operation unavailable on the reader link",
        "{error:#}"
    );
    let mut route = net.open_collection(&reader, item.collection)?;
    let stored = route.client().read(item, schema)?;
    let exact = stored.verify(net.issuer, storage, item, schema)?;
    ensure!(address.link.matches(&exact), "wrong Friday revision");
    println!("verified");
    io::stdout().flush()?;
    let mut command = String::new();
    io::stdin().read_line(&mut command)?;
    ensure!(command == "withdrawn\n", "missing withdrawal");
    let failure = route.client().read(item, schema).unwrap_err();
    ensure!(
        failure.is::<Refusal>(),
        "expected an explicit refusal, got {failure:#}"
    );
    println!("refused");
    Ok(())
}

/// Both claims travel on one QUIC connection. Only the registrar serializes
/// the decision. The CLI must be able to recover the winning receipt.
fn race(net: &Authority, agent: &Agent, offer: trust_network::Id) -> Result<()> {
    let readers = [
        agent.select("jo", "initial")?,
        agent.select("lee", "initial")?,
    ];
    let barrier = std::sync::Barrier::new(2);
    let results = std::thread::scope(|scope| {
        readers
            .each_ref()
            .map(|actor| {
                scope.spawn(|| {
                    barrier.wait();
                    client::invitation::redeem(net, actor, offer)
                })
            })
            .map(|task| task.join().unwrap())
    });
    let (name, receipt, refusal) = match results {
        [Ok(a), Err(b)] => ("jo", a, b),
        [Err(a), Ok(b)] => ("lee", b, a),
        _ => anyhow::bail!("expected exactly one successful enrollment"),
    };
    ensure!(
        refusal.is::<Refusal>() && refusal.to_string() == "offer already claimed",
        "{refusal:#}"
    );
    println!("{}", serde_json::json!({"winner":name, "receipt":receipt}));
    Ok(())
}
