//! Two separate installations. The launcher carries public bootstrap material
//! and signed registration applications before either side uses the link.
use anyhow::{Context, Result, ensure};
use client::routes::{Contact, Routes, Target};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use service_host::{
    Network, directory_host,
    endpoint::{
        self,
        link::{Binding, Identity, Neighbor, Port, ServiceBinding},
    },
};
use std::{
    fs,
    io::{self, Write},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use trust_network::{
    Attachment, ConnectionMethod, Delivery, Id, Opening, Pattern, Signed, Wallet, Welcome,
    profiles,
    resolution::{Registration, ServiceMethod, ServiceRegistration},
};

const IRS: Binding = Binding {
    generation: 1,
    outgoing: 10,
    incoming: 11,
};
const ADD: Binding = Binding {
    generation: 1,
    outgoing: 42,
    incoming: 81,
};
const PROFILE: &str = "addition/1";
const HOST: &str = "10.77.3.2:44443";
const LAPTOP: &str = "10.77.3.1:44443";

#[derive(Serialize, Deserialize)]
struct Pins {
    certificate: Vec<u8>,
    directory: Signed<ServiceBinding>,
    calculator: Signed<ServiceBinding>,
    substitute: Signed<ServiceBinding>,
}

#[derive(Serialize, Deserialize)]
struct Applicants {
    certificate: Vec<u8>,
    mira: Signed<Registration>,
    observer: Signed<Registration>,
}

fn receive<T: DeserializeOwned>() -> Result<T> {
    let mut line = String::new();
    io::stdin().read_line(&mut line)?;
    Ok(serde_json::from_str(&line)?)
}

fn publish(data: impl Serialize) -> Result<()> {
    println!("{}", serde_json::to_string(&data)?);
    Ok(io::stdout().flush()?)
}

fn bind(local: &Identity, certificate: Vec<u8>, host: bool) -> Result<std::sync::Arc<Port>> {
    let (local_ip, peer) = if host { (HOST, LAPTOP) } else { (LAPTOP, HOST) };
    let mut neighbor = Neighbor {
        device: "missing0".into(),
        local: local_ip.parse()?,
        peer: peer.parse()?,
        certificate,
    };
    ensure!(
        Port::bind(local, neighbor.clone()).is_err(),
        "missing interface accepted"
    );
    neighbor.device = "lo".into();
    ensure!(
        Port::bind(local, neighbor.clone()).is_err(),
        "wrong interface accepted"
    );
    neighbor.device = "alt0".into();
    Port::bind(local, neighbor)
}

fn host() -> Result<()> {
    let network = Wallet::new()?;
    let service = Wallet::new()?;
    let hop = Identity::generate()?;
    let irs = Identity::generate()?;
    let math = Identity::generate()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let proof = |wallet: &Wallet, identity: &Identity, destination: Id, profile: &str| {
        wallet.sign(ServiceBinding {
            network: network.credential(),
            destination,
            profile: profile.into(),
            certificate: identity.certificate().to_vec(),
            from: now,
            until: now + 300,
        })
    };
    let address = Id::new()?;
    publish(Pins {
        certificate: hop.certificate().to_vec(),
        directory: proof(&network, &irs, Id::new()?, profiles::IRS)?,
        calculator: proof(&service, &math, address, PROFILE)?,
        substitute: proof(&service, &Identity::generate()?, address, PROFILE)?,
    })?;
    let applicants: Applicants = receive()?;
    let actor = applicants.mira.issuer;
    let lab = Network {
        path: "/tmp".into(),
        providers: "/tmp/providers".into(),
        access: None,
        attachment: Attachment {
            profile: "trust-internet-lab/1".into(),
            collection: network.id(),
            roles: [
                ("network".into(), network.credential()),
                ("ncs".into(), network.credential()),
                ("calculator".into(), service.credential()),
            ]
            .into(),
        },
    };
    fs::create_dir("wallets")?;
    fs::write("wallets/calculator.json", serde_json::to_vec(&service)?)?;
    let directory = lab.directory()?;
    let registration = Registration {
        network: network.id(),
        recovery: network.credential(),
    };
    for application in [
        network.sign(registration.clone())?,
        service.sign(registration)?,
        applicants.mira,
        applicants.observer,
    ] {
        directory.register(&network, application, None)?;
    }
    let method = ConnectionMethod::routed(address);
    directory.register_service(
        &network,
        service.sign(ServiceRegistration {
            network: network.id(),
            subject: service.id(),
            credential_revision: 1,
            profile: PROFILE.into(),
            methods: vec![ServiceMethod {
                method: method.method,
                endpoint: method.endpoint,
            }],
            revision: 1,
        })?,
    )?;
    let ncs = lab.ncs()?;
    ncs.permit(
        &network,
        trust_network::Id::new()?,
        actor.id,
        service.id(),
        true,
    )?;
    let port = bind(&hop, applicants.certificate, true)?;
    publish("listening")?;
    let link = port.accept()?;
    let calls = AtomicUsize::new(0);
    let handle = |stream: endpoint::link::Pending| -> Result<()> {
        let (index, stream) = stream.serve(&[(IRS.reverse(), &irs), (ADD.reverse(), &math)])?;
        if index == 0 {
            return directory_host::serve_resolution(&lab, &network, stream);
        }
        let (input, output) = stream.split();
        endpoint::serve(
            &lab,
            input,
            output,
            &[("calculator", PROFILE)],
            |_, signer, caller, (a, b): (i64, i64)| {
                ensure!(
                    caller.for_service(signer.credential(), Pattern::Query)? == actor,
                    "wrong actor"
                );
                ensure!(
                    calls.fetch_add(1, Ordering::SeqCst) == 0,
                    "unexpected execution"
                );
                // A local operator withdraws the permission before the next request.
                ncs.permit(
                    &network,
                    trust_network::Id::new()?,
                    actor.id,
                    service.id(),
                    false,
                )?;
                Ok(a + b)
            },
        )
    };
    // One rejected service pin, eight occupied slots and seven subsequent
    // streams. An open that expires waiting for credit must never arrive.
    thread::scope(|scope| -> Result<()> {
        let mut workers = Vec::new();
        for _ in 0..16 {
            let pending = link.accept()?;
            let serve = &handle;
            workers.push(scope.spawn(move || serve(pending)));
        }
        let mut failures = Vec::new();
        for worker in workers {
            if let Err(e) = worker.join().unwrap() {
                failures.push(e.to_string());
            }
        }
        ensure!(
            failures
                .iter()
                .filter(|e| e.contains("circuit permission denied"))
                .count()
                == 2,
            "expected refusal and withdrawal: {failures:?}"
        );
        ensure!(
            failures
                .iter()
                .any(|e| e.contains("ciphertext authentication failed")),
            "missing replay rejection: {failures:?}"
        );
        ensure!(calls.load(Ordering::SeqCst) == 1, "wrong execution count");
        Ok(())
    })?;
    publish("one execution")
}

fn laptop() -> Result<()> {
    let pins: Pins = receive()?;
    let network = pins.directory.issuer;
    let calculator = pins.calculator.issuer;
    let mira = Wallet::new()?;
    let observer = Wallet::new()?;
    let hop = Identity::generate()?;
    let registration = Registration {
        network: network.id,
        recovery: network,
    };
    publish(Applicants {
        certificate: hop.certificate().to_vec(),
        mira: mira.sign(registration.clone())?,
        observer: observer.sign(registration)?,
    })?;
    ensure!(receive::<String>()? == "listening", "host unavailable");
    let port = bind(&hop, pins.certificate, false)?;
    let started = Instant::now();
    let link = port.dial()?;
    let hop_us = started.elapsed().as_micros();
    let target = Target {
        service: calculator,
        profile: PROFILE.into(),
        destination: pins.calculator.body.destination,
    };
    let directory = Target {
        service: network,
        profile: profiles::IRS.into(),
        destination: pins.directory.body.destination,
    };
    let mut routes = Routes::new(network);
    routes.allow(
        directory.clone(),
        Contact::Quic {
            admission: None,
            link: link.clone(),
            binding: IRS,
            proof: Box::new(pins.directory),
        },
    )?;
    routes.allow(
        target.clone(),
        Contact::Quic {
            admission: None,
            link: link.clone(),
            binding: ADD,
            proof: Box::new(pins.calculator.clone()),
        },
    )?;
    let authority = client::routed(
        network,
        &ConnectionMethod::routed(directory.destination),
        routes.into(),
    )?
    .with_delivery(Delivery {
        deadline: Some(Instant::now() + Duration::from_secs(15)),
        ..Delivery::default()
    });

    let open = || link.open(ADD, network, &target, &pins.calculator);
    let measured = Instant::now();
    let stalled = open()?;
    let service_us = measured.elapsed().as_micros();
    let occupied = (1..8)
        .map(|index| open().with_context(|| format!("stream {}", index + 1)))
        .collect::<Result<Vec<_>>>()?;
    let blocked = endpoint::with_timeout(Duration::from_millis(100), open)
        .err()
        .context("ninth simultaneous stream exceeded the peer limit")?;
    ensure!(
        blocked
            .downcast_ref::<io::Error>()
            .is_some_and(|e| e.kind() == io::ErrorKind::TimedOut),
        "expected a stream credit timeout, got {blocked:#}"
    );
    drop(occupied);
    ensure!(
        link.open(ADD, network, &target, &pins.substitute).is_err(),
        "wrong transport pin accepted"
    );
    let wrong = Wallet::for_id(calculator.id)?.credential();
    let error = authority
        .channel(&mira, wrong, PROFILE)
        .err()
        .context("wrong key accepted")?;
    ensure!(
        error.to_string().contains("differs from attachment"),
        "{error:#}"
    );
    let denied = authority
        .channel(&observer, calculator, PROFILE)
        .err()
        .context("unexpected admission")?;
    ensure!(
        denied.is::<trust_network::Refusal>() && denied.to_string().contains("permission denied"),
        "{denied:#}"
    );

    let opening = Opening::begin(network.id, &mira, calculator, PROFILE)?;
    let intro = serde_json::to_vec(&opening.request)?;
    let introduce = |stream: &mut endpoint::Stream| -> Result<Signed<Welcome>> {
        endpoint::send(stream, &intro)?;
        let response = endpoint::packet(stream)?.context("no welcome")?;
        let welcome: Result<Signed<Welcome>, String> = serde_json::from_slice(&response)?;
        welcome.map_err(anyhow::Error::msg)
    };
    let mut original = open()?;
    let welcome = introduce(&mut original)?;
    let replay = opening
        .finish(&welcome)?
        .request(Pattern::Query, &(19, 23))?;
    drop(original);
    let mut fresh = open()?;
    let replacement = introduce(&mut fresh)?;
    replacement.verify(calculator)?;
    ensure!(
        replacement.body.circuit != welcome.body.circuit,
        "reused circuit"
    );
    endpoint::send(&mut fresh, &replay)?;
    ensure!(
        endpoint::packet(&mut fresh)?.is_none(),
        "replayed packet answered"
    );

    let started = Instant::now();
    let mut channel = authority.channel(&mira, calculator, PROFILE)?;
    let answer: i64 = channel.call(Pattern::Query, &(19, 23))?;
    let query_us = started.elapsed().as_micros();
    ensure!(answer == 42, "wrong answer");
    ensure!(
        channel.call::<_, i64>(Pattern::Query, &(20, 23)).is_err(),
        "continued after withdrawal"
    );
    drop(stalled);
    publish(
        serde_json::json!({"answer":answer, "hop_us":hop_us, "service_us":service_us,
                           "query_us":query_us, "saturated_at":8}),
    )
}

fn main() -> Result<()> {
    ensure!(
        std::env::current_dir()? == std::path::Path::new("/tmp")
            && !std::path::Path::new("/dev/net/tun").exists(),
        "requires tn-net-test quic"
    );
    match std::env::args().nth(1).as_deref() {
        Some("host") => host(),
        Some("laptop") => laptop(),
        _ => anyhow::bail!("unknown trial role"),
    }
}
