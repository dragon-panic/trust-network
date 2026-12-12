use super::World;
use anyhow::{Context, Result, ensure};
use cucumber::{given, then, when};
use trust_internet::{
    circuit::{Ncs, Pattern},
    crypto::{Credential, Id, Signed, Wallet},
    identity::{Binding, Descriptor, Directory, IdentityData, Locator},
};

#[derive(Default)]
pub(super) struct Case {
    answer: Option<i64>,
    hill: Option<Wallet>,
    coast: Option<Wallet>,
    foreign: Option<Signed<Binding>>,
    rotated: Option<Wallet>,
    prior: Option<(Credential, Signed<Descriptor>)>,
    migrated: Option<Credential>,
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

#[given("the hill network recognizes the village calculator record")]
fn hill(w: &mut World) -> Result<()> {
    w.init(false)?;
    let lab = w.lab()?;
    let hill = Wallet::new()?;
    let record = lab
        .directory()?
        .local_record(lab.attachment.role("calculator")?.id)?;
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
            .resolve(lab.attachment.role("calculator")?.id)
            .is_err()
    );
    Ok(())
}
#[then("the hill can still resolve it")]
fn resolved_on_hill(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let loc = Directory::attach(&lab.providers, w.net.hill.as_ref().unwrap().credential())
        .resolve(lab.attachment.role("calculator")?.id)?;
    assert_eq!(loc.ids, lab.attachment.role("ids")?);
    Ok(())
}

#[given("two independent directories assign different IDS providers to one GUID")]
fn two_bindings(w: &mut World) -> Result<()> {
    w.init(false)?;
    let lab = w.lab()?;
    let hill = Wallet::new()?;
    let ids = Wallet::new()?;
    let d = Directory::attach(&lab.providers, hill.credential());
    let record = d.assign(
        &hill,
        lab.attachment.role("calculator")?.id,
        None,
        Locator {
            ids: ids.credential(),
            access_point: "local".into(),
        },
    )?;
    ensure!(
        record.body.locator != lab.directory()?.resolve(record.body.subject)?,
        "fixture must conflict"
    );
    w.net.hill = Some(hill);
    w.net.foreign = Some(record);
    Ok(())
}
#[when("one directory also recognizes the other's binding")]
fn intersect(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    lab.directory()?.recognize(
        &lab.wallet("network")?,
        w.net.hill.as_ref().unwrap().credential(),
        w.net.foreign.clone().unwrap(),
    )
}
#[then("resolution reports conflicting authorities in the importing network")]
fn conflict(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    assert!(
        lab.directory()?
            .resolve(lab.attachment.role("calculator")?.id)
            .unwrap_err()
            .to_string()
            .contains("conflicting")
    );
    Ok(())
}
#[then("the other network keeps its own binding")]
fn independent(w: &mut World) -> Result<()> {
    let r = &w.net.foreign.as_ref().unwrap().body;
    assert_eq!(
        Directory::attach(
            &w.lab()?.providers,
            w.net.hill.as_ref().unwrap().credential()
        )
        .resolve(r.subject)?,
        r.locator
    );
    Ok(())
}

