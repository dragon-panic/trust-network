//! A participant can replace an attachment independently of the operator's
//! recognition of a foreign network GUID.
use super::*;
use crate::personal_network::launch;
use cucumber::given;
use trust_network::{
    Address, Wallet,
    federation::{Agreement, Recognition, Terms},
    invitation::Invitation,
    local_operator,
};

fn pins(family: &Path) -> Result<Value> {
    tn(family, &["federation", "peer", "home"])
}

#[given("family accepted a credential under an earlier authority for home's GUID")]
fn earlier(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let family = root.join("family");
    let home = root.join("home");
    w.family = Some(installation(&family, "family")?);
    let (node, agent) = installation(&home, "home")?;
    w.personal.node = Some(node);
    w.agent = Some(agent);
    join_network(&family, "family", &home)?;
    join_network(&home, "home", &family)?;
    let peer = family.join("client/networks/home");
    let current: Authority = store::load(&peer)?;
    // Reconstruct the participant attachment and evidence from the older
    // branch. Its operator has since gone offline.
    let old = Wallet::for_id(current.issuer.id)?;
    let earlier = Authority::bootstrap(old.credential(), &current.endpoint)?;
    fs::write(&peer, serde_json::to_vec(&earlier)?)?;
    store::save(&root.join("previous"), &earlier)?;
    let initial = pins(&family)?;
    assert_eq!(initial["revision"], 0);
    assert!(initial["installed"].is_null());
    let subject = subject(&home)?;
    let alternate = Wallet::for_id(subject)?;
    let offer = old.sign(Agreement {
        terms: Terms {
            recipient: authority(&home)?.issuer,
            subject,
            collection: None,
            revision: 1,
            through: u64::MAX,
            withdraw: false,
        },
        record: Some(old.sign(Recognition::Key {
            credential: alternate.credential(),
            revision: 1,
        })?),
    })?;
    store::save(&root.join("prior"), &offer)?;
    accept(root, "prior", "earlier", "historical")?;
    let first = pins(&family)?;
    assert_eq!(first["revision"], 1);
    assert_eq!(first["installed"], initial["attached"]);
    tn(
        &home,
        &[
            "federation",
            "offer",
            "family",
            "--identity",
            "host",
            "--out",
            "new",
        ],
    )?;
    Ok(())
}

#[when(
    "a participant replaces the attachment and proposes fresh evidence from the other authority"
)]
fn attach(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let family = root.join("family");
    let installed = pins(&family)?;
    let invitation: Invitation = store::load(&root.join("home/invitation"))?;
    let fingerprint = invitation.fingerprint()?.to_string();
    let command = [
        "network",
        "join",
        "../home/invitation",
        "--fingerprint",
        &fingerprint,
        "--name",
        "home",
    ];
    denied(&family, &command)?;
    assert_eq!(pins(&family)?, installed);
    tn(
        &family,
        &[
            command.as_slice(),
            &["--replace-pin", installed["installed"].as_str().unwrap()],
        ]
        .concat(),
    )?;
    let pending = pins(&family)?;
    assert_eq!(pending["installed"], installed["installed"]);
    assert_ne!(pending["attached"], pending["installed"]);
    assert_eq!(pending["revision"], 1);
    assert!(accept(root, "home/new", "current", "premature").is_err());
    assert_eq!(pins(&family)?, pending);
    Ok(())
}

fn restart(w: &mut World, decisions: &str) -> Result<()> {
    let family = w.temp.0.join("family");
    tn(&family, &["stop"])?;
    let node = &mut w.family.as_mut().unwrap().0;
    ensure!(node.0.wait()?.success());
    *node = launch(&family, decisions)?;
    Ok(())
}

#[then("only an explicit operator decision selects the new key and keeps the old evidence")]
fn replace(w: &mut World) -> Result<()> {
    let root = w.temp.0.clone();
    let family = root.join("family");
    let old: Authority = store::load(&root.join("previous"))?;
    let pending = pins(&family)?;
    let previous = pending["installed"].as_str().unwrap();
    let next = pending["attached"].as_str().unwrap();
    let guid = old.issuer.id.to_string();
    let inspect = tn(&family, &["federation", "peer", "--guid", &guid])?;
    assert_eq!(inspect["installed"], previous);
    assert!(inspect["attached"].is_null());
    let wrong = Address::of(b"different key").to_string();
    let replace = |from, to| {
        [
            "federation",
            "replace-peer",
            "home",
            "--revision",
            "1",
            "--previous",
            from,
            "--next",
            to,
        ]
    };
    let command = replace(previous, next);
    denied(&family, &replace(&wrong, next))?;
    denied(&family, &replace(previous, &wrong))?;
    restart(w, "no\n")?;
    denied(&family, &command)?;
    let prompt = fs::read_to_string(family.join("operator-console"))?;
    assert!(prompt.contains(previous) && prompt.contains(next) && prompt.contains(&guid));
    restart(w, &"yes\n".repeat(20))?;
    assert_eq!(pins(&family)?, pending);
    let switched = tn(&family, &command)?;
    assert_eq!(switched["revision"], 2);
    assert_eq!(switched["installed"], next);
    assert_eq!(tn(&family, &command)?, switched);
    denied(&family, &replace(&wrong, next))?;
    assert_eq!(
        accept(&root, "home/new", "current", "confirmed")?["revision"],
        1
    );
    assert_eq!(
        tn(&family, &["federation", "show", "earlier"])?["source_pin"],
        previous
    );
    assert_eq!(
        tn(&family, &["federation", "show", "current"])?["source_pin"],
        next
    );
    // A deliberate return to the same key never makes an older command fresh.
    let local = authority(&root.join("home"))?;
    assert_eq!(
        local_operator::replace_peer(&local, next.parse()?, old.issuer, 2)?,
        3
    );
    denied(&family, &command)?;
    let restored = pins(&family)?;
    assert_eq!(restored["revision"], 3);
    assert_eq!(restored["installed"], previous);
    assert_eq!(restored["attached"], next);
    Ok(())
}
