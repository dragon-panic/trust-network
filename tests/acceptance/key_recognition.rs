use super::World;
use anyhow::{Context, Result};
use cucumber::{given, then, when};
use directory::{ChangeProof, Directory, KeyChange, Locator, Lookup, Registration};
use identity::{Descriptor, IdentityData, Publication};
use service_host::{Network, directory_host, endpoint::pipe::Listener};
use std::fs;
use trust_network::{Authority, Credential, Opening, Wallet};

#[derive(Default)]
pub struct Case {
    publication: Option<Publication>,
    replacement: Option<Wallet>,
    conflict: bool,
}

fn storage(lab: &Network) -> Result<IdentityData> {
    Ok(IdentityData::at(
        &lab.providers,
        lab.attachment.role("ids")?,
    ))
}

#[given("the IDS accepted a descriptor signed with Mira's first key")]
fn published(w: &mut World) -> Result<()> {
    w.init(false)?;
    let lab = w.lab()?;
    let publication = storage(lab)?.publication(lab.attachment.role("mira")?.id, "mira")?;
    publication
        .descriptor
        .verify(lab.attachment.role("mira")?)?;
    w.keys.publication = Some(publication);
    Ok(())
}

fn service_path(w: &World, role: &str) -> Result<std::path::PathBuf> {
    let lab = w.lab()?;
    Ok(lab
        .providers
        .join(lab.attachment.role(role)?.id.to_string()))
}

#[given("the IDS is offline")]
fn offline(w: &mut World) -> Result<()> {
    let path = service_path(w, "ids")?;
    fs::rename(&path, w.temp.0.join("offline"))?;
    fs::write(&path, b"offline")?;
    assert!(
        storage(w.lab()?)?
            .publication(w.lab()?.attachment.role("mira")?.id, "mira")
            .is_err()
    );
    Ok(())
}

fn change(w: &World, approver: &Wallet) -> Result<ChangeProof> {
    let lab = w.lab()?;
    let next = w.keys.replacement.as_ref().context("no replacement")?;
    let change = KeyChange {
        network: lab.attachment.role("network")?.id,
        previous: lab.attachment.role("mira")?,
        next: next.credential(),
        expected_revision: 1,
    };
    Ok(ChangeProof {
        approval: approver.sign(change.clone())?,
        possession: next.sign(change)?,
    })
}

#[when("the IRS accepts a rotation signed by both her first and second keys")]
fn rotate(w: &mut World) -> Result<()> {
    let old = w.lab()?.wallet("mira")?;
    w.keys.replacement = Some(Wallet::for_id(old.id())?);
    let dir = w.lab()?.directory()?;
    let admin = w.lab()?.wallet("network")?;
    let proof = change(w, &old)?;
    dir.change(&admin, proof.clone())?;
    assert!(dir.change(&admin, proof).is_err());
    Ok(())
}

fn check(w: &World, expected: Credential, revision: u64) -> Result<()> {
    let lab = w.lab()?;
    let network = lab.wallet("network")?;
    let lookup = Lookup::new(expected.id, None)?;
    let reply = lab.directory()?.answer(&network, &lookup)?;
    lookup.verify(&reply, network.credential())?;
    assert_eq!(reply.body.credential, expected);
    assert_eq!(reply.body.credential_revision, revision);
    assert!(reply.body.assignment.is_none());
    Ok(())
}

#[then("a fresh lookup returns her second key")]
#[then("the IRS recognizes the replacement key at the next revision")]
fn replaced(w: &mut World) -> Result<()> {
    check(w, w.keys.replacement.as_ref().unwrap().credential(), 2)
}

#[then("her new key can obtain a signed rotation history without disclosing a recovery signer")]
#[then("her new key can obtain a signed recovery history with the enrollment approval")]
fn history(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let admin = lab.wallet("network")?;
    let owner = w.keys.replacement.as_ref().unwrap();
    circuit::Ncs::at(&lab.providers, admin.credential()).permit(
        &admin,
        trust_network::Id::new()?,
        owner.id(),
        admin.id(),
        true,
    )?;
    let answer = with_directory(w, |authority| authority.key_history(owner))?;
    assert_eq!(answer.body.initial, lab.attachment.role("mira")?);
    assert_eq!(answer.body.changes.len(), 1);
    if w.temp.0.join("lost").exists() {
        let registration = answer.body.recovery.context("missing registration")?;
        assert_eq!(registration.body.recovery, admin.credential());
        assert_eq!(answer.body.changes[0].approval.issuer, admin.credential());
    } else {
        assert!(answer.body.recovery.is_none());
        assert_eq!(answer.body.changes[0].approval.issuer, answer.body.initial);
    }
    Ok(())
}

#[when("the IDS restarts")]
fn restart(w: &mut World) -> Result<()> {
    let path = service_path(w, "ids")?;
    fs::rename(&path, w.temp.0.join("outage-marker"))?;
    fs::rename(w.temp.0.join("offline"), path)?;
    w.lab = Some(lab::Lab::open(&w.temp.0.join("village"))?);
    Ok(())
}

