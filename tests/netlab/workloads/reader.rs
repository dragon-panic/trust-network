//! Guest process. Keep a single IDS circuit open through withdrawal.
use anyhow::{Context, Result, ensure};
use client::{
    Authority, Decision,
    direct::{Attached, Installation},
};
use std::{
    fs,
    io::{self, Write},
};
use trust_network::{
    Address, Opening, Refusal, Signer,
    agent::Agent,
    profiles,
    resolution::Lookup,
    resources::{Definition, Link, Query, address::ResourceAddress},
};

fn refused<T>(result: Result<T>, reason: &str) -> Result<()> {
    let error = result.err().context("unexpected success")?;
    ensure!(
        error.is::<Refusal>() && error.to_string() == reason,
        "{error:#}"
    );
    Ok(())
}

fn main() -> Result<()> {
    let saved = fs::read("client/networks/home")?;
    let pin = serde_json::from_slice::<Authority>(&saved)?;
    let record: serde_json::Value = serde_json::from_slice(&saved)?;
    let direct = record.get("direct").is_some_and(|v| !v.is_null());
    let net = if direct {
        let attachment: Attached = serde_json::from_value(record["direct"].clone())?;
        let link: Installation = serde_json::from_slice(&fs::read("client/links/home")?)?;
        link.connect(&pin, &attachment)?
    } else {
        Authority::bootstrap(pin.issuer, &pin.connection_method()?)?
    };
    let net = net.with_delivery(client::Delivery {
        deadline: Some(std::time::Instant::now() + std::time::Duration::from_secs(30)),
        ..Default::default()
    });
    let agent = Agent::new("client/agent.sock");
    let name = std::env::args()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("expected a reader"))?;
    if name == "race" {
        let offer = std::env::args()
            .nth(2)
            .ok_or_else(|| anyhow::anyhow!("missing offer"))?
            .parse()?;
        return race(&net, &agent, offer, direct);
    }
    let reader = agent.select(&name, "initial")?;
    let address: ResourceAddress = fs::read_to_string("friday")?.parse()?;
    let item = address.link.item();
    let schema = address.link.schema();

    let collection = item.collection;
    let lookup = Lookup::new(collection.subject, Some(collection.collection))?;
    let mode = std::env::args().nth(2).context("missing stage")?;
    match mode.as_str() {
        "enrolled" | "storage" => {
            return refused(
                net.private_lookup(&reader, &lookup),
                "circuit permission denied",
            );
        }
        "directory" => {
            net.private_lookup(&reader, &lookup)?;
            return refused(
                net.open_collection(&reader, collection),
                "circuit permission denied",
            );
        }
        "lookup" => return refused(net.private_lookup(&reader, &lookup), "private assignment"),
        "granted" | "range" => (),
        _ => anyhow::bail!("unexpected reader stage"),
    }
    if mode == "range" {
        let sample: ResourceAddress = fs::read_to_string("sample")?.parse()?;
        let mut route = net.open_item_read(&reader, sample.link.item())?;
        let mut client = route.client();
        let mut data = client.open_item(sample.link.item(), sample.link.schema())?;
        ensure!(matches!(&sample.link, Link::Revision(pin) if pin == data.pin()));
        let mut bytes = Vec::new();
        data.range(131_000..131_200, &(), &mut bytes)?;
        ensure!(
            bytes.len() == 200 && !data.verified(),
            "expected a partial read"
        );
        ensure!(
            Address::of(&bytes).to_string() == fs::read_to_string("range_digest")?,
            "wrong range"
        );
        return Ok(());
    }
    let mut route = net.open_collection(&reader, collection)?;
    let assignment = route
        .resolution()
        .body
        .assignment
        .as_ref()
        .context("missing placement")?;
    let storage = assignment.locator.ids;
    if direct {
        let opening = Opening::begin(net.issuer.id, &reader, storage, profiles::IDS)?;
        refused(
            net.ask(Decision::Admit(Box::new(opening.request))),
            "operation unavailable on the reader link",
        )?;
        let error = client::local_operator::permit(
            &net,
            trust_network::Id::new()?,
            reader.id(),
            storage.id,
            true,
        )
        .unwrap_err();
        ensure!(
            error.to_string().contains("unsupported connection method"),
            "{error:#}"
        );
        refused(
            route.client().define(Definition {
                collection,
                metadata: Default::default(),
                schemas: vec![schema.to_owned()],
            }),
            "storage operation unavailable on the reader link",
        )?;
    }
    refused(
        route.client().list(Query {
            collection,
            schema: None,
            linked_to: None,
            after: None,
            limit: 1,
        }),
        if direct {
            "storage operation unavailable on the reader link"
        } else {
            "resource permission denied"
        },
    )?;
    let stored = route.client().read(item, schema)?;
    let exact = stored.verify(net.issuer, storage, item, schema)?;
    ensure!(
        matches!(&address.link, Link::Revision(pin) if pin == &exact),
        "wrong Friday revision"
    );
    ensure!(stored.record.body.content.inline() == Some(&b"Meet at the orchard"[..]));
    drop(route);
    // Re-open through the same route under a confirmed item limit. Keep
    // this session through withdrawal so both gates must pass each time.
    let mut route = net.open_item_read(&reader, item)?;
    refused(route.client().describe(collection), "outside circuit limit")?;
    ensure!(
        route.client().read(item, schema)? == stored,
        "different limited result"
    );
    println!(
        "{}",
        serde_json::json!({"revision": exact.revision, "direct":direct})
    );
    io::stdout().flush()?;
    let mut command = String::new();
    io::stdin().read_line(&mut command)?;
    ensure!(command == "withdrawn\n", "missing withdrawal");
    match route.client().read(item, schema) {
        Ok(_) => println!("allowed"),
        Err(error) => {
            refused::<()>(Err(error), "resource permission denied")?;
            println!("item");
        }
    }
    Ok(())
}

/// Only the registrar serializes the decision. The CLI recovers the winning receipt.
fn race(net: &Authority, agent: &Agent, offer: trust_network::Id, direct: bool) -> Result<()> {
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
    // The Unix operator returns a plain rejection string. The LAN circuit carries a Refusal.
    ensure!(
        (!direct || refusal.is::<Refusal>()) && refusal.to_string() == "offer already claimed",
        "{refusal:#}"
    );
    let winner = &readers[usize::from(name == "lee")];
    ensure!(net.resolve(winner.id())?.credential == winner.credential());
    println!(
        "{}",
        serde_json::json!({"winner":name, "receipt":receipt, "subject":winner.id().to_string()})
    );
    Ok(())
}
