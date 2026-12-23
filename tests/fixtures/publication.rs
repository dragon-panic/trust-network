//! One process per participant. The supervisor supplies a pinned attachment
//! and sends a newline only when every reader has reached the same barrier.
use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::{
    collections::BTreeMap,
    io::{self, BufRead, Write},
    path::Path,
    time::Instant,
};
use trust_network::{
    Authority, Credential, Id, Wallet, archive, cas, local_operator as op,
    public::{Evidence, History, Release, Scope, edition},
    publications::{Document, Follow, SCHEMA, home},
    resources::{Content, Definition, Link, Payload, Record, address::ResourceAddress},
};

const MEDIA: &str = "garden/video/1";
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    let network: Authority = store::load(Path::new(&args[1]))?;
    let actor = Wallet::new()?;
    let start = Instant::now();
    op::enroll(&network, &actor)?;
    let archive: Credential = serde_json::from_str(&args[3])?;
    op::permit(
        &network,
        trust_network::Id::new()?,
        actor.id(),
        archive.id,
        true,
    )?;
    if args[2] == "publish" {
        let address = home(network.issuer.id, actor.id());
        let c = address.link.item().collection;
        op::assign(&network, &actor, c)?;
        let mut route = network.open_collection(&actor, c)?;
        let assignment = route.resolution().body.assignment.clone().unwrap();
        let rev = route.revision();
        let mut client = route.client();
        client.define(Definition {
            collection: c,
            schemas: vec![SCHEMA.into(), MEDIA.into()],
            metadata: Default::default(),
        })?;
        network.disclose_placement(&actor, assignment.clone())?;
        let bytes = b"The water turns at 2:35.\n".repeat(40);
        let mut objects = BTreeMap::new();
        let (share, _) = cas::merkle::pack(
            bytes.as_slice(),
            bytes.len() as u64,
            cas::Mode::Small,
            |h, b| {
                objects.insert(h, b.to_vec());
                Ok(())
            },
        )?;
        let item = c.item(trust_network::Address::of(b"water"));
        let link = Link::Address {
            item,
            schema: MEDIA.into(),
        };
        let uri = ResourceAddress {
            network: address.network,
            link: link.clone(),
        };
        let record = actor.sign(Record {
            item,
            schema: MEDIA.into(),
            revision: 1,
            content: Content::MerkleV1 {
                payload: Payload::of(&bytes),
                root: share.root,
                previous: None,
            },
        })?;
        let pin = client.submit_data(rev, record.clone(), bytes.as_slice())?;
        let mut seed = archive::open(&network, &actor, archive)?;
        seed.deposit(Id::new()?, &objects, u64::MAX)?;
        let mut check = archive::open(&network, &actor, archive)?;
        trust_network::data::Edition::open(
            &pin,
            &record,
            actor.credential(),
            &serde_json::to_vec(&share)?,
        )?
        .copy(|h| check.buy(h), io::sink())?;
        let movie = network.change_release(
            &actor,
            &link,
            0,
            Some(Release {
                pin,
                material: Some(share),
            }),
        )?;
        let doc: Document = serde_json::from_value(
            json!({"title":"Field notes","form":"feed","entries":[{"id":"ditch","references":[{"name":"watch","address":uri.to_string()}]}]}),
        )?;
        let head = client.submit(
            rev,
            actor.sign(
                doc.prepare(network.issuer.id, address.link.item(), 0)?
                    .record,
            )?,
        )?;
        let journal = network.change_release(
            &actor,
            &address.link,
            0,
            Some(Release {
                pin: head,
                material: None,
            }),
        )?;
        if let Some(mirror) = args.get(4) {
            let m: Credential = serde_json::from_str(mirror)?;
            op::permit(&network, trust_network::Id::new()?, actor.id(), m.id, true)?;
            let mut client = network.directory(&actor, m)?;
            for proof in [movie, journal] {
                client.seed(Evidence::Edition(Box::new(proof)))?;
            }
        }
        println!(
            "{}",
            json!({"subject":actor.id().to_string(),"ids":assignment.locator.ids.id.to_string(),"bytes":bytes.len(),"stock":objects.values().map(Vec::len).sum::<usize>()})
        );
        return Ok(());
    }
    let subject = args[2].parse()?;
    let mirror: Option<Credential> = serde_json::from_str(&args[4])?;
    if let Some(m) = mirror {
        op::permit(&network, trust_network::Id::new()?, actor.id(), m.id, true)?;
        if let Some(ids) = args.get(5) {
            op::permit(
                &network,
                trust_network::Id::new()?,
                m.id,
                ids.parse()?,
                true,
            )?;
        }
    }
    let attach = start.elapsed().as_micros();
    println!("{{}}");
    io::stdout().flush()?;
    io::stdin().read_line(&mut String::new())?;
    let circuits = Instant::now();
    let mut client = mirror.map(|m| network.directory(&actor, m)).transpose()?;
    let mut supplier = archive::open(&network, &actor, archive)?;
    let address = home(network.issuer.id, subject);
    let mut follow = Follow::new(network.issuer.id, &address.to_string())?;
    let mut history = History::default();
    println!(
        "{}",
        json!({"attached_us":attach,"circuits_us":circuits.elapsed().as_micros()})
    );
    io::stdout().flush()?;
    let mut saved = None;
    for command in io::stdin().lock().lines() {
        let command = command?;
        let started = Instant::now();
        if command == "payload" {
            let (pin, proof) = saved.as_ref().context("no edition")?;
            let mut content = edition(network.issuer, pin, proof)?;
            content.copy(|h| supplier.buy(h), io::sink())?;
            ensure!(content.verified(), "incomplete delivery");
            println!("{}", json!({"us":started.elapsed().as_micros()}));
        } else {
            let mut fetch = |target: &Link| -> Result<_> {
                if let Some(c) = client.as_mut() {
                    let scope = Scope::Edition(target.item(), target.schema().into());
                    let max_age = if matches!(command.as_str(), "expiry" | "unchanged") {
                        4
                    } else {
                        240
                    };
                    let Evidence::Edition(p) = c.discover(scope, max_age, &mut history)? else {
                        anyhow::bail!("wrong scope")
                    };
                    Ok(*p)
                } else {
                    network.public_copy(&actor, target)
                }
            };
            let proof = fetch(&address.link)?;
            let accepted = proof.accepted.context("withdrawn")?;
            let changed = follow.refresh(
                network.issuer.id,
                accepted.resolution.body.credential,
                &accepted.record,
                |_| anyhow::bail!("unexpected stream"),
            )?;
            let alerts = changed.as_ref().map_or(0, |s| s.new_entries.len());
            if let Some(selection) = changed {
                let target: ResourceAddress = selection.document.entries[0].references[0]
                    .address
                    .parse()?;
                let movie = fetch(&target.link)?;
                let pin = movie
                    .observation
                    .body
                    .release
                    .as_ref()
                    .context("no recording")?
                    .pin
                    .clone();
                saved = Some((pin, movie));
            }
            println!(
                "{}",
                json!({"us":started.elapsed().as_micros(),"alerts":alerts})
            );
        }
        io::stdout().flush()?;
    }
    Ok(())
}
