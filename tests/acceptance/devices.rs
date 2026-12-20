//! Independent IPC installations exercise the public client and real operator decisions.
use super::{
    World,
    resource_operators::{FIRST, Operators},
};
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use trust_network::{Authority, ConnectionMethod, Id};

#[given("independent operators for a directory and two storage services")]
fn operators(w: &mut World) -> Result<()> {
    w.operators = Some(Operators::new(&w.temp.0)?);
    Ok(())
}
fn unsupported() -> ConnectionMethod {
    ConnectionMethod {
        method: "absent/1".into(),
        endpoint: "/not/a/fallback".into(),
    }
}

#[when("an owner publishes a signed route with an unavailable method")]
fn publish(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let record = ops
        .authority
        .service_change(&ops.mira, "addition/1", vec![unsupported()])?;
    ensure!(ops.authority.register_service(&record)? == record.reference()?);
    Ok(())
}

#[then("both bootstrap and service routes reject unsupported methods and disallowed IPC paths")]
fn methods(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let error = ops
        .authority
        .locate(ops.mira.id(), "addition/1")
        .err()
        .unwrap();
    ensure!(
        error.to_string().contains("unsupported connection method"),
        "{error:#}"
    );
    let error = Authority::bootstrap(ops.network.credential(), &unsupported())
        .err()
        .unwrap();
    ensure!(error.to_string().contains("unsupported connection method"));
    for bad in ["relative", "/safe/../other", "/unsafe\nname", "/"] {
        let method = ConnectionMethod {
            method: "local-fifo/1".into(),
            endpoint: bad.into(),
        };
        ensure!(Authority::bootstrap(ops.network.credential(), &method).is_err());
    }
    let attached = Authority::bootstrap(
        ops.network.credential(),
        &ops.authority.connection_method()?,
    )?;
    assert_eq!(
        attached.resolve(ops.mira.id())?.credential,
        ops.mira.credential()
    );
    Ok(())
}

#[then("an unavailable local pipe is distinct from a live operator refusal")]
fn unavailable(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    let refusal = ops.authority.resolve(Id::new()?).err().unwrap();
    ensure!(refusal.is::<trust_network::Refusal>(), "{refusal:#}");
    ops.stop(FIRST)?;
    let error = ops
        .authority
        .public_provider(ops.mira.id())?
        .1
        .resolve(ops.mira.id())
        .err()
        .unwrap();
    ensure!(
        !error.is::<trust_network::Refusal>() && error.to_string().contains("unavailable"),
        "{error:#}"
    );
    ops.authority.resolve(ops.mira.id())?;
    ops.stop("network")?;
    let error = ops.authority.resolve(ops.mira.id()).err().unwrap();
    ensure!(error.to_string().contains("unavailable"));
    Ok(())
}

use super::tn::{denied, start, tn};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::DirBuilderExt};

