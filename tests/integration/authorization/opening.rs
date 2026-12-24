//! Real signed openings and encrypted frames on in-memory streams.
use circuit::{Circuit, Opening, Pattern, Session};
use lab::Lab;
use trust_network::{
    Address, Id, Result, Wallet,
    authorization::{CircuitLimit, LimitRequest},
    profiles,
    resources::Collection,
};

struct Fixture {
    lab: Lab,
    actor: Wallet,
    service: Wallet,
    network: Wallet,
}

impl Fixture {
    fn new() -> Result<Self> {
        let root = std::env::temp_dir().join(format!("limits-{}", Id::new()?));
        let lab = Lab::initialize(&root, false)?;
        Ok(Self {
            actor: lab.wallet("mira")?,
            service: lab.wallet("ids")?,
            network: lab.wallet("network")?,
            lab,
        })
    }

    fn opening(&self) -> Result<Opening> {
        Opening::restricted(
            self.network.credential(),
            &self.actor,
            self.service.credential(),
            profiles::IDS,
        )
    }

    fn pair(&self) -> Result<(Session, Circuit)> {
        let opening = self.opening()?;
        let (circuit, welcome) =
            self.lab
                .ncs()?
                .accept(&self.lab.directory()?, &self.service, &opening.request)?;
        assert!(circuit.awaiting_limit());
        Ok((opening.finish(&welcome)?, circuit))
    }

    fn limit(&self) -> Result<CircuitLimit> {
        let collection = Collection::named(self.actor.id(), "notes");
        CircuitLimit::item(collection.item(Address::of(b"Friday")))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.lab.path);
    }
}

fn no_delivery(client: &mut Session, server: &mut Circuit) -> Result<()> {
    let frame = client.request(Pattern::Query, &())?;
    assert!(
        server
            .dispatch::<(), ()>(&frame, |_, _| panic!("unexpected service call"))
            .is_err()
    );
    Ok(())
}

#[test]
fn same_guid_and_service_cannot_replay_another_networks_introduction() -> Result<()> {
    let f = Fixture::new()?;
    let local = f.network.credential();
    let other = Wallet::for_id(local.id)?.credential();
    let service = f.service.credential();
    let directory = f.lab.directory()?;
    let ncs = f.lab.ncs()?;
    for restricted in [false, true] {
        let introduce = |network| {
            if restricted {
                Opening::restricted(network, &f.actor, service, profiles::IDS)
            } else {
                Opening::begin(network, &f.actor, service, profiles::IDS)
            }
        };
        let opening = introduce(local)?;
        let (_, welcome) = ncs.accept(&directory, &f.service, &opening.request)?;
        opening.finish(&welcome)?;
        let mut replay = introduce(other)?.request;
        replay.verify(f.actor.credential())?;
        assert!(ncs.accept(&directory, &f.service, &replay).is_err());
        replay.body.network = local;
        assert!(ncs.accept(&directory, &f.service, &replay).is_err());
    }
    Ok(())
}

#[test]
fn contributions_require_a_restricted_opening_at_the_local_data_operator() -> Result<()> {
    let f = Fixture::new()?;
    let target = f.service.credential();
    let opening = Opening::restricted(
        f.network.credential(),
        &f.actor,
        target,
        profiles::CONTRIBUTIONS,
    )?;
    let mut bytes = Vec::new();
    transport::send(&mut bytes, &serde_json::to_vec(&opening.request)?)?;
    let path = f.lab.path.join("reader-reply");
    let stream = transport::endpoint::Stream::new(
        std::io::Cursor::new(bytes),
        std::fs::File::create(&path)?,
    );
    service_host::directory_host::serve_reader(&f.lab, "ids", &f.service, stream, 1)?;
    let reply = transport::packet(&mut std::fs::File::open(path)?)?.unwrap();
    let outcome: Result<(), String> = serde_json::from_slice(&reply)?;
    assert_eq!(outcome, Err("wrong service profile".into()));

    let mut bare = opening.request.body;
    bare.profile = circuit::PROFILE.into();
    let signed = f.actor.sign(bare)?;
    assert!(
        f.lab
            .ncs()?
            .accept(&f.lab.directory()?, &f.service, &signed)
            .is_err()
    );
    f.lab
        .session(&f.actor, &f.service, profiles::IDS, |circuit| {
            circuit.call(Pattern::Query, &(), |caller, (): ()| {
                assert!(caller.for_contributions(target, Pattern::Query).is_err());
                Ok(())
            })
        })
}