#[when("the calculator cooperative opens its own directory and recognizes the two village records")]
fn emerge(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let hill = Wallet::new()?;
    let d = Directory::attach(&lab.providers, hill.credential());
    for name in ["mira", "calculator"] {
        let r = lab
            .directory()?
            .local_record(lab.attachment.role(name)?.id)?;
        d.recognize(&hill, lab.attachment.role("network")?, r)?;
    }
    Ncs::at(&lab.providers, hill.credential()).permit(
        &hill,
        lab.attachment.role("mira")?.id,
        lab.attachment.role("calculator")?.id,
        true,
    )?;
    w.net.hill = Some(hill);
    Ok(())
}
#[then("its own circuit service can carry the same addition query")]
fn hill_add(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let hill = w.net.hill.as_ref().unwrap();
    let (client, server) = (lab.wallet("mira")?, lab.wallet("calculator")?);
    let ncs = Ncs::at(&lab.providers, hill.credential());
    let mut c = ncs.establish(
        &lab.providers,
        &Directory::attach(&lab.providers, hill.credential()),
        &client,
        &server,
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
    let client = lab.wallet("mira")?;
    let server = lab.wallet("calculator")?;
    let ncs = Ncs::at(&lab.providers, hill.credential());
    ncs.permit(hill, client.id(), server.id(), false)?;
    assert!(
        ncs.establish(
            &lab.providers,
            &Directory::attach(&lab.providers, hill.credential()),
            &client,
            &server
        )
        .is_err()
    );
    assert_eq!(lab.add(&client, 19, 23)?, 42);
    Ok(())
}

#[when("the directory authorizes an IDS migration for the client")]
fn migrate(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let client = lab.wallet("mira")?;
    let old = lab.directory()?.resolve(client.id())?;
    let next = Wallet::new()?;
    IdentityData::at(&lab.providers, next.credential()).associate(
        &next,
        None,
        client.credential(),
    )?;
    lab.directory()?.assign(
        &lab.wallet("network")?,
        client.id(),
        Some(&old),
        Locator {
            ids: next.credential(),
            access_point: "local".into(),
        },
    )?;
    let retired = Wallet::for_id(client.id())?;
    IdentityData::at(&lab.providers, old.ids).associate(
        &lab.wallet("ids")?,
        Some(client.credential()),
        retired.credential(),
    )?;
    w.net.migrated = Some(next.credential());
    Ok(())
}
#[then("a fresh circuit recognizes the same client GUID through the new IDS")]
fn migrated(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let client = lab.wallet("mira")?;
    assert_eq!(
        Some(lab.directory()?.resolve(client.id())?.ids),
        w.net.migrated
    );
    assert_eq!(lab.add(&client, 19, 23)?, 42);
    Ok(())
}

#[when("the IDS replaces the client's credential under its recovery rule")]
fn rotate(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let old = lab.wallet("mira")?;
    let ids_admin = lab.wallet("ids")?;
    let ids = IdentityData::at(&lab.providers, ids_admin.credential());
    let claim = ids.descriptor(old.id())?;
    let new = Wallet::for_id(old.id())?;
    ids.associate(&ids_admin, Some(old.credential()), new.credential())?;
    w.net.prior = Some((old.credential(), claim));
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
    let (key, claim) = w.net.prior.as_ref().unwrap();
    claim.verify(*key)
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
    let (old, bytes) = lab.session(&client, &service, |c| {
        Ok((c.id(), c.request(Pattern::Query, &1u8)?))
    })?;
    let (new, denial, answer) = lab.session(&client, &service, |c| {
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
    let denial = lab.session(&lab.wallet("mira")?, &lab.wallet("calculator")?, |c| {
        let msg = c.request(Pattern::Query, &1u8)?;
        let reply = c.dispatch(&msg, |_, n: u8| Ok(n + 1))?;
        Ok(c.dispatch(&reply, |_, n: u8| {
            count += 1;
            Ok(n)
        })
        .unwrap_err()
        .to_string())
    })?;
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
    use trust_internet::transport::{Channel, serve};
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
                &["calculator"],
                |_, service, ctx, (a, b): (i64, i64)| {
                    ctx.for_service(service.credential(), Pattern::Query)?;
                    a.checked_add(b).context("addition overflow")
                },
            )
        });
        let mut channel = Channel::connect(
            client_input,
            client_output,
            lab.attachment.role("network")?.id,
            &actor,
            server,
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
    let opening = trust_internet::circuit::Opening::begin(
        lab.attachment.role("network")?.id,
        &actor,
        service.credential(),
    )?;
    let mut request = opening.request.body;
    request.profile = "unknown/1".to_string();
    let outcome = lab.ncs()?.accept(
        &lab.providers,
        &lab.directory()?,
        &service,
        &actor.sign(request)?,
    );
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
    let mut session = ncs.establish(&lab.providers, &lab.directory()?, &actor, &server)?;
    ncs.permit(&lab.wallet("ncs")?, actor.id(), server.id(), false)?;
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
#[when("the calculator attempts to reassign the client's IDS")]
fn wrong_registrar(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let actor = lab.wallet("mira")?;
    let d = lab.directory()?;
    let old = d.resolve(actor.id())?;
    let fake = Locator {
        ids: Wallet::new()?.credential(),
        access_point: "local".into(),
    };
    w.net.denial = Some(
        d.assign(&lab.wallet("calculator")?, actor.id(), Some(&old), fake)
            .unwrap_err()
            .to_string(),
    );
    Ok(())
}
#[then("the directory refuses the change and preserves the original locator")]
fn unchanged(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    assert!(
        w.net
            .denial
            .as_deref()
            .unwrap()
            .contains("directory authority required")
    );
    assert_eq!(
        lab.directory()?.resolve(lab.wallet("mira")?.id())?.ids,
        lab.attachment.role("ids")?
    );
    Ok(())
}
