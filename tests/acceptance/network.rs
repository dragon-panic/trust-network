use super::World;
use anyhow::{Context, Result};
use cucumber::{given, then, when};
use trust_tests::{
    circuit::{Ncs, Pattern},
    crypto::{Id, Signed, Wallet},
    identity::{
        ChangeProof, Directory, IdentityData, KeyChange, Locator, Publication, Recognition,
        Registration,
    },
};

#[derive(Default)]
pub(super) struct Case {
    answer: Option<i64>,
    hill: Option<Wallet>,
    local: Option<(Wallet, Wallet)>,
    coast: Option<Wallet>,
    foreign: Option<Signed<Recognition>>,
    rotated: Option<Wallet>,
    prior: Option<Publication>,
    denial: Option<String>,
    old_session: Option<Id>,
    new_session: Option<Id>,
    handled: usize,
}

#[given("a village with a client and a calculator")]
fn village(w: &mut World) -> Result<()> {
    w.init(false)
}
#[when("the client asks its calculator to add 19 and 23")]
fn add(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    w.net.answer = Some(lab.add(&lab.wallet("mira")?, 19, 23)?);
    Ok(())
}
#[then("the authenticated response is 42")]
fn answer(w: &mut World) {
    assert_eq!(w.net.answer, Some(42));
}

#[given("the hill network keeps a village calculator record as evidence")]
fn hill(w: &mut World) -> Result<()> {
    w.init(false)?;
    let lab = w.lab()?;
    let hill = Wallet::new()?;
    let record = lab
        .directory()?
        .local_record(lab.attachment.role("calculator")?.id, None)?;
    Directory::attach(&lab.providers, hill.credential()).recognize(
        &hill,
        lab.attachment.role("network")?,
        record.clone(),
    )?;
    w.net.hill = Some(hill);
    w.net.foreign = Some(record);
    Ok(())
}
#[given("the coast recognizes only records issued by the hill")]
fn coast(w: &mut World) -> Result<()> {
    w.net.coast = Some(Wallet::new()?);
    Ok(())
}
#[when("the coast tries to import the calculator as a hill record")]
fn reexport(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let coast = w.net.coast.as_ref().unwrap();
    let hill = w.net.hill.as_ref().unwrap();
    let result = Directory::attach(&lab.providers, coast.credential()).recognize(
        coast,
        hill.credential(),
        w.net.foreign.clone().unwrap(),
    );
    w.net.denial = Some(result.unwrap_err().to_string());
    Ok(())
}
#[then("the coast cannot resolve the calculator")]
fn unknown_on_coast(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    assert!(
        w.net
            .denial
            .as_deref()
            .unwrap()
            .contains("unrecognized signer")
    );
    assert!(
        Directory::attach(&lab.providers, w.net.coast.as_ref().unwrap().credential())
            .credential(lab.attachment.role("calculator")?.id)
            .is_err()
    );
    Ok(())
}
#[then("the hill retains the evidence without recognizing a local calculator")]
fn resolved_on_hill(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let hill = w.net.hill.as_ref().unwrap();
    let dir = Directory::attach(&lab.providers, hill.credential());
    let id = lab.attachment.role("calculator")?.id;
    assert!(dir.credential(id).is_err());
    assert_eq!(
        dir.peer_evidence(hill, lab.attachment.role("network")?, id, None)?,
        *w.net.foreign.as_ref().unwrap()
    );
    Ok(())
}