#[when("she publishes one home invitation as a file, link and QR code")]
fn invite(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    fs::DirBuilder::new()
        .mode(0o700)
        .create(root.join("public"))?;
    let offer = tn(
        root,
        &[
            "network",
            "invite",
            "home",
            "--out",
            "public/home",
            "--qr",
            "--qr-file",
            "public/home.png",
        ],
    )?;
    ensure!(offer["qr"].as_str().unwrap().lines().count() > 10);
    let bytes = fs::read_to_string(root.join("public/home"))?;
    let invitation: Value = serde_json::from_str(&bytes)?;
    let fields = invitation.as_object().unwrap();
    assert_eq!(fields.len(), 3);
    assert_eq!(invitation["format"], "tn/invitation/1");
    assert_eq!(invitation["bootstrap"]["method"], "local-fifo/1");
    assert_eq!(
        invitation["issuer"],
        tn(root, &["status"])?["network"]["issuer"]
    );
    for term in [
        "personal",
        "private",
        "seed",
        "persona",
        "recovery",
        "operator_key",
        "wallet",
    ] {
        ensure!(!bytes.contains(term), "unexpected invitation field");
    }
    fs::write(root.join("offer"), serde_json::to_vec(&offer)?)?;
    Ok(())
}
#[then("the three invitations attach empty clients without enrollment")]
fn join(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let offer: Value = serde_json::from_slice(&fs::read(root.join("offer"))?)?;
    let digest = offer["fingerprint"].as_str().unwrap();
    let link = offer["link"].as_str().unwrap();
    let mut pins = None;
    for (name, args) in [
        ("phone", vec!["../public/home"]),
        ("tablet", vec!["--link", link]),
        ("second", vec!["--scan", "../public/home.png"]),
    ] {
        let dir = root.join(name);
        fs::DirBuilder::new().mode(0o700).create(&dir)?;
        let _agent = start(&dir)?;
        let mut command = vec!["network", "join", "--name", "own"];
        command.extend(args);
        let mut inspect = command.clone();
        inspect.push("--inspect");
        assert_eq!(tn(&dir, &inspect)?["fingerprint"], digest);
        assert_eq!(tn(&dir, &["network", "list"])?, json!([]));
        command.extend(["--fingerprint", digest]);
        assert_eq!(tn(&dir, &command)?["enrolled"], false);
        tn(&dir, &command)?;
        assert_eq!(tn(&dir, &["network", "list"])?, json!(["own"]));
        assert_eq!(tn(&dir, &["persona", "list"])?, json!([]));
        denied(&dir, &["whoami"])?;
        let bytes = fs::read(dir.join("client/networks/own"))?;
        assert_eq!(pins.get_or_insert(bytes.clone()), &bytes);
    }
    Ok(())
}
#[then("a conflicting pin or unavailable endpoint cannot displace an attachment")]
fn conflict(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let phone = root.join("phone");
    let path = phone.join("client/networks/own");
    let original = fs::read(&path)?;
    let input: Value = serde_json::from_slice(&fs::read(root.join("public/home"))?)?;
    for i in 0..3 {
        let mut copy = input.clone();
        match i {
            0 => copy["issuer"]["key"] = json!(trust_network::Wallet::new()?.credential().key),
            1 => copy["bootstrap"]["endpoint"] = json!(root.join("offline")),
            _ => copy["bootstrap"]["method"] = json!("absent/1"),
        }
        let bytes = serde_json::to_vec(&copy)?;
        fs::write(phone.join("changed"), bytes)?;
        let inspect = tn(&phone, &["network", "join", "changed", "--inspect"])?;
        denied(
            &phone,
            &[
                "network",
                "join",
                "changed",
                "--name",
                "own",
                "--fingerprint",
                inspect["fingerprint"].as_str().unwrap(),
                "--replace-endpoint",
            ],
        )?;
        assert_eq!(original, fs::read(&path)?);
    }
    Ok(())
}

