use super::*;
use indexed::Selection;
use indexed::{Screening, network::Access};
use market::{Reply, Request};

fn open(
    link: &Link,
    binding: Binding,
    network: Credential,
    viewer: &Wallet,
    service: Credential,
    profile: &str,
    proof: &Signed<ServiceBinding>,
) -> Result<client::RoutedChannel> {
    let target = Target {
        service,
        profile: profile.into(),
        destination: proof.body.destination,
    };
    link.open(binding, network, &target, proof)?
        .channel(network.id, viewer, service, profile)
}

fn cached(session: &Path) -> Result<usize> {
    let blocks = session.join("blocks");
    if !blocks.try_exists()? {
        return Ok(0);
    }
    Ok(fs::read_dir(blocks)?.count())
}

#[derive(Serialize, Deserialize)]
struct Resume {
    alt: Identity,
    viewer: Wallet,
    pass: membership::Pass,
    child: cas::Child,
    pins: Pins,
    interrupted: (Id, Address),
    cut: SystemTime,
}

pub fn laptop() -> Result<()> {
    if restoring() {
        return resume_screening(store::load(Path::new("startup.json"))?);
    }
    let roof = Identity::generate()?;
    let alt = Identity::generate()?;
    let viewer = Wallet::new()?;
    let west: Vec<u8> = read()?;
    let pins: Pins = read()?;
    let network = pins.roles.role("network")?;
    let archive = pins.roles.role("cache")?;
    let publisher = pins.roles.role("publisher")?;
    pins.edition.verify(publisher)?;
    pins.offer.verify(publisher)?;
    ensure!(pins.offer.body.edition == pins.edition.reference()? && pins.offer.body.credits == 1);
    let accepted = viewer.sign(membership::Acceptance {
        offer: pins.offer.reference()?,
    })?;
    write(Application {
        registration: viewer.sign(Registration {
            network: network.id,
            recovery: network,
        })?,
        accepted: accepted.clone(),
        roof: roof.certificate().into(),
        alt: alt.certificate().into(),
    })?;
    store::save(Path::new("attachment.json"), &pins.roles)?;
    let lab = Network::open(Path::new("/tmp"))?;
    let main = bind(&roof, west, "roof0")?;
    expect("start")?;
    let session = Path::new("class");
    ensure!(cached(session)? == 0);
    let start = Instant::now();
    let link = main.dial()?;
    let hop_us = start.elapsed().as_micros();
    let service = Instant::now();
    let mut desk = open(
        &link,
        READER.ingress.reverse(),
        network,
        &viewer,
        pins.roles.role("collection")?,
        ISSUE,
        &pins.keydesk,
    )?;
    let service_us = service.elapsed().as_micros();
    let (pass, child): (membership::Pass, cas::Child) =
        desk.call(Pattern::Query, &accepted.reference()?)?;
    drop(desk);
    pass.verify(&lab, viewer.id())?;
    ensure!(pass.purchase.accepted.reference()? == accepted.reference()?);
    let screening = Screening {
        publisher,
        member: viewer.id(),
        edition: &pins.edition,
        child: &child,
        session,
    };
    let access = |provider| Access {
        viewer: viewer.credential(),
        provider,
        pins: &lab,
        pass: &pass,
    };
    let output = Selection {
        output: Some("class.webm".into()),
        ..Selection::default()
    };
    let mut channel = open(
        &link,
        READER.ingress.reverse(),
        network,
        &viewer,
        archive,
        profiles::ARCHIVE,
        &pins.primary,
    )?;
    let mut calls = 0;
    let mut interrupted = None;
    let mut first_us = 0;
    let mut cut = None;
    let result = indexed::network::play(
        &screening,
        access(archive),
        |pattern, request| {
            calls += 1;
            let blocks = cached(session)?;
            if first_us == 0 && blocks > 0 {
                first_us = start.elapsed().as_micros();
            }
            if interrupted.is_some() {
                return endpoint::with_timeout(Duration::from_millis(1200), || {
                    channel.call(pattern, &request)
                });
            }
            let reply: Reply = channel.call(pattern, &request)?;
            // Stop after a partial dispatch of the next missing block. No
            // verified byte of it has been added to the cache yet.
            if blocks == 2
                && let Reply::Part {
                    dispatch,
                    offset: 0,
                    ..
                } = &reply
            {
                let checkpoint = fs::metadata("class.webm")?.len();
                ensure!(checkpoint > 0);
                interrupted = Some((dispatch.body.order, dispatch.reference()?));
                write(
                    serde_json::json!({"blocks":blocks, "peak_kib":peak_kib()?, "calls":calls, "output":checkpoint, "first_us":first_us,
                "hop_us":hop_us, "service_us":service_us}),
                )?;
                expect("cut")?;
                cut = Some(SystemTime::now());
            }
            Ok(reply)
        },
        &output,
        io::sink(),
    );
    let error = result.err().context("uninterrupted despite cable cut")?;
    ensure!(
        error.is::<io::Error>() && interrupted.is_some(),
        "expected interrupted dispatch: {error:#}"
    );
    ensure!(cached(session)? == 2);
    drop(channel);
    link.close();
    restart(&Resume {
        alt,
        viewer,
        pass,
        child,
        pins,
        interrupted: interrupted.context("missing order")?,
        cut: cut.context("missing transition")?,
    })
}