#[given("two networks assign different providers to the calculator descriptor collection")]
fn two_assignments(w: &mut World) -> Result<()> {
    w.init(false)?;
    let lab = w.lab()?;
    let hill = Wallet::new()?;
    let d = Directory::attach(&lab.providers, hill.credential());
    let calculator = lab.wallet("calculator")?;
    let registration = calculator.sign(Registration {
        network: hill.id(),
        recovery: hill.credential(),
    })?;
    d.register(
        &hill,
        registration,
        Locator {
            ids: Wallet::new()?.credential(),
            access_point: "local".into(),
        },
    )?;
    w.net.foreign = Some(d.local_record(calculator.id(), Some(calculator.id()))?);
    w.net.hill = Some(hill);
    Ok(())
}
#[when("one network receives the other's collection assignment")]
fn intersect(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    lab.directory()?.recognize(
        &lab.wallet("network")?,
        w.net.hill.as_ref().unwrap().credential(),
        w.net.foreign.clone().unwrap(),
    )
}
#[then("the importing network uses its local assignment and still admits the calculator")]
fn conflict(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let id = lab.attachment.role("calculator")?.id;
    assert_eq!(
        lab.directory()?.placement(id, id)?.locator.ids,
        lab.attachment.role("ids")?
    );
    assert_eq!(lab.add(&lab.wallet("mira")?, 19, 23)?, 42);
    Ok(())
}
#[then("the other network keeps its own assignment")]
fn independent(w: &mut World) -> Result<()> {
    let Recognition::Placement {
        subject,
        assignment,
    } = &w.net.foreign.as_ref().unwrap().body
    else {
        unreachable!()
    };
    let d = Directory::attach(
        &w.lab()?.providers,
        w.net.hill.as_ref().unwrap().credential(),
    );
    assert_eq!(d.placement(*subject, *subject)?, *assignment);
    Ok(())
}

#[when("the calculator cooperative enrolls two local identities after inspecting village evidence")]
fn emerge(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let hill = Wallet::new()?;
    let d = Directory::attach(&lab.providers, hill.credential());
    for name in ["mira", "calculator"] {
        let r = lab
            .directory()?
            .local_record(lab.attachment.role(name)?.id, None)?;
        d.recognize(&hill, lab.attachment.role("network")?, r)?;
    }
    let ncs = Ncs::at(&lab.providers, hill.credential());
    let old = lab.wallet("mira")?;
    let previous = lab.wallet("calculator")?;
    ncs.permit(&hill, Id::new()?, old.id(), previous.id(), true)?;
    assert!(ncs.establish(&d, &old, &previous, "addition/1").is_err());
    let client = Wallet::new()?;
    let server = Wallet::new()?;
    for actor in [&client, &server] {
        d.register(
            &hill,
            actor.sign(Registration {
                network: hill.id(),
                recovery: hill.credential(),
            })?,
            None,
        )?;
    }
    ncs.permit(&hill, Id::new()?, client.id(), server.id(), true)?;
    w.net.local = Some((client, server));
    w.net.hill = Some(hill);
    Ok(())
}
#[then("its own circuit service can carry the same addition query")]
fn hill_add(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let hill = w.net.hill.as_ref().unwrap();
    let (client, server) = w.net.local.as_ref().unwrap();
    let ncs = Ncs::at(&lab.providers, hill.credential());
    let mut c = ncs.establish(
        &Directory::attach(&lab.providers, hill.credential()),
        client,
        server,
        "addition/1",
    )?;
    let answer = c.call(Pattern::Query, &(19i64, 23i64), |caller, (x, y)| {
        caller.for_service(server.credential(), Pattern::Query)?;
        x.checked_add(y).context("addition overflow")
    })?;
    assert_eq!(answer, 42);
    Ok(())
}
#[then("the village still decides its own circuit permissions")]
fn local_governance(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let hill = w.net.hill.as_ref().unwrap();
    let (client, server) = w.net.local.as_ref().unwrap();
    let ncs = Ncs::at(&lab.providers, hill.credential());
    ncs.permit(
        hill,
        trust_network::Id::new()?,
        client.id(),
        server.id(),
        false,
    )?;
    assert!(
        ncs.establish(
            &Directory::attach(&lab.providers, hill.credential()),
            client,
            server,
            "addition/1"
        )
        .is_err()
    );
    assert_eq!(lab.add(&lab.wallet("mira")?, 19, 23)?, 42);
    Ok(())
}

