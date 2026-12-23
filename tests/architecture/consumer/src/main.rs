//! An independent consumer using only an attachment, a signer and a transport command.
use std::{env, fs};
use trust_network::{
    Attachment, Authority, Opening, Pattern, Result, Signer, Wallet,
    agent::{Agent, Key},
    resource_channel,
    resources::Collection,
    with_channel,
};

mod document;
mod merkle;
mod observations;
mod read_task;

fn main() -> Result<()> {
    if env::args_os().nth(1).is_some_and(|s| s == "--publications") {
        use trust_network::publications::{Document, Follow, Form, home};
        let owner = Wallet::new()?;
        let network = Wallet::new()?.id();
        let address = home(network, owner.id());
        let mut reader = Follow::new(network, &address.to_string())?;
        let draft = Document {
            title: "Field notes".into(),
            description: String::new(),
            form: Form::Set,
            presentation: None,
            entries: vec![],
        }
        .prepare(network, address.link.item(), 0)?;
        let record = owner.sign(draft.record)?;
        let check = |reader: &mut Follow| {
            reader.refresh(network, owner.credential(), &record, |_| {
                panic!("unexpected stream")
            })
        };
        assert_eq!(check(&mut reader)?.unwrap().document.title, "Field notes");
        assert!(check(&mut reader)?.is_none());
        return Ok(());
    }
    if env::args_os().nth(1).is_some_and(|s| s == "--recovery") {
        use trust_network::{
            ConnectionMethod, Id,
            recovery::{Action, Endpoint, Provider},
        };
        let network = Wallet::new()?;
        let service = Wallet::new()?;
        let caller = Wallet::new()?;
        let route = network.sign(Endpoint {
            service: service.credential(),
            connection: ConnectionMethod {
                method: "unavailable/1".into(),
                endpoint: "ignored".into(),
            },
        })?;
        let status = route.sign(&caller, Some(Id::new()?), Action::GetStatus)?;
        status.verify(caller.credential())?;
        status.body.scope()?;
        assert!(
            route
                .connect(&caller)
                .err()
                .unwrap()
                .to_string()
                .contains("unsupported connection method")
        );
        println!("Verified recovery scope and missing adapter refusal");
        return Ok(());
    }
    if env::args_os().nth(1).is_some_and(|s| s == "--federation") {
        use trust_network::federation::{Agreement, Decision, Receipt, Recognition, Terms};
        let home = Wallet::new()?;
        let family = Wallet::new()?;
        let actor = Wallet::new()?;
        let terms = Terms {
            recipient: family.credential(),
            subject: actor.id(),
            collection: None,
            revision: 1,
            through: 2100000000,
            withdraw: false,
        };
        let key = home.sign(Recognition::Key {
            credential: actor.credential(),
            revision: 1,
        })?;
        let agreement = home.sign(Agreement {
            terms,
            record: Some(key),
        })?;
        let receipt = family.sign(Receipt {
            agreement: agreement.reference()?,
            relied: true,
        })?;
        let decision = Decision { agreement, receipt };
        decision.verify(home.credential(), family.credential())?;
        assert!(
            decision
                .verify(home.credential(), actor.credential())
                .is_err()
        );
        println!("Verified a scoped recognition decision");
        return Ok(());
    }
    if env::args_os().nth(1).is_some_and(|s| s == "--private") {
        use trust_network::resources::{Record, private};
        let owner = Wallet::new()?;
        let item =
            Collection::named(owner.id(), "sample").item(trust_network::Address::of(b"entry"));
        let key = [42; 32];
        let signed = owner.sign(private::encrypt(&key, 1, item, 0, "test/1", b"fruit")?)?;
        Record::verify(&signed, owner.credential(), item, private::SCHEMA)?;
        assert_eq!(private::decrypt(&key, &signed.body, "test/1")?, b"fruit");
        println!("Verified private record with the public SDK");
        return Ok(());
    }
    let mut args = env::args_os().skip(1);
    let attachment = fs::read(args.next().expect("public attachment"))?;
    let pins = Attachment::from_json(&attachment)?;
    let source = args.next().expect("client wallet or --agent");
    if source == "--read-task" {
        return read_task::trial(&attachment, Agent::new(args.next().expect("socket")));
    }
    if source == "--merkle" {
        return merkle::trial(
            &Authority::from_attachment(&attachment)?,
            &Wallet::from_json(&fs::read(args.next().unwrap())?)?,
            args.next().unwrap().to_string_lossy().parse()?,
            args.next().unwrap().to_string_lossy().parse()?,
            &fs::read(args.next().unwrap())?,
            args.next().unwrap() == "gap",
        );
    }
    if source == "--document" {
        return document::trial(
            &Authority::from_attachment(&attachment)?,
            &Wallet::from_json(&fs::read(args.next().unwrap())?)?,
            args.next().unwrap().to_string_lossy().parse()?,
            args.next().unwrap().to_string_lossy().parse()?,
        );
    }
    if source == "--denied-vault" {
        use trust_network::agent::{private::Domain, secrets::Operation};
        let agent = Agent::new(args.next().expect("socket"));
        let collection = Collection {
            subject: args.next().unwrap().to_string_lossy().parse()?,
            collection: args.next().unwrap().to_string_lossy().parse()?,
        };
        let domain = Domain {
            issuer: pins.role("network")?,
            collection,
        };
        assert!(
            matches!(agent.secrets(domain,Operation::List),Err(e) if e.to_string()=="agent denied secrets")
        );
        println!("denied");
        return Ok(());
    }
    if source == "--item"
        || source == "--grouped-item"
        || source == "--tracked-item"
        || source == "--resource-item"
    {
        use trust_network::{
            archive::Pool,
            resources::{Data, address::ResourceAddress},
        };
        let network = Authority::from_attachment(&attachment)?;
        let actor = Wallet::from_json(&fs::read(args.next().unwrap())?)?;
        let address: ResourceAddress = args.next().unwrap().to_string_lossy().parse()?;
        assert_eq!(address.network, Some(network.issuer.id));
        let item = address.link.item();
        let opening = std::time::Instant::now();
        let mut route = network.open_collection(&actor, item.collection)?;
        let mut client = route.client();
        let mut reader = client.open_item(item, address.link.schema())?;
        assert!(address.link.matches(reader.pin()));
        if std::env::var_os("TN_MEASURE_OPEN").is_some() {
            eprintln!("opened_us {}", opening.elapsed().as_micros());
        }
        match reader.data() {
            Data::ByteStream => reader.copy(&(), std::io::stdout())?,
            Data::ArchiveLink { service, .. } => {
                let resource = if source == "--resource-item" {
                    let width = args.next().unwrap().to_string_lossy().parse().unwrap();
                    let double = args.next().unwrap().to_string_lossy().parse().unwrap();
                    Some((width, double))
                } else {
                    None
                };
                let width = if source == "--tracked-item" {
                    let n: u8 = args.next().unwrap().to_string_lossy().parse().unwrap();
                    (n != 0).then_some(n)
                } else if source == "--grouped-item" {
                    Some(args.next().unwrap().to_string_lossy().parse()?)
                } else {
                    None
                };
                let suppliers = args
                    .map(|arg| arg.to_string_lossy().parse())
                    .collect::<Result<Vec<_>>>()?;
                let pool = Pool::connect(&network, &actor, *service, &suppliers, &())?;
                let pool = if source == "--tracked-item" || resource.is_some() {
                    pool.tracked(
                        reader
                            .tracker()
                            .expect("missing authenticated tracker hint"),
                    )?
                } else {
                    pool
                };
                let pool = if let Some((width, double)) = resource {
                    pool.resource(width, double)?
                } else if let Some(width) = width {
                    pool.grouped(width)?
                } else {
                    pool
                };
                reader.copy(&pool, std::io::stdout())?;
            }
        }
        assert!(reader.verified());
        return Ok(());
    }
    if source == "--pool-block" {
        use std::io::Write;
        use trust_network::{archive::Pool, data::Blocks};
        let network = Authority::from_attachment(&attachment)?;
        let actor = Wallet::from_json(&fs::read(args.next().unwrap())?)?;
        let link = args.next().unwrap().to_string_lossy().parse()?;
        let selected = args.next().unwrap().to_string_lossy().parse()?;
        let hash = args.next().unwrap().to_string_lossy().parse()?;
        let pool = Pool::connect(&network, &actor, link, &[selected], &())?;
        let bytes = pool.fetch(link, hash)?;
        assert_eq!(pool.traffic(), [(selected, bytes.len())]);
        std::io::stdout().write_all(&bytes)?;
        return Ok(());
    }
    if source == "--block" {
        use std::io::Write;
        let network = Authority::from_attachment(&attachment)?;
        let actor = Wallet::from_json(&fs::read(args.next().unwrap())?)?;
        let provider = network
            .resolve(args.next().unwrap().to_string_lossy().parse()?)?
            .credential;
        let hash = args.next().unwrap().to_string_lossy().parse()?;
        let bytes = trust_network::archive::open(&network, &actor, provider)?.buy(hash)?;
        std::io::stdout().write_all(&bytes)?;
        return Ok(());
    }
    if source == "--public-home" {
        use trust_network::{
            profiles,
            public::{Evidence, History, Scope},
            publications::{Follow, SCHEMA, home},
            resources::address::ResourceAddress,
        };
        let network = Authority::from_attachment(&attachment)?;
        let actor = Wallet::from_json(&fs::read(args.next().unwrap())?)?;
        let subject = args.next().unwrap().to_string_lossy().parse()?;
        let provider = network
            .locate(
                args.next().unwrap().to_string_lossy().parse()?,
                profiles::DIRECTORY,
            )?
            .credential;
        let mut directory = network.directory(&actor, provider)?;
        let mut history = History::default();
        let mut read = |follow: &mut Follow| -> Result<_> {
            let scope = Scope::Edition(follow.source, SCHEMA.into());
            let Evidence::Edition(proof) = directory.discover(scope, 180, &mut history)? else {
                panic!("wrong proof")
            };
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_secs();
            follow.refresh_public(network.issuer, &proof, now, 180, |_| {
                panic!("expected inline document")
            })
        };
        let address = home(network.issuer.id, subject);
        let home = read(&mut Follow::new(network.issuer.id, &address.to_string())?)?.unwrap();
        let uri: ResourceAddress = home.document.entries[0].references[0].address.parse()?;
        let mut journal = Follow::new(network.issuer.id, &uri.to_string())?;
        let selection = read(&mut journal)?.unwrap();
        assert!(read(&mut journal)?.is_none());
        println!(
            "{} {}",
            selection.document.title,
            selection.new_entries.len()
        );
        return Ok(());
    }
    if source == "--directory" {
        let network = Authority::from_attachment(&attachment)?;
        let actor = Wallet::from_json(&fs::read(args.next().unwrap())?)?;
        let service = network
            .resolve(args.next().unwrap().to_string_lossy().parse()?)?
            .credential;
        let mut directory = network.directory(&actor, service)?;
        let page = directory.lookup(trust_network::Address::of(b"orchard"), None)?;
        assert!(page.complete && page.next.is_none());
        assert_eq!(page.records.len(), 2);
        assert_ne!(page.records[0].issuer.id, page.records[1].issuer.id);
        let mut values: Vec<_> = page
            .records
            .into_iter()
            .map(|r| r.body.value.unwrap())
            .collect();
        values.sort();
        assert_eq!(values, [vec![], vec![0, 255, 0]]);
        println!("two independent publishers");
        return Ok(());
    }
    if source == "--personal" {
        let network = Authority::from_attachment(&attachment)?;
        let bootstrap = Authority::bootstrap(network.issuer, &network.connection_method()?)?;
        assert_eq!(
            bootstrap.resolve(network.issuer.id)?.credential,
            network.issuer
        );
        use std::time::{Duration, Instant};
        use trust_network::Delivery;
        let expired = network.with_delivery(Delivery {
            deadline: Some(Instant::now()),
            max_nanocents: u64::MAX,
            ..Delivery::default()
        });
        assert_eq!(expired.delivery().max_nanocents, 0);
        let deadline = Some(Instant::now() + Duration::from_secs(30));
        let limits = Delivery {
            deadline,
            ..Delivery::default()
        };
        let error = expired
            .with_delivery(limits)
            .resolve(network.issuer.id)
            .unwrap_err();
        assert_eq!(
            error.downcast::<std::io::Error>()?.kind(),
            std::io::ErrorKind::TimedOut
        );
        let network = network.with_delivery(limits);
        let ids = pins.role("ids")?;
        let owner = args
            .next()
            .expect("subject GUID")
            .to_string_lossy()
            .parse()?;
        let (credential, host, _) = network.public_provider(owner)?;
        assert_eq!(credential.id, owner);
        assert_eq!(host.issuer, ids);
        let (profile, route) = network.detailed_service(ids.id, "ids/2")?;
        profile.verify(ids)?;
        let public = network.resolve(ids.id)?;
        assert!(public.assignment.is_none());
        let offering = public
            .services
            .iter()
            .find(|item| item.body.profile == "ids/2")
            .unwrap();
        offering.verify(ids)?;
        assert_eq!(network.locate(ids.id, "ids/2")?.endpoint, route.endpoint);
        assert!(network.locate(ids.id, "ids/42").is_err());
        assert_eq!(route.credential, ids);
        assert_eq!(route.endpoint, host.endpoint);
        println!("Verified public placement and signed IDS route");
        return Ok(());
    }
    if source == "--persona" || source == "--different" || source == "--network" {
        let agent = Agent::new(args.next().expect("agent socket"));
        let authority = (source == "--network")
            .then(|| Authority::from_attachment(&attachment))
            .transpose()?;
        let actor = agent.persona(authority.as_ref(), source == "--different")?;
        println!("{}", actor.id());
        for line in std::io::stdin().lines() {
            let role = line?;
            if role == "close" {
                break;
            }
            let result = Opening::begin(
                pins.role("network")?.id,
                &actor,
                pins.role(&role)?,
                &trust_network::profiles::for_role(&role)
                    .expect("service role")
                    .name,
            );
            println!("{}", if result.is_ok() { "signed" } else { "denied" });
        }
        return actor.close();
    }
    if source == "--editors" {
        return observations::editors(Agent::new(args.next().expect("agent socket")));
    }
    if source == "--observed-circuit" || source == "--lock-circuit" {
        let agent = Agent::new(args.next().expect("agent socket"));
        return observations::circuit(pins, agent, args.collect(), source == "--lock-circuit");
    }
    if source == "--agent" {
        let agent = Agent::new(args.next().expect("agent socket"));
        return query(pins, agent.persona(None, false)?, args.collect());
    }
    if source == "--check-denials" {
        let agent = Agent::new(args.next().expect("agent socket"));
        assert!(agent.applications().is_err());
        assert!(agent.keys().is_err());
        for name in ["personal", "missing"] {
            assert!(agent.select(name, "initial").is_err());
            assert!(agent.create(name, "winter").is_err());
            assert!(
                agent
                    .import(name, "initial", std::path::Path::new("absent"))
                    .is_err()
            );
            let actor = agent.signer(Key {
                identity: name.into(),
                name: "initial".into(),
                credential: pins.role("mira")?,
            });
            let error = Opening::begin(
                pins.role("network")?.id,
                &actor,
                pins.role("calculator")?,
                "addition/1",
            )
            .err()
            .expect("pinned call denied");
            assert_eq!(error.to_string(), "agent denied connect");
        }
        return Ok(());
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
        let stored = with_channel(
            &peer[2..],
            network.id,
            &actor,
            provider,
            "ids/2",
            |channel| {
                resource_channel(network, provider, channel).read(item, "media/watchlist-entry/1")
            },
        )?;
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
            Some("media/archive-webm-av1-opus/1" | "media/indexed-webm-av1-opus/1")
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
        "addition/1",
        |channel| channel.call(Pattern::Query, &(19_i64, 23_i64)),
    )?;
    assert_eq!(answer, 42);
    println!("{answer}");
    Ok(())
}