#[test]
fn signed_mode_and_required_confirmation_precede_dispatch() -> Result<()> {
    let f = Fixture::new()?;
    let mut altered = f.opening()?.request;
    altered.body.profile = circuit::PROFILE.into();
    assert!(
        f.lab
            .ncs()?
            .accept(&f.lab.directory()?, &f.service, &altered)
            .is_err()
    );
    let (mut client, mut server) = f.pair()?;
    no_delivery(&mut client, &mut server)?;
    let request = LimitRequest::new(profiles::IDS, &f.limit()?)?;
    assert!(
        server
            .bind_limit(&client.request(Pattern::Command, &request)?)
            .is_err()
    );
    let (mut client, mut server) = f.pair()?;
    assert!(
        server
            .bind_limit(&client.request(Pattern::Command, &())?)
            .is_err()
    );
    no_delivery(&mut client, &mut server)?;
    let (mut client, mut server) = f.pair()?;
    assert!(
        server
            .bind_limit(&vec![0; LimitRequest::MAX_FRAME + 1])
            .is_err()
    );
    no_delivery(&mut client, &mut server)?;
    Ok(())
}

#[test]
fn accepted_limit_cannot_be_dropped_or_replaced_and_live_admission_still_applies() -> Result<()> {
    let f = Fixture::new()?;
    let limit = f.limit()?;
    let request = LimitRequest::new(profiles::IDS, &limit)?;
    for action in ["replace", "withdraw", "rotate"] {
        let (mut client, mut server) = f.pair()?;
        let reply = server.bind_limit(&client.request(Pattern::Command, &request)?)?;
        let accepted: Result<LimitRequest, String> = client.response(Pattern::Command, &reply)?;
        assert_eq!(accepted.unwrap(), request);
        assert!(!server.awaiting_limit());
        let frame = client.request(Pattern::Query, &())?;
        server.dispatch(&frame, |caller, (): ()| {
            assert!(
                caller
                    .for_service(f.service.credential(), Pattern::Query)
                    .is_err()
            );
            assert_eq!(
                caller.for_ids(f.service.credential(), Pattern::Query)?,
                (f.actor.credential(), Some(&limit))
            );
            Ok(())
        })?;
        match action {
            "replace" => assert!(
                server
                    .bind_limit(&client.request(Pattern::Command, &request)?)
                    .is_err()
            ),
            "withdraw" => {
                f.lab.ncs()?.permit(
                    &f.lab.wallet("ncs")?,
                    Id::new()?,
                    f.actor.id(),
                    f.service.id(),
                    false,
                )?;
            }
            "rotate" => {
                let next = Wallet::for_id(f.actor.id())?;
                let change = directory::KeyChange {
                    network: f.network.id(),
                    previous: f.actor.credential(),
                    next: next.credential(),
                    expected_revision: 1,
                };
                f.lab.directory()?.change(
                    &f.network,
                    directory::ChangeProof {
                        approval: f.actor.sign(change.clone())?,
                        possession: next.sign(change)?,
                    },
                )?;
            }
            _ => unreachable!(),
        }
        no_delivery(&mut client, &mut server)?;
        if action == "withdraw" {
            f.lab.ncs()?.permit(
                &f.lab.wallet("ncs")?,
                Id::new()?,
                f.actor.id(),
                f.service.id(),
                true,
            )?;
        }
    }
    Ok(())
}

#[test]
fn no_channel_after_changed_confirmation_or_unsupported_opening() -> Result<()> {
    let f = Fixture::new()?;
    let original = f.limit()?;
    for mode in ["unsupported", "missing", "changed"] {
        let opening = f.opening()?;
        let mut input = vec![];
        if mode == "unsupported" {
            transport::send(&mut input, br#"{"Err":"unsupported circuit profile"}"#)?;
        } else {
            let (mut server, welcome) =
                f.lab
                    .ncs()?
                    .accept(&f.lab.directory()?, &f.service, &opening.request)?;
            transport::send(&mut input, &serde_json::to_vec(&Ok::<_, String>(welcome))?)?;
            if mode == "changed" {
                // Prepare a correctly correlated confirmation for a different request.
                let other = LimitRequest::new(
                    profiles::IDS,
                    &CircuitLimit {
                        capabilities: vec![],
                    },
                )?;
                let frame = server.request(Pattern::Command, &other)?;
                transport::send(&mut input, &server.bind_limit(&frame)?)?;
            }
        }
        let mut output = vec![];
        let error = transport::Channel::limited(input.as_slice(), &mut output, opening, &original)
            .err()
            .expect("no confirmed opening");
        match mode {
            "unsupported" => assert_eq!(error.to_string(), "unsupported circuit profile"),
            "missing" => assert!(error.is::<std::io::Error>()),
            "changed" => assert_eq!(error.to_string(), "service changed the circuit limit"),
            _ => unreachable!(),
        }
        let mut sent = output.as_slice();
        assert!(transport::packet(&mut sent)?.is_some());
        assert_eq!(
            transport::packet(&mut sent)?.is_some(),
            mode != "unsupported"
        );
        assert!(sent.is_empty());
    }
    Ok(())
}
