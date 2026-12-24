use super::*;
use archive::Archive;
use carriage::Class;
use membership::{Activation, Offer, Pass, Purchase};
use screening::access::Membership;
use std::collections::BTreeMap;

fn provision() -> Result<Network> {
    fs::create_dir("wallets")?;
    let mut roles = BTreeMap::new();
    for role in [
        "network",
        "publisher",
        "collection",
        "payment",
        "clearer",
        "arbiter",
        "cache",
        "replacement",
    ] {
        let wallet = Wallet::new()?;
        store::save(Path::new(&format!("wallets/{role}.json")), &wallet)?;
        roles.insert(role.to_owned(), wallet.credential());
    }
    roles.insert("ncs".into(), roles["network"]);
    let attachment = Attachment {
        profile: "trust-internet-lab/1".into(),
        collection: roles["network"].id,
        roles,
    };
    store::save(Path::new("attachment.json"), &attachment)?;
    let lab = Network::open(&std::env::current_dir()?)?;
    let issuer = lab.wallet("network")?;
    for role in ["network", "publisher", "collection", "cache", "replacement"] {
        let wallet = lab.wallet(role)?;
        lab.directory()?.register(
            &issuer,
            wallet.sign(Registration {
                network: issuer.id(),
                recovery: issuer.credential(),
            })?,
            None,
        )?;
    }
    Ok(lab)
}