fn resume_screening(state: Resume) -> Result<()> {
    let Resume {
        alt,
        viewer,
        pass,
        child,
        pins,
        interrupted,
        cut,
    } = state;
    let lab = Network::open(Path::new("/tmp"))?;
    let network = lab.attachment.role("network")?;
    let archive = lab.attachment.role("cache")?;
    let publisher = lab.attachment.role("publisher")?;
    let session = Path::new("class");
    ensure!(cached(session)? == 2);
    let screening = Screening {
        publisher,
        member: viewer.id(),
        edition: &pins.edition,
        child: &child,
        session,
    };
    let access = |provider| Access {
        viewer: viewer.credential(),
        provider,
        pins: &lab,
        pass: &pass,
    };
    let output = Selection {
        output: Some("class.webm".into()),
        resume: true,
        ..Default::default()
    };
    pass.verify(&lab, viewer.id())?;
    write("paused")?;
    expect("resume")?;
    let resume = Instant::now();
    let fallback = bind(&alt, pins.alt, "alt0")?;
    let direct = fallback.dial()?;
    let mut channel = open(
        &direct,
        DIRECT,
        network,
        &viewer,
        archive,
        profiles::ARCHIVE,
        &pins.primary,
    )?;

    let mut calls = 0;
    let mut recovered = false;
    let mut next_us = 0;
    let continued = indexed::network::play(
        &screening,
        access(archive),
        |pattern, request| {
            calls += 1;
            if !recovered {
                ensure!(
                    matches!(&request, Request::Fetch{order, offset:0, ..} if *order == interrupted.0),
                    "changed Archive order"
                );
            }
            if next_us == 0 && cached(session)? > 2 {
                next_us = resume.elapsed().as_micros();
            }
            let reply = channel.call(pattern, &request)?;
            if !recovered {
                let Reply::Part { dispatch, .. } = &reply else {
                    anyhow::bail!("lost dispatch")
                };
                ensure!(dispatch.reference()? == interrupted.1);
                recovered = true;
            }
            Ok(reply)
        },
        &output,
        io::sink(),
    )?;
    if next_us == 0 {
        next_us = resume.elapsed().as_micros();
    }
    ensure!(
        recovered
            && continued.segments > 0
            && continued.segments < pins.edition.body.segments.len()
    );
    let interrupted_us = cut.elapsed()?.as_micros();
    drop(channel);
    direct.close();
    let total = cached(session)?;
    ensure!(
        total > 2 && decoded("class.webm")? == pins.decoded,
        "incorrect resumed output"
    );
    write(
        serde_json::json!({"blocks":total, "verified": total * cas::Mode::Large.size(),
        "resumed_segments":continued.segments, "peak_kib":peak_kib()?, "calls":calls, "next_us":next_us, "interrupted_us":interrupted_us,
        "dispatch_recovered":recovered, "audio":true, "video":true}),
    )?;

    expect("replacement")?;
    let provider = pins.roles.role("replacement")?;
    let other = Screening {
        session: Path::new("fresh"),
        ..screening
    };
    ensure!(cached(other.session)? == 0);
    let start = Instant::now();
    let link = fallback.dial()?;
    let hop_us = start.elapsed().as_micros();
    let service = Instant::now();
    let mut channel = open(
        &link,
        DIRECT,
        network,
        &viewer,
        provider,
        profiles::ARCHIVE,
        &pins.replacement,
    )?;
    let service_us = service.elapsed().as_micros();
    let mut first_us = 0;
    let mut calls = 0;
    let full = indexed::network::play(
        &other,
        access(provider),
        |pattern, request| {
            calls += 1;
            if first_us == 0 && cached(other.session)? > 0 {
                first_us = start.elapsed().as_micros();
            }
            channel.call(pattern, &request)
        },
        &Selection {
            output: Some("full.webm".into()),
            ..Selection::default()
        },
        io::sink(),
    )?;
    drop(channel);
    ensure!(full.segments == pins.edition.body.segments.len() && cached(other.session)? == total);
    ensure!(
        decoded("full.webm")? == pins.decoded && fs::read("full.webm")? == fs::read("class.webm")?
    );
    write(
        serde_json::json!({"blocks":total,"segments":full.segments, "same_output":true, "calls":calls, "peak_kib":peak_kib()?,
        "first_us":first_us,"hop_us":hop_us, "service_us":service_us}),
    )
}