#[then("it rejects a new descriptor signed with her first key")]
fn reject(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let admin = lab.wallet("network")?;
    let claim = Descriptor {
        profile: "mira".into(),
        description: "new".into(),
    }
    .submission(&lab.wallet("mira")?, lab.attachment.role("ids")?.id, 1, 1)?;
    let err = storage(lab)?
        .publish(&lab.wallet("ids")?, admin.credential(), claim, |q| {
            lab.directory()?.answer(&admin, q)
        })
        .unwrap_err();
    assert!(err.to_string().contains("unrecognized signer"));
    Ok(())
}

#[then("a reader can still verify the earlier descriptor and its acceptance")]
fn retained(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let id = lab.attachment.role("mira")?.id;
    let publication = storage(lab)?.publication(id, "mira")?;
    assert_eq!(
        publication.stored.receipt,
        w.keys.publication.as_ref().unwrap().stored.receipt
    );
    publication.verify(
        lab.attachment.role("network")?,
        lab.attachment.role("ids")?,
        id,
    )
}

#[given("Mira has lost her signing key")]
fn lost(w: &mut World) -> Result<()> {
    w.init(false)?;
    let lab = w.lab()?;
    fs::rename(lab.path.join("wallets/mira.json"), w.temp.0.join("lost"))?;
    assert!(lab.wallet("mira").is_err());
    w.keys.replacement = Some(Wallet::for_id(lab.attachment.role("mira")?.id)?);
    Ok(())
}

#[when("the recovery request lacks the agreed evidence")]
fn missing(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let proof = change(w, &lab.wallet("ids")?)?;
    assert!(
        lab.directory()?
            .change(&lab.wallet("network")?, proof)
            .is_err()
    );
    Ok(())
}

#[then("the IRS leaves her credential revision unchanged")]
fn unchanged(w: &mut World) -> Result<()> {
    check(w, w.lab()?.attachment.role("mira")?, 1)
}

#[when("the agreed evidence accompanies the request")]
fn recover(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let admin = lab.wallet("network")?;
    lab.directory()?.change(&admin, change(w, &admin)?)?;
    Ok(())
}

fn routed(w: &World) -> Result<()> {
    let lab = w.lab()?;
    let request = Opening::begin(
        lab.attachment.role("network")?.id,
        &lab.wallet("mira")?,
        lab.attachment.role("calculator")?,
        "addition/1",
    )?;
    with_directory(w, |authority| authority.admit(&request.request))
}

fn with_directory<T>(w: &World, call: impl FnOnce(&Authority) -> Result<T>) -> Result<T> {
    let lab = w.lab()?;
    let admin = lab.wallet("network")?;
    let authority = Authority::local(admin.credential(), &w.temp.0.join("routed"))?;
    let mut listener = Listener::bind(authority.endpoint.local_path()?)?;
    std::thread::scope(|scope| {
        let host =
            scope.spawn(|| directory_host::serve(lab, "network", &admin, listener.accept()?));
        let result = call(&authority);
        host.join().unwrap()?;
        result
    })
}

#[given("Mira can reach the calculator locally and through the directory host")]
fn reachable(w: &mut World) -> Result<()> {
    w.init(false)?;
    let lab = w.lab()?;
    let admin = lab.wallet("network")?;
    circuit::Ncs::at(&lab.providers, admin.credential()).permit(
        &admin,
        trust_network::Id::new()?,
        lab.wallet("mira")?.id(),
        lab.attachment.role("calculator")?.id,
        true,
    )?;
    assert_eq!(lab.add(&lab.wallet("mira")?, 19, 23)?, 42);
    routed(w)
}

#[given("the network recognizes conflicting keys for Mira")]
fn conflict(w: &mut World) -> Result<()> {
    reachable(w)?;
    let lab = w.lab()?;
    let peer = Wallet::new()?;
    let d = Directory::attach(&lab.providers, peer.credential());
    let id = lab.attachment.role("mira")?.id;
    let proof = Wallet::for_id(id)?.sign(Registration {
        network: peer.id(),
        recovery: peer.credential(),
    })?;
    d.register(
        &peer,
        proof,
        Locator {
            ids: lab.attachment.role("ids")?,
            access_point: "local".into(),
        },
    )?;
    lab.directory()?.recognize(
        &lab.wallet("network")?,
        peer.credential(),
        d.local_record(id, None)?,
    )?;
    w.keys.conflict = true;
    Ok(())
}

#[when("the IRS becomes unavailable while her IDS stays available")]
fn no_directory(w: &mut World) -> Result<()> {
    let path = service_path(w, "network")?.join("irs");
    fs::rename(&path, w.temp.0.join("offline"))?;
    fs::write(path, b"offline")?;
    supplied(w)
}

#[when("her IDS supplies one of those keys for a new introduction")]
fn supplied(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let actor = lab.wallet("mira")?;
    let published = storage(lab)?.publication(actor.id(), "mira")?.descriptor;
    published.verify(actor.credential())
}

#[then("both local and routed admission refuse the introduction")]
fn refused(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let local = lab.add(&lab.wallet("mira")?, 19, 23).unwrap_err();
    let remote = routed(w).unwrap_err();
    if w.keys.conflict {
        for error in [local, remote] {
            assert!(
                error.to_string().contains("conflicting recognized keys"),
                "{error}"
            );
        }
    }
    Ok(())
}