use super::{personal_network::launch, tn::client};
fn restart(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    tn(root, &["stop"])?;
    ensure!(w.personal.node.take().unwrap().0.wait()?.success());
    w.personal.node = Some(launch(root, &"yes\n".repeat(32))?);
    Ok(())
}
#[when("two new participants race to redeem the same one-use enrollment offer")]
fn race(w: &mut World) -> Result<()> {
    restart(w)?;
    let root = &w.temp.0;
    let invite = tn(
        root,
        &["network", "invite", "home", "--once", "--out", "single"],
    )?;
    let id = invite["offer"].as_str().unwrap();
    let mut running = vec![];
    let mut agents = vec![];
    for alias in ["one", "two"] {
        let dir = root.join(alias);
        fs::DirBuilder::new().mode(0o700).create(&dir)?;
        agents.push(start(&dir)?);
        tn(
            &dir,
            &[
                "network",
                "join",
                "../single",
                "--name",
                "home",
                "--fingerprint",
                invite["fingerprint"].as_str().unwrap(),
            ],
        )?;
        tn(&dir, &["persona", "create", "reader"])?;
    }
    for alias in ["one", "two"] {
        let mut cmd = client(&root.join(alias));
        use std::process::Stdio;
        running.push((
            alias,
            cmd.args([
                "network",
                "enroll",
                "reader",
                "--network",
                "home",
                "--offer",
                id,
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?,
        ));
    }
    let mut results = Vec::new();
    for (alias, child) in running {
        let out = child.wait_with_output()?;
        if out.status.success() {
            let value: Value = serde_json::from_slice(&out.stdout)?;
            ensure!(value["receipt"]["signature"].is_array());
            results.push((alias, value));
        } else {
            ensure!(
                String::from_utf8_lossy(&out.stderr).contains("already claimed"),
                "wrong refusal: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
    }
    ensure!(results.len() == 1);
    fs::write(
        root.join("winner"),
        serde_json::to_vec(&(results.pop().unwrap(), id))?,
    )?;
    Ok(())
}
#[then("one gets the same signed decision after restart and neither receives service access")]
fn retry(w: &mut World) -> Result<()> {
    restart(w)?;
    let root = &w.temp.0;
    let ((winner, first), id): ((String, Value), String) =
        serde_json::from_slice(&fs::read(root.join("winner"))?)?;
    for alias in ["one", "two"] {
        let dir = root.join(alias);
        let _agent = start(&dir)?;
        denied(&dir, &["whoami"])?;
        let args = [
            "network",
            "enroll",
            "reader",
            "--network",
            "home",
            "--offer",
            &id,
        ];
        if alias == winner {
            assert_eq!(tn(&dir, &args)?, first);
            tn(&dir, &["persona", "use", "reader", "--network", "home"])?;
            tn(&dir, &["whoami"])?;
            denied(&dir, &["collections"])?;
        } else {
            denied(&dir, &args)?;
            tn(&dir, &["persona", "use", "reader", "--network", "home"])?;
            denied(&dir, &["whoami"])?;
        }
    }
    denied(root, &["network", "withdraw", "home", &id])?;
    Ok(())
}
#[then("an expired or withdrawn offer cannot enroll another participant")]
fn closed(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let dir = root.join("one");
    let _agent = start(&dir)?;
    tn(&dir, &["persona", "create", "other"])?;
    let offer = tn(root, &["network", "invite", "home", "--once"])?;
    let closed = offer["offer"].as_str().unwrap();
    let args = ["network", "withdraw", "home", closed];
    assert_eq!(tn(root, &args)?, tn(root, &args)?);
    let short = tn(
        root,
        &["network", "invite", "home", "--once", "--seconds", "1"],
    )?;
    super::wait_until(short["enrollment"]["expires"].as_u64().unwrap())?;
    for (id, reason) in [
        (closed, "withdrawn"),
        (short["offer"].as_str().unwrap(), "expired"),
    ] {
        let out = client(&dir)
            .args([
                "network",
                "enroll",
                "other",
                "--network",
                "home",
                "--offer",
                id,
            ])
            .output()?;
        ensure!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(reason),
            "{:?}",
            out
        );
    }
    Ok(())
}

use trust_network::{
    Address, Wallet,
    resources::{Item, Stored},
};
#[derive(Default)]
pub(super) struct Case {
    agent: Option<super::tn::Agent>,
    reader: Option<Wallet>,
    grant: String,
    item: Option<Item>,
    route: Option<trust_network::routing::RoutedCollection>,
}

#[when("another installation joins home with an independent reader")]
fn device(w: &mut World) -> Result<()> {
    restart(w)?;
    let root = &w.temp.0;
    let phone = root.join("phone");
    fs::DirBuilder::new().mode(0o700).create(&phone)?;
    w.devices.agent = Some(start(&phone)?);
    let invite = tn(
        root,
        &["network", "invite", "home", "--once", "--out", "invite"],
    )?;
    tn(
        &phone,
        &[
            "network",
            "join",
            "../invite",
            "--name",
            "home",
            "--fingerprint",
            invite["fingerprint"].as_str().unwrap(),
        ],
    )?;
    let reader = Wallet::new()?;
    fs::write(phone.join("fixture"), serde_json::to_vec(&reader)?)?;
    tn(&phone, &["identity", "import", "reader", "fixture"])?;
    tn(
        &phone,
        &[
            "network",
            "enroll",
            "reader",
            "--network",
            "home",
            "--offer",
            invite["offer"].as_str().unwrap(),
        ],
    )?;
    tn(&phone, &["persona", "use", "reader", "--network", "home"])?;
    w.devices.reader = Some(reader);
    Ok(())
}
fn path(item: Item) -> String {
    format!(
        "{}/{}/{}",
        item.collection.subject, item.collection.collection, item.key
    )
}
#[then("an item grant still needs admission and private lookup and excludes another note")]
fn item_access(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let phone = root.join("phone");
    let address = format!("notes/{}", Address::of(b"Friday"));
    let value = tn(root, &["describe", "item", &address])?;
    let item = serde_json::from_value::<Stored>(value["evidence"].clone())?
        .record
        .body
        .item;
    let other = item.collection.item(Address::of(b"Monday"));
    tn(
        root,
        &[
            "put",
            &path(other),
            "friday.txt",
            "--schema",
            "personal/note/1",
            "--expected",
            "0",
        ],
    )?;
    let reader = w.devices.reader.as_ref().unwrap();
    let id = reader.id().to_string();
    let grant = tn(
        root,
        &["access", "grant", &address, &id, "--through", "2100000000"],
    )?;
    w.devices.grant = grant["grant"].as_str().unwrap().into();
    let get = ["get", &path(item)];
    denied(&phone, &get)?;
    let network: Authority =
        serde_json::from_slice(&fs::read(phone.join("client/networks/home"))?)?;
    let host = tn(root, &["status"])?["storage"]
        .as_str()
        .unwrap()
        .to_string();
    for service in [network.issuer.id.to_string(), host.clone()] {
        tn(root, &["network", "permit", "home", &id, &service])?;
        denied(&phone, &get)?;
    }
    tn(root, &["access", "lookup", "notes", &id, "--allow"])?;
    assert_eq!(tn(&phone, &get)?["value"], "Meet at the orchard");
    denied(&phone, &["get", &path(other)])?;
    denied(
        &phone,
        &[
            "ls",
            &format!("{}/{}", item.collection.subject, item.collection.collection),
        ],
    )?;
    tn(root, &["network", "permit", "home", &id, &host, "--deny"])?;
    denied(&phone, &get)?;
    tn(root, &["network", "permit", "home", &id, &host])?;
    let mut route = network.open_collection(reader, item.collection)?;
    route.client().read(item, "personal/note/1")?;
    w.devices.route = Some(route);
    w.devices.item = Some(item);
    Ok(())
}

#[then("withdrawal stops reads on the open circuit and leaves the owner working")]
fn withdraw(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let item = w.devices.item.unwrap();
    let current = tn(root, &["access", "list"])?;
    assert_eq!(current[0]["withdrawn"], false);
    tn(root, &["access", "withdraw", &w.devices.grant])?;
    let current = tn(root, &["access", "list"])?;
    assert_eq!(current[0]["withdrawn"], true);
    let error = w
        .devices
        .route
        .as_mut()
        .unwrap()
        .client()
        .read(item, "personal/note/1")
        .unwrap_err();
    ensure!(error.is::<trust_network::Refusal>(), "{error:#}");
    denied(&root.join("phone"), &["get", &path(item)])?;
    assert_eq!(
        tn(root, &["get", &path(item)])?["value"],
        "Meet at the orchard"
    );
    Ok(())
}

#[when("she moves the note after checking a frozen writer and a substituted provider")]
fn move_note(w: &mut World) -> Result<()> {
    super::private_collections::host(w)?;
    let root = &w.temp.0;
    let original = tn(root, &["describe", "item", &super::tn::friday()])?;
    fs::write(
        root.join("before"),
        serde_json::to_vec(&original["evidence"])?,
    )?;
    let initial = tn(root, &["status"])?;
    tn(
        root,
        &[
            "service",
            "add",
            "local",
            initial["storage"].as_str().unwrap(),
            "--profile",
            "ids/2",
        ],
    )?;
    let frozen = tn(
        root,
        &["access", "move", "notes", "barn", "--export", "package"],
    )?;
    assert_eq!(frozen["cutoff"], 1);
    denied(
        root,
        &[
            "put",
            &super::tn::friday(),
            "friday.txt",
            "--schema",
            "personal/note/1",
            "--expected",
            "1",
        ],
    )?;
    let reply = std::process::Command::new(super::binary("tn-node"))
        .current_dir(root)
        .args(["--home", "second", "import", "package"])
        .output()?;
    ensure!(reply.status.success());
    fs::write(root.join("handoff"), reply.stdout)?;
    denied(
        root,
        &["access", "move", "notes", "local", "--handoff", "handoff"],
    )?;
    assert_eq!(
        tn(
            root,
            &["access", "move", "notes", "barn", "--handoff", "handoff"]
        )?["assignment_revision"],
        2
    );
    Ok(())
}
#[then("the independent IDS can restart without changing the note or its original signature")]
fn note_again(w: &mut World) -> Result<()> {
    w.private.host = None;
    let root = &w.temp.0;
    let address = super::tn::friday();
    denied(root, &["get", &address])?;
    tn(root, &["whoami"])?;
    super::private_collections::host(w)?;
    let root = &w.temp.0;
    let before: Value = serde_json::from_slice(&fs::read(root.join("before"))?)?;
    let after = tn(root, &["describe", "item", &address])?;
    assert_eq!(before, after["evidence"]);
    assert_eq!(
        tn(root, &["get", &address])?["value"],
        "Meet at the orchard"
    );
    Ok(())
}

#[then("the reader must resolve a network key conflict before using the attachment")]
fn resolve_pin(w: &mut World) -> Result<()> {
    use trust_network::{Address, Wallet, invitation::Invitation};
    let phone = w.temp.0.join("phone");
    let path = phone.join("client/networks/own");
    let installed: Authority = store::load(&path)?;
    let real = Invitation::new(&installed)?;
    let link = real.link()?;
    let fingerprint = real.fingerprint()?.to_string();
    let join = [
        "network",
        "join",
        "--name",
        "own",
        "--link",
        &link,
        "--fingerprint",
        &fingerprint,
    ];
    denied(&phone, &["network", "invite", "own"])?;
    tn(&phone, &join)?;
    tn(&phone, &["network", "invite", "own"])?;
    // Reconstruct a reader that still has the old credential for this GUID.
    let old = Authority::bootstrap(
        Wallet::for_id(installed.issuer.id)?.credential(),
        &installed.endpoint,
    )?;
    fs::write(&path, serde_json::to_vec(&old)?)?;
    let old_hash = Address::of(&old.issuer.key).to_string();
    let new_hash = Address::of(&installed.issuer.key).to_string();
    let refusal = client(&phone).args(join).output()?;
    let reason = String::from_utf8(refusal.stderr)?;
    assert!(!refusal.status.success() && reason.contains(&old_hash) && reason.contains(&new_hash));
    denied(&phone, &["network", "invite", "own"])?;
    denied(
        &phone,
        &[join.as_slice(), &["--replace-pin", &new_hash]].concat(),
    )?;
    tn(
        &phone,
        &[join.as_slice(), &["--replace-pin", &old_hash]].concat(),
    )?;
    let prior: Authority = store::load(
        &phone
            .join("client/pin-history")
            .join(old.issuer.id.to_string())
            .join(old_hash),
    )?;
    assert_eq!(prior.issuer, old.issuer);
    let current: Authority = store::load(&path)?;
    assert_eq!(current.issuer, installed.issuer);
    Ok(())
}

fn routed_client(
    ops: &Operators,
    target: client::routes::Target,
    contact: ConnectionMethod,
) -> Result<Authority> {
    use client::routes::{Contact, Routes, Target};
    let network = ops.authority.issuer;
    let directory = Id::new()?;
    let mut routes = Routes::new(network);
    routes.allow(
        Target {
            service: network,
            profile: trust_network::profiles::IRS.into(),
            destination: directory,
        },
        Contact::Operator(ops.authority.connection_method()?),
    )?;
    routes.allow(target, Contact::Operator(contact))?;
    client::routed(network, &ConnectionMethod::routed(directory), routes.into())
}

#[then("local and routed clients choose different methods from one signed registration")]
fn mixed_methods(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let profile = "addition/1";
    let destination = Id::new()?;
    let fifo = ConnectionMethod::from_path(&ops.root.join("local"))?;
    let route = ConnectionMethod::routed(destination);
    let remote = routed_client(
        ops,
        client::routes::Target {
            service: ops.mira.credential(),
            profile: profile.into(),
            destination,
        },
        ConnectionMethod::from_path(&ops.root.join("approved"))?,
    )?;
    let methods = vec![
        unsupported(),
        fifo.clone(),
        ConnectionMethod::routed(Id::new()?),
        route.clone(),
    ];
    for (name, advertised) in [
        (profile, methods),
        ("subtraction/1", vec![route.clone(), fifo.clone()]),
    ] {
        let record = ops.authority.service_change(&ops.mira, name, advertised)?;
        ops.authority.register_service(&record)?;
    }
    assert_eq!(ops.authority.locate(ops.mira.id(), profile)?.endpoint, fifo);
    assert_eq!(remote.locate(ops.mira.id(), profile)?.endpoint, route);
    let err = remote.locate(ops.mira.id(), "subtraction/1").err().unwrap();
    ensure!(
        err.to_string().contains("disallowed connection method"),
        "{err:#}"
    );
    // The existing public placement is a bare path on the operator's machine.
    let err = remote.public_provider(ops.mira.id()).err().unwrap();
    ensure!(
        err.to_string().contains("disallowed connection method"),
        "{err:#}"
    );
    let pins = serde_json::to_vec(&remote)?;
    assert!(!String::from_utf8_lossy(&pins).contains("approved"));
    let restored: Authority = serde_json::from_slice(&pins)?;
    assert!(restored.resolve(ops.mira.id()).is_err());
    Ok(())
}

#[then("replacing the next hop preserves the signed collection placement")]
fn next_hop(w: &mut World) -> Result<()> {
    use trust_network::resources::{Collection, Definition};
    let ops = w.operators.as_ref().unwrap();
    let collection = Collection::named(ops.mira.id(), "workshop");
    let destination = Id::new()?;
    let mut locator = ops.locator(FIRST);
    let local = ConnectionMethod::decode(&locator.access_point)?;
    locator.access_point = ConnectionMethod::routed(destination).locator()?;
    let target = client::routes::Target {
        service: locator.ids,
        profile: trust_network::profiles::IDS.into(),
        destination,
    };
    let placement = ops.directory.assign(
        &ops.network,
        ops.mira.id(),
        collection.collection,
        0,
        locator,
    )?;
    let before = serde_json::to_vec(&placement)?;
    let broken = routed_client(
        ops,
        target.clone(),
        ConnectionMethod::from_path(&ops.root.join("unreachable"))?,
    )?;
    let err = broken.open_collection(&ops.mira, collection).err().unwrap();
    ensure!(err.to_string().contains("service unavailable"), "{err:#}");
    let connected = routed_client(ops, target, local)?;
    let mut channel = connected.open_collection(&ops.mira, collection)?;
    channel.client().define(Definition {
        collection,
        metadata: Default::default(),
        schemas: vec!["journal/note/1".into()],
    })?;
    let after = ops
        .directory
        .local_record(ops.mira.id(), Some(collection.collection))?;
    assert_eq!(before, serde_json::to_vec(&after)?);
    Ok(())
}
