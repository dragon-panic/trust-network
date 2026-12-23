//! Both buyers reach the same workshop over distinct private interfaces.
//! The provider readings here use controlled decimal GB counts.
use super::*;
use transit::{
    Acceptance, FinalUsage, Meter, Offer, Share,
    budget::{Budget, Commitment, Delegation, Order},
};

const GB: u64 = 1_000_000_000;
const PROFILE: &str = "workshop-transit-reservation/1";

#[derive(Serialize, Deserialize)]
struct Contact {
    certificate: Vec<u8>,
    service: Signed<ServiceBinding>,
    delegation: Signed<Delegation>,
    offer: Signed<Offer>,
}

fn port(key: &Identity, certificate: Vec<u8>, second: bool, host: bool) -> Result<Arc<Port>> {
    let subnet = if second { 5 } else { 3 };
    let (local, peer) = if host { (2, 1) } else { (1, 2) };
    Port::bind(
        key,
        Neighbor {
            device: if host && second { "alt1" } else { "alt0" }.into(),
            local: format!("10.77.{subnet}.{local}:44447").parse()?,
            peer: format!("10.77.{subnet}.{peer}:44447").parse()?,
            certificate,
        },
    )
}

fn order(
    buyer: &Wallet,
    grant: &Signed<Delegation>,
    offer: Signed<Offer>,
    bytes: u64,
) -> Result<Order> {
    let purchase = buyer.sign(Acceptance {
        request: Id::new()?,
        offer: offer.reference()?,
        delegation: grant.reference()?,
        beneficiary: grant.issuer,
        bytes,
        until: grant.body.until,
    })?;
    Ok(Order { offer, purchase })
}

fn buyer(second: bool) -> Result<()> {
    let hop = Identity::generate()?;
    let wallet = Wallet::new()?;
    write((hop.certificate(), wallet.credential()))?;
    let contact: Contact = read()?;
    let authority = contact.service.issuer;
    contact.delegation.verify(authority)?;
    ensure!(
        contact
            .delegation
            .body
            .buyers
            .contains(&wallet.credential())
    );
    ensure!(
        contact
            .delegation
            .body
            .providers
            .contains(&contact.offer.issuer)
    );
    contact.offer.verify(contact.offer.issuer)?;
    ensure!(contact.offer.body.cents_per_gb == 5);
    let network = contact.service.body.network;
    let target = Target {
        service: authority,
        profile: PROFILE.into(),
        destination: contact.service.body.destination,
    };
    let link = port(&hop, contact.certificate, second, false)?.dial()?;
    let mut stream = link.open(DIRECT, network, &target, &contact.service)?;
    let registration = wallet.sign(Registration {
        network: network.id,
        recovery: network,
    })?;
    endpoint::send(&mut stream, &serde_json::to_vec(&registration)?)?;
    let mut channel = stream.channel(network.id, &wallet, authority, PROFILE)?;
    let order = order(&wallet, &contact.delegation, contact.offer, GB)?;
    match channel.call::<_, Signed<Commitment>>(Pattern::Command, &order) {
        Ok(proof) => {
            proof.verify(authority)?;
            ensure!(proof.body.order == order);
            let retry: Signed<Commitment> = channel.call(Pattern::Command, &order)?;
            ensure!(retry == proof);
            write("committed")
        }
        Err(e) => {
            ensure!(
                e.is::<endpoint::Refusal>() && e.to_string() == "over budget",
                "{e:#}"
            );
            write("refused")
        }
    }
}