#[when("the IRS replaces the client's credential under its recovery rule")]
fn recover(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let admin = lab.wallet("network")?;
    let old = lab.attachment.role("mira")?;
    let new = Wallet::for_id(old.id)?;
    let claim = IdentityData::at(
        &lab.providers,
        lab.attachment.role("ids")?,
        lab.attachment.role("network")?,
    )
    .publication(old.id, "mira")?;
    let change = KeyChange {
        network: admin.id(),
        previous: old,
        next: new.credential(),
        expected_revision: 1,
    };
    let proof = ChangeProof {
        approval: admin.sign(change.clone())?,
        possession: new.sign(change)?,
    };
    lab.directory()?.change(&admin, proof)?;
    w.net.prior = Some(claim);
    w.net.rotated = Some(new);
    Ok(())
}
#[then("the replacement credential can open the existing relationship")]
fn fresh(w: &mut World) -> Result<()> {
    assert_eq!(w.lab()?.add(w.net.rotated.as_ref().unwrap(), 19, 23)?, 42);
    Ok(())
}
#[then("the former credential cannot open a fresh circuit")]
fn stale(w: &mut World) -> Result<()> {
    assert!(w.lab()?.add(&w.lab()?.wallet("mira")?, 19, 23).is_err());
    Ok(())
}
#[then("the earlier signed descriptor verifies against the retained credential")]
fn historical(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    w.net.prior.as_ref().unwrap().verify(
        lab.attachment.role("network")?,
        lab.attachment.role("ids")?,
        lab.attachment.role("mira")?.id,
    )
}

#[given("a registered observer with no circuit permission")]
fn observer(w: &mut World) -> Result<()> {
    w.init(false)
}
#[when("the observer tries to reach the calculator")]
fn reach(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    w.net.denial = Some(
        lab.add(&lab.wallet("observer")?, 1, 2)
            .unwrap_err()
            .to_string(),
    );
    Ok(())
}
#[then("circuit establishment is denied")]
fn denied(w: &mut World) {
    assert!(
        w.net
            .denial
            .as_deref()
            .unwrap()
            .contains("circuit permission denied")
    );
}

#[when("the client closes one circuit and reopens the relationship")]
fn reopen(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let client = lab.wallet("mira")?;
    let service = lab.wallet("calculator")?;
    let (old, bytes) = lab.session(&client, &service, "addition/1", |c| {
        Ok((c.id(), c.request(Pattern::Query, &1u8)?))
    })?;
    let (new, denial, answer) = lab.session(&client, &service, "addition/1", |c| {
        let error = c
            .dispatch(&bytes, |_, n: u8| Ok(n))
            .unwrap_err()
            .to_string();
        Ok((
            c.id(),
            error,
            c.call(Pattern::Query, &(19i64, 23i64), |_, (a, b)| Ok(a + b))?,
        ))
    })?;
    w.net.old_session = Some(old);
    w.net.new_session = Some(new);
    w.net.denial = Some(denial);
    w.net.answer = Some(answer);
    Ok(())
}
#[then("the new circuit rejects an encrypted frame saved from the old circuit")]
fn old_frame(w: &mut World) {
    assert_ne!(w.net.old_session, w.net.new_session);
    assert!(
        w.net
            .denial
            .as_deref()
            .unwrap()
            .contains("authentication failed")
    );
}
#[then("its own query still succeeds")]
fn still_open(w: &mut World) {
    assert_eq!(w.net.answer, Some(42));
}

#[when("a caller resubmits a reply as a fresh request")]
fn reply_as_request(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let mut count = 0;
    let denial = lab.session(
        &lab.wallet("mira")?,
        &lab.wallet("calculator")?,
        "addition/1",
        |c| {
            let msg = c.request(Pattern::Query, &1u8)?;
            let reply = c.dispatch(&msg, |_, n: u8| Ok(n + 1))?;
            Ok(c.dispatch(&reply, |_, n: u8| {
                count += 1;
                Ok(n)
            })
            .unwrap_err()
            .to_string())
        },
    )?;
    w.net.handled = count;
    w.net.denial = Some(denial);
    Ok(())
}
#[then("the service refuses the frame before handling an operation")]
fn no_dispatch(w: &mut World) {
    assert_eq!(w.net.handled, 0);
    assert!(
        w.net
            .denial
            .as_deref()
            .unwrap()
            .contains("unexpected circuit frame")
    );
}