fn publish(lab: &Network, fixture: &str) -> Result<(indexed::Draft, Signed<Offer>)> {
    ensure!(
        Command::new("/usr/bin/python3")
            .args([
                "-ISB",
                fixture,
                "--fixture",
                "source",
                "320x180",
                "25",
                "1",
                "4",
                "1200k",
                "64k"
            ])
            .status()?
            .success(),
        "failed to prepare edition"
    );
    let publisher = lab.wallet("publisher")?;
    let through = now()? + 3600;
    let edition = indexed::publish(
        &publisher,
        Path::new("source/film.m3u8"),
        TITLE,
        Path::new("stage"),
        Path::new("edition"),
    )?;
    let draft: indexed::Draft = store::load(Path::new("stage/draft.json"))?;
    ensure!(
        draft.data.len() > 1 && draft.index.len() == 1,
        "need an index and two data blocks"
    );
    let stock = cas::Blocks::at(Path::new("stage/blocks"));
    let blobs = draft
        .index
        .iter()
        .chain(&draft.data)
        .map(|h| Ok((*h, stock.get(*h)?)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    let mut receipts = vec![];
    for role in ["cache", "replacement"] {
        let archive = lab.wallet(role)?;
        let provider = Archive::at(&lab.providers, &archive);
        provider.provision(publisher.id(), 0, 10 << 20)?;
        lab.ncs()?.permit(
            &lab.wallet("network")?,
            trust_network::Id::new()?,
            publisher.id(),
            archive.id(),
            true,
        )?;
        let stored = lab.session(&publisher, &archive, profiles::ARCHIVE, |c| {
            market::ArchiveClient::new(publisher.id(), archive.credential(), |pattern, request| {
                c.call(pattern, &request, |actor, r| {
                    provider.handle(actor, r, now()?)
                })
            })
            .deposit(Id::new()?, &blobs, through)
        })?;
        for r in stored {
            receipts.push(r.reference()?);
        }
    }
    let offer = publisher.sign(Offer {
        edition: edition.reference()?,
        root: edition.body.root,
        logical_bytes: edition.body.logical_bytes,
        key_service: lab.attachment.role("collection")?,
        delegate: None,
        custodian: lab.attachment.role("payment")?,
        clearer: lab.attachment.role("clearer")?,
        credits: 1,
        through,
        receipts,
    })?;
    Ok((draft, offer))
}

// Signed evidence of a pre-existing one-credit membership for this fixture.
// The transit experiment issues no payment instruction to a real account.
fn membership(lab: &Network, offer: Signed<Offer>, app: &Application) -> Result<Pass> {
    let accepted = &app.accepted;
    let viewer = app.registration.issuer;
    accepted.verify(viewer)?;
    ensure!(accepted.body.offer == offer.reference()?);
    let obligation = Address::of(&serde_json::to_vec(&(
        "membership/access/1",
        offer.reference()?,
        viewer.id,
    ))?);
    let terms =
        swarm::settlement::funding(lab, obligation, viewer, offer.issuer, 1, offer.body.through)?;
    let custodian = lab.wallet("payment")?;
    let funds = custodian.sign(terms.clone())?;
    let instruction = lab.wallet("clearer")?.sign(payment::Instruction {
        order: terms.order,
        reservation: funds.reference()?,
        payee: terms.payee.id,
        unit: terms.unit,
        amount: 1,
    })?;
    let posting = custodian.sign(payment::Posting {
        order: terms.order,
        payee: terms.payee.id,
        unit: terms.unit,
        paid: 1,
        released: 0,
        instruction: instruction.reference()?,
    })?;
    let activation = lab.wallet("collection")?.sign(Activation {
        grant: Membership {
            service: offer.body.key_service,
            member: viewer.id,
            release: offer.body.root,
            through: terms.through,
        },
        accepted: accepted.reference()?,
        posting: posting.reference()?,
    })?;
    let pass = Pass {
        purchase: Purchase {
            offer,
            accepted: accepted.clone(),
            funds,
            posting,
        },
        activation,
    };
    pass.verify(lab, viewer.id)?;
    Ok(pass)
}

fn stock(lab: &Network, role: &str, stream: endpoint::Stream) -> Result<()> {
    let (input, output) = stream.split();
    endpoint::serve(
        lab,
        input,
        output,
        &[(role, profiles::ARCHIVE)],
        |_, signer, actor, request| {
            ensure!(
                matches!(
                    request,
                    market::Request::StockQuote(_) | market::Request::Fetch { .. }
                ),
                "read only"
            );
            Archive::at(&lab.providers, signer).handle(actor, request, now()?)
        },
    )
}

#[derive(Serialize, Deserialize)]
struct Workshop {
    class: Class,
    standing: Id,
    east: Vec<u8>,
    peer: Vec<u8>,
    viewer: Credential,
    pass: Pass,
    line: Identity,
    alt: Identity,
    key: Identity,
    first: Identity,
    second: Identity,
}

pub fn host() -> Result<()> {
    if restoring() {
        return serve(store::load(Path::new("startup.json"))?);
    }
    let neighbors: Neighbors = read()?;
    let class = Class::new(
        neighbors.offer,
        std::env::args().nth(2).as_deref() == Some("screen-exit"),
    )?;
    let lab = provision()?;
    let (draft, offer) = publish(&lab, "/work/fixture.py")?;
    let issuer = lab.wallet("network")?;
    let (line, alt, key, first, second) = (
        Identity::generate()?,
        Identity::generate()?,
        Identity::generate()?,
        Identity::generate()?,
        Identity::generate()?,
    );
    let proof = |role, identity: &Identity, profile: &str| {
        lab.wallet(role)?.sign(ServiceBinding {
            network: issuer.credential(),
            destination: Id::new()?,
            profile: profile.to_owned(),
            certificate: identity.certificate().into(),
            from: now()?,
            until: now()? + 600,
        })
    };
    write(Pins {
        roles: lab.attachment.clone(),
        workshop: line.certificate().into(),
        alt: alt.certificate().into(),
        keydesk: proof("collection", &key, ISSUE)?,
        primary: proof("cache", &first, profiles::ARCHIVE)?,
        replacement: proof("replacement", &second, profiles::ARCHIVE)?,
        edition: draft.edition.clone(),
        offer: offer.clone(),
        decoded: decoded("source/film.webm")?,
    })?;
    let app: Application = read()?;
    let pass = membership(&lab, offer, &app)?;
    let viewer = app.registration.issuer;
    lab.directory()?.register(&issuer, app.registration, None)?;
    for role in ["collection", "cache"] {
        lab.ncs()?.permit(
            &issuer,
            trust_network::Id::new()?,
            viewer.id,
            lab.attachment.role(role)?.id,
            true,
        )?;
    }

    write(class.beneficiary())?;
    let standing = class.standing(&app.roof, line.certificate())?;
    restart(&Workshop {
        class,
        standing,
        east: neighbors.east,
        peer: app.alt,
        viewer,
        pass,
        line,
        alt,
        key,
        first,
        second,
    })
}

fn serve(config: Workshop) -> Result<()> {
    let Workshop {
        class,
        standing,
        east,
        peer,
        viewer,
        pass,
        line,
        alt,
        key,
        first,
        second,
    } = config;
    class.recover(standing)?;
    let lab = Arc::new(Network::open(&std::env::current_dir()?)?);
    let issuer = lab.wallet("network")?;
    let draft: indexed::Draft = store::load(Path::new("stage/draft.json"))?;
    draft.edition.verify(lab.attachment.role("publisher")?)?;
    pass.verify(&lab, viewer.id)?;
    ensure!(draft.edition.reference()? == pass.purchase.offer.body.edition);
    let main = bind(&line, east, "line0")?;
    write("ready")?;
    let link = main.accept()?;
    let binding = READER.egress.reverse();
    let (_, stream) = link.accept()?.serve(&[(binding, &key)])?;
    let (input, output) = stream.split();
    let issuer_lab = lab.clone();
    thread::spawn(move || {
        let result = endpoint::serve(
            &issuer_lab,
            input,
            output,
            &[("collection", ISSUE)],
            |_, signer, actor, request: Address| {
                ensure!(
                    actor.for_service(signer.credential(), Pattern::Query)? == viewer
                        && request == pass.activation.body.accepted
                        && now()? <= pass.purchase.offer.body.through
                );
                Ok((pass.clone(), draft.child.clone()))
            },
        );
        if let Err(e) = result {
            eprintln!("desk closed: {e:#}");
        }
    });
    let (_, stream) = link.accept()?.serve(&[(binding, &first)])?;
    let stock_lab = lab.clone();
    thread::spawn(move || {
        if let Err(e) = stock(&stock_lab, "cache", stream) {
            eprintln!("stock closed: {e:#}");
        }
    });

    expect("authorize")?;
    let line = class.authorize(&peer, alt.certificate())?;
    let fallback = bind(&alt, peer, "alt0")?;
    write("authorized")?;
    let direct = fallback.accept()?;
    let stream = line.stream(&direct, &first)?;
    let stock_lab = lab.clone();
    thread::spawn(move || {
        if let Err(e) = stock(&stock_lab, "cache", stream) {
            eprintln!("fallback closed: {e:#}");
        }
    });
    let receipt = read()?;
    class.close(&line, standing, receipt)?;

    // The original service and carrier leave. Grant a separate, free local
    // agreement on C for a fresh connection to the second cache.
    lab.ncs()?.permit(
        &issuer,
        trust_network::Id::new()?,
        viewer.id,
        lab.attachment.role("cache")?.id,
        false,
    )?;
    lab.ncs()?.permit(
        &issuer,
        trust_network::Id::new()?,
        viewer.id,
        lab.attachment.role("replacement")?.id,
        true,
    )?;
    write("replacement")?;
    let replacement = fallback.accept()?;
    ensure!(replacement.hop().session != direct.hop().session);
    let (_, stream) = replacement
        .accept()?
        .serve(&[(DIRECT.reverse(), &second)])?;
    thread::spawn(move || stock(&lab, "replacement", stream));
    expect("decoded")?;
    write("complete")
}

// The offline launcher provides a private empty directory. Compare the same
// film preparation and verified Archive exchange with a local FIFO.
pub fn fifo() -> Result<()> {
    use endpoint::pipe;
    let lab = provision()?;
    let (draft, offer) = publish(&lab, "/work/tests/media/webm.py")?;
    let network = lab.wallet("network")?;
    let viewer = Wallet::new()?;
    let provider = lab.attachment.role("cache")?;
    let registration = viewer.sign(Registration {
        network: network.id(),
        recovery: network.credential(),
    })?;
    lab.directory()?
        .register(&network, registration.clone(), None)?;
    lab.ncs()?.permit(
        &network,
        trust_network::Id::new()?,
        viewer.id(),
        provider.id,
        true,
    )?;
    let accepted = viewer.sign(membership::Acceptance {
        offer: offer.reference()?,
    })?;
    let pass = membership(
        &lab,
        offer,
        &Application {
            registration,
            accepted,
            roof: vec![],
            alt: vec![],
        },
    )?;
    let path = lab.path.join("local");
    let mut listener = pipe::Listener::bind(&path)?;
    let cache = Network::open(&lab.path)?;
    let service = thread::spawn(move || stock(&cache, "cache", listener.accept()?));
    let start = Instant::now();
    let stream = pipe::connect(&path)?;
    let connect_us = start.elapsed().as_micros();
    let mut channel = stream.channel(network.credential(), &viewer, provider, profiles::ARCHIVE)?;
    let opened_us = start.elapsed().as_micros();
    let session = Path::new("local-view");
    let mut first_us = 0;
    let mut calls = 0;
    let screening = indexed::Screening {
        publisher: draft.edition.issuer,
        member: viewer.id(),
        edition: &draft.edition,
        child: &draft.child,
        session,
    };
    let access = || indexed::network::Access {
        pins: &lab,
        viewer: viewer.credential(),
        pass: &pass,
        provider,
    };
    let output = indexed::Selection {
        output: Some("full.webm".into()),
        ..Default::default()
    };
    let mut wrong = access();
    wrong.viewer = network.credential();
    ensure!(
        indexed::network::play(
            &screening,
            wrong,
            |_, _| panic!("invalid member opened Archive"),
            &output,
            io::sink()
        )
        .is_err()
    );
    let stats = indexed::network::play(
        &screening,
        access(),
        |pattern, request| {
            calls += 1;
            if first_us == 0 && session.join("blocks").exists() {
                first_us = start.elapsed().as_micros();
            }
            channel.call(pattern, &request)
        },
        &output,
        io::sink(),
    )?;
    let full_us = start.elapsed().as_micros();
    drop(channel);
    service.join().unwrap()?;
    ensure!(stats.segments == 4 && decoded("source/film.webm")? == decoded("full.webm")?);
    write(
        serde_json::json!({"event":"fifo","connect_us":connect_us,"opened_us":opened_us,
        "first_us":first_us,"full_us":full_us,"calls":calls,"segments":stats.segments, "peak_kib":peak_kib()?,
        "verified":(draft.data.len()+draft.index.len())*cas::Mode::Large.size()}),
    )
}