pub fn run(role: &str) -> Result<()> {
    if role != "host" {
        return buyer(role == "second");
    }
    let peers: [(Vec<u8>, Credential); 2] = read()?;
    let network = Wallet::new()?;
    let treasurer = Wallet::new()?;
    let previous = Wallet::new()?;
    let primary = Wallet::new()?;
    let alternate = Wallet::new()?;
    let service = Identity::generate()?;
    let from = now()?;
    let until = from + 300;
    let proof = treasurer.sign(ServiceBinding {
        network: network.credential(),
        destination: Id::new()?,
        profile: PROFILE.into(),
        certificate: service.certificate().into(),
        from,
        until,
    })?;
    let grant = treasurer.sign(Delegation {
        scope: Id::new()?,
        buyers: vec![previous.credential(), peers[0].1, peers[1].1],
        providers: vec![primary.credential(), alternate.credential()],
        max_nanocents: 20 * GB,
        from,
        until,
    })?;
    let offer = |provider: &Wallet| {
        provider.sign(Offer {
            pool: Id::new()?,
            version: 1,
            from,
            until,
            meter: Meter::DownstreamAcceptedBytes,
            cents_per_gb: 5,
            max_bytes: 4 * GB,
            share: Share {
                floor_bps: 0,
                ceiling_bps: 100_000_000,
                weight: 1,
            },
        })
    };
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
                ("budget".into(), treasurer.credential()),
            ]
            .into(),
        },
    };
    fs::create_dir("wallets")?;
    store::save(Path::new("wallets/budget.json"), &treasurer)?;
    lab.directory()?.register(
        &network,
        treasurer.sign(Registration {
            network: network.id(),
            recovery: network.credential(),
        })?,
        None,
    )?;
    let restart = || Budget::open(&lab.path, treasurer.credential(), grant.clone());
    let prior = order(&previous, &grant, offer(&primary)?, 4 * GB)?;
    restart()?.reserve(&treasurer, prior.clone(), now()?)?;
    let receipt = primary.sign(FinalUsage {
        acceptance: prior.purchase.reference()?,
        bytes: 3 * GB,
        at: now()?,
    })?;
    restart()?.settle(prior.purchase.body.request, receipt)?;
    ensure!(restart()?.balance()?.available_nanocents == 5 * GB);
    let mut ports = vec![];
    let mut contacts = vec![];
    let sale = offer(&alternate)?;
    for (i, (peer, actor)) in peers.into_iter().enumerate() {
        let key = Identity::generate()?;
        ports.push((port(&key, peer, i == 1, true)?, actor));
        contacts.push(Contact {
            certificate: key.certificate().into(),
            service: proof.clone(),
            delegation: grant.clone(),
            offer: sale.clone(),
        });
    }
    write(contacts)?;
    // Neither contender can reserve until both have connected.
    let mut inputs = Vec::new();
    for (endpoint, actor) in ports {
        let link = endpoint.accept()?;
        let (_, mut stream) = link.accept()?.serve(&[(DIRECT.reverse(), &service)])?;
        let registration: Signed<Registration> = serde_json::from_slice(
            &endpoint::packet_bounded(&mut stream, 2048)?.context("missing registration")?,
        )?;
        registration.verify(actor)?;
        lab.directory()?.register(&network, registration, None)?;
        lab.ncs()?.permit(
            &network,
            trust_network::Id::new()?,
            actor.id,
            treasurer.id(),
            true,
        )?;
        inputs.push((stream, actor));
    }
    let serve = |(stream, actor): (endpoint::Stream, Credential)| -> Result<()> {
        let (input, output) = stream.split();
        endpoint::serve(
            &lab,
            input,
            output,
            &[("budget", PROFILE)],
            |_, signer, caller, order: Order| {
                ensure!(
                    caller.for_service(signer.credential(), Pattern::Command)? == actor
                        && order.purchase.issuer == actor
                        && order.offer == sale
                );
                restart()?.reserve(signer, order, now()?)
            },
        )
    };
    thread::scope(|scope| -> Result<()> {
        for item in inputs {
            let handle = &serve;
            scope.spawn(move || {
                let _ = handle(item);
            });
        }
        expect("reconcile")
    })?;
    let frozen = restart()?.balance()?;
    ensure!(frozen.pending.len() == 1 && frozen.available_nanocents == 0);
    let request = frozen.pending[0].request;
    let (held, missing) = restart()?.reconcile(request)?;
    ensure!(missing.is_none());
    let receipt = alternate.sign(FinalUsage {
        acceptance: held.body.order.purchase.reference()?,
        bytes: GB,
        at: now()?,
    })?;
    restart()?.settle(request, receipt.clone())?;
    restart()?.settle(request, receipt)?;
    let balance = restart()?.balance()?;
    ensure!(
        balance.available_nanocents == 0
            && balance.pending.is_empty()
            && balance.settled_nanocents == 20 * GB
    );
    write(
        serde_json::json!({"available":0,"charged":balance.settled_nanocents,"pending":0,
        "additional_bytes":held.body.order.purchase.body.bytes,"buyers":2}),
    )
}