#[when("the client sends the addition query over a byte stream")]
fn remote_calculator(w: &mut World) -> Result<()> {
    use trust_tests::transport::{Channel, serve};
    let lab = w.lab()?;
    let actor = lab.wallet("mira")?;
    let server = lab.attachment.role("calculator")?;
    let (server_input, client_output) = std::io::pipe()?;
    let (client_input, server_output) = std::io::pipe()?;
    let answer = std::thread::scope(|scope| -> Result<i64> {
        let peer = scope.spawn(move || {
            serve(
                lab,
                server_input,
                server_output,
                &[("calculator", "addition/1")],
                |_, service, ctx, (a, b): (i64, i64)| {
                    ctx.for_service(service.credential(), Pattern::Query)?;
                    a.checked_add(b).context("addition overflow")
                },
            )
        });
        let mut channel = Channel::connect(
            client_input,
            client_output,
            lab.attachment.role("network")?,
            &actor,
            server,
            "addition/1",
        )?;
        let answer = channel.call(Pattern::Query, &(19i64, 23i64))?;
        drop(channel);
        peer.join().unwrap()?;
        Ok(answer)
    })?;
    w.net.answer = Some(answer);
    Ok(())
}
#[when("the client proposes an unknown circuit profile")]
fn unknown_profile(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let actor = lab.wallet("mira")?;
    let service = lab.wallet("calculator")?;
    let opening = trust_tests::circuit::Opening::begin(
        lab.attachment.role("network")?,
        &actor,
        service.credential(),
        "addition/1",
    )?;
    let mut request = opening.request.body;
    request.profile = "unknown/1".to_string();
    let outcome = lab
        .ncs()?
        .accept(&lab.directory()?, &service, &actor.sign(request)?);
    w.net.denial = Some(
        outcome
            .err()
            .context("unsupported profile accepted")?
            .to_string(),
    );
    Ok(())
}
#[then("the introduction fails before any application message is sent")]
fn unsupported(w: &mut World) {
    assert!(
        w.net
            .denial
            .as_deref()
            .unwrap()
            .contains("unsupported circuit profile")
    );
}

#[when("the NCS revokes their permission after establishment")]
fn revoked(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let actor = lab.wallet("mira")?;
    let server = lab.wallet("calculator")?;
    let ncs = lab.ncs()?;
    let mut session = ncs.establish(&lab.directory()?, &actor, &server, "addition/1")?;
    let admin = lab.wallet("ncs")?;
    let operation = Id::new()?;
    let receipt = ncs.permit(&admin, operation, actor.id(), server.id(), false)?;
    receipt.verify(admin.credential())?;
    assert_eq!(
        receipt.body,
        trust_network::ConnectPermission {
            operation,
            actor: actor.id(),
            service: server.id(),
            allowed: false,
            revision: 2,
        }
    );
    assert_eq!(
        lab.ncs()?
            .permit(&admin, operation, actor.id(), server.id(), false)?,
        receipt
    );
    let mut operations = 0;
    let error = session
        .call(Pattern::Query, &(1u8, 2u8), |_, (a, b)| {
            operations += 1;
            Ok(a + b)
        })
        .unwrap_err();
    w.net.handled = operations;
    w.net.denial = Some(error.to_string());
    Ok(())
}
#[then("the next frame is refused before the calculator runs")]
fn revoked_active(w: &mut World) {
    assert_eq!(w.net.handled, 0);
    assert!(
        w.net
            .denial
            .as_deref()
            .unwrap()
            .contains("circuit permission denied")
    );
}
#[when("the calculator attempts to reassign the client's watchlist")]
fn wrong_registrar(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let actor = lab.wallet("mira")?;
    let d = lab.directory()?;
    let watchlist = trust_network::resources::Collection::named(actor.id(), "media/watchlist/1");
    let old = d.placement(actor.id(), watchlist.collection)?;
    let fake = Locator {
        ids: Wallet::new()?.credential(),
        access_point: "local".into(),
    };
    w.net.denial = Some(
        d.assign(
            &lab.wallet("calculator")?,
            actor.id(),
            watchlist.collection,
            old.revision,
            fake,
        )
        .unwrap_err()
        .to_string(),
    );
    Ok(())
}
#[then("the directory refuses the change and preserves the watchlist and descriptor assignments")]
fn unchanged(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    assert!(
        w.net
            .denial
            .as_deref()
            .unwrap()
            .contains("directory authority required")
    );
    let owner = lab.wallet("mira")?.id();
    let list = trust_network::resources::Collection::named(owner, "media/watchlist/1");
    let kept = lab.directory()?.placement(owner, list.collection)?;
    assert_eq!(kept.revision, 1);
    assert_eq!(kept.locator.ids, lab.attachment.role("ids")?);
    assert_eq!(
        lab.directory()?
            .placement(lab.wallet("mira")?.id(), lab.wallet("mira")?.id())?
            .locator
            .ids,
        lab.attachment.role("ids")?
    );
    Ok(())
}
