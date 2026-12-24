mod merkle;
use super::{
    World, binary,
    personal_network::Node,
    record_directory::consumer,
    resource_operators::{FIRST, Operators, SECOND},
};
use anyhow::{Result, ensure};
use cucumber::{then, when};
use service_host::directory_host::{self, Enrollment};
use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    process::{Command, Stdio},
};
use trust_network::{
    Address, Credential, Id, Wallet, archive::BLOCK_LIMIT, profiles, resolution::Registration,
};

#[when("both IDS operators stop and a block supplier enrolls without placement")]
fn enroll(w: &mut World) -> Result<()> {
    let ops = w.operators.as_mut().unwrap();
    ops.stop(FIRST)?;
    ops.stop(SECOND)?;
    enroll_supplier(ops)
}
fn enroll_supplier(ops: &Operators) -> Result<()> {
    let supplier = Wallet::new()?;
    provision(ops, "supplier", &supplier, &[ops.mira.id(), ops.jo.id()])
}
fn provision(ops: &Operators, name: &str, supplier: &Wallet, buyers: &[Id]) -> Result<()> {
    provision_role(ops, name, "archive", supplier, buyers)
}
pub(super) fn provision_role(
    ops: &Operators,
    name: &str,
    role: &str,
    supplier: &Wallet,
    buyers: &[Id],
) -> Result<()> {
    let home = ops.root.join(name);
    fs::DirBuilder::new().mode(0o700).create(&home)?;
    fs::DirBuilder::new().mode(0o700).create(home.join(role))?;
    let wallet = home.join(role).join("wallet.json");
    store::save(&wallet, &supplier)?;
    fs::set_permissions(wallet, fs::Permissions::from_mode(0o600))?;
    store::save(&ops.root.join("pin"), &ops.authority)?;
    let proof = supplier.sign(Registration {
        network: ops.network.id(),
        recovery: ops.network.credential(),
    })?;
    directory_host::enroll(
        &ops.root.join("network"),
        Enrollment {
            participants: vec![proof],
            identity: None,
            permissions: buyers.iter().map(|&id| (id, supplier.id())).collect(),
        },
    )?;
    assert!(ops.authority.public_provider(supplier.id()).is_err());
    Ok(())
}

fn start(ops: &Operators) -> Result<(Node, Credential)> {
    start_named(ops, "supplier", None)
}
fn start_named(ops: &Operators, name: &str, upstream: Option<Id>) -> Result<(Node, Credential)> {
    let mut command = Command::new(binary("tn-node"));
    command
        .current_dir(&ops.root)
        .args(["--home", name, "archive", "--network", "pin"]);
    if let Some(id) = upstream {
        let path = ops.root.join(format!("{name}.json"));
        store::save(
            &path,
            &serde_json::json!({
                "upstreams":[id.to_string()], "group_width":32, "ttl":3600, "max_block_bytes":BLOCK_LIMIT, "concurrency":4
            }),
        )?;
        command.arg("--distribution").arg(path);
    }
    let mut child = Node(
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut line = String::new();
    BufReader::new(child.0.stdout.take().unwrap()).read_line(&mut line)?;
    let ready: serde_json::Value = serde_json::from_str(&line)?;
    assert_eq!(ready["profile"], profiles::ARCHIVE);
    Ok((child, serde_json::from_value(ready["service"].clone())?))
}

#[then("two outside buyers obtain the same block by hash after the supplier restarts")]
fn buyers(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let (node, service) = start(ops)?;
    let large = vec![255; BLOCK_LIMIT];
    let small = vec![200; 4096];
    let hash = Address::of(&large);
    let blobs = BTreeMap::from([(hash, large), (Address::of(&small), small)]);
    let id = Id::new()?;
    let through = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs()
        + 3600;
    let mut client = trust_network::archive::open(&ops.authority, &ops.mira, service)?;
    assert!(client.have(hash)?.is_none());
    assert!(client.buy(hash).is_err());
    let receipts = client.deposit(id, &blobs, through)?;
    assert_eq!(receipts.len(), 1);
    drop(client);
    drop(node);
    let (_node, again) = start(ops)?;
    assert_eq!(again, service);
    let mut client = trust_network::archive::open(&ops.authority, &ops.mira, service)?;
    assert_eq!(client.deposit(id, &blobs, through)?, receipts);
    assert!(client.deposit(id, &blobs, through + 1).is_err());
    let outside = consumer()?;
    for actor in [&ops.mira, &ops.jo] {
        let file = ops.root.join(actor.id().to_string());
        store::save(&file, actor)?;
        for (hash, expected) in &blobs {
            let output = Command::new(&outside)
                .current_dir(&ops.root)
                .args(["network/attachment.json", "--block"])
                .arg(&file)
                .arg(service.id.to_string())
                .arg(hash.to_string())
                .output()?;
            ensure!(
                output.status.success(),
                "buyer failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            ensure!(output.stdout == *expected, "unexpected delivery");
        }
    }
    let trace = fs::read_to_string(ops.root.join("traffic"))?;
    assert!(!trace.contains("operator_bytes ids"));
    Ok(())
}

#[then("two suppliers advertise a common block in two directories and one withdraws")]
fn advertisements(w: &mut World) -> Result<()> {
    use super::{personal_network::launch, record_directory::service};
    use trust_network::{
        Authority, archive,
        local_operator::{self, Request},
    };
    let root = &w.temp.0;
    w.personal.node = Some(launch(root, &"yes\n".repeat(40))?);
    let network: Authority = store::load(&root.join("client/networks/home"))?;
    let (first, one) = service(root, "first", "directory", &[])?;
    let (second, two) = service(root, "second", "directory", &[])?;
    let (_a, a) = service(root, "supplier-a", "archive", &[])?;
    let (_b, b) = service(root, "supplier-b", "archive", &[])?;
    let buyer = Wallet::new()?;
    local_operator::apply(
        &network,
        Request::EnrollService(buyer.sign(Registration {
            network: network.issuer.id,
            recovery: network.issuer,
        })?),
    )?;
    for dest in [one, two, a, b] {
        local_operator::permit(
            &network,
            trust_network::Id::new()?,
            buyer.id(),
            dest.id,
            true,
        )?;
    }
    let block = vec![123; 4096];
    let hash = Address::of(&block);
    let advertise = |home: &str, withdraw: bool| -> Result<()> {
        let mut command = Command::new(binary("tn-node"));
        command.current_dir(root).args([
            "--home",
            home,
            "advertise",
            "--hash",
            &hash.to_string(),
            "--directory",
            &one.id.to_string(),
            "--directory",
            &two.id.to_string(),
        ]);
        if withdraw {
            command.arg("--withdraw");
        }
        let output = command.output()?;
        ensure!(
            output.status.success(),
            "advertisement failed: {} {}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        );
        Ok(())
    };
    let through = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs()
        + 3600;
    let cached = |mode: &str| -> Result<serde_json::Value> {
        let mut command = Command::new(binary("tn-node"));
        command.current_dir(root).args([
            "--home",
            "supplier-a",
            "cache",
            "--hash",
            &hash.to_string(),
            mode,
        ]);
        if mode == "--source" {
            command.arg(b.id.to_string());
        }
        let output = command.output()?;
        ensure!(
            output.status.success(),
            "cache: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(serde_json::from_slice(
            output
                .stdout
                .split(|c| *c == b'\n')
                .rfind(|l| !l.is_empty())
                .unwrap(),
        )?)
    };
    local_operator::permit(&network, trust_network::Id::new()?, a.id, b.id, true)?;
    for (supplier, home) in [(b, "supplier-b"), (a, "supplier-a")] {
        for dest in [one, two] {
            local_operator::permit(
                &network,
                trust_network::Id::new()?,
                supplier.id,
                dest.id,
                true,
            )?;
        }
        if supplier == b {
            archive::open(&network, &buyer, supplier)?.deposit(
                Id::new()?,
                &BTreeMap::from([(hash, block.clone())]),
                through,
            )?;
        } else {
            let total = std::thread::scope(|scope| -> Result<u64> {
                let one = scope.spawn(|| cached("--source"));
                let two = cached("--source")?;
                Ok(one.join().unwrap()?["upstream_bytes"].as_u64().unwrap()
                    + two["upstream_bytes"].as_u64().unwrap())
            })?;
            assert_eq!(total, block.len() as u64);
        }
        advertise(home, false)?;
    }
    let lookup = |dir| archive::discover(&mut network.directory(&buyer, dir)?, hash, 1);
    let orders = archive::FreeOrders::temporary()?;
    for dir in [one, two] {
        let candidates = lookup(dir)?;
        assert!(candidates.complete && candidates.offers.len() == 2);
        for mut offer in candidates.offers {
            assert_eq!(orders.buy_advertised(&network, &buyer, &offer)?, block);
            offer.offer = Address::of(b"changed");
            assert!(orders.buy_advertised(&network, &buyer, &offer).is_err());
        }
    }
    assert_eq!(cached("--evict")?["still_available"], false);
    assert!(archive::open(&network, &buyer, a)?.have(hash)?.is_none());
    assert_eq!(archive::open(&network, &buyer, b)?.buy(hash)?, block);
    let host = local_storage::Installation::open(&root.join("host"))?;
    let cache = host.cache(8192)?;
    archive::Cache::put(&cache, hash, &block)?;
    let result = Command::new(binary("tn-node"))
        .current_dir(root)
        .args([
            "--home",
            "supplier-a",
            "cache",
            "--hash",
            &hash.to_string(),
            "--host-cache",
            "host",
        ])
        .output()?;
    ensure!(
        result.status.success(),
        "promotion failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    archive::open(&network, &buyer, a)?.deposit(
        Id::new()?,
        &BTreeMap::from([(hash, block.clone())]),
        through,
    )?;
    assert_eq!(cached("--evict")?["still_available"], true);
    for dir in [one, two] {
        let current = lookup(dir)?;
        assert!(
            current.complete && current.offers.len() == 1 && current.offers[0].provider == b.id
        );
    }
    let owner: Wallet = store::load(&root.join("supplier-b/archive/wallet.json"))?;
    network.register_service(&network.service_change(&owner, profiles::ARCHIVE, vec![])?)?;
    let stale = lookup(one)?.offers.remove(0);
    assert!(orders.buy_advertised(&network, &buyer, &stale).is_err());
    drop((first, second));
    assert_eq!(archive::open(&network, &buyer, a)?.buy(hash)?, block);
    Ok(())
}

use trust_network::{
    archive,
    authorization::{Grant, Rights},
    cas,
    resources::{
        Collection, Content, Data, Link, Payload, Query, Record, Target, address::ResourceAddress,
    },
};
const SCHEMA: &str = "recording/sealed/1";
fn recordings(ops: &Operators) -> Collection {
    Collection::named(ops.mira.id(), "recordings")
}
fn query(collection: Collection) -> Query {
    Query {
        linked_to: None,
        collection,
        schema: None,
        after: None,
        limit: 6,
    }
}

#[then("empty, inline and multi-frame items verify and incomplete reads stay provisional")]
fn direct(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let c = recordings(ops);
    ops.define(&ops.mira, c, vec![SCHEMA.into()], FIRST)?;
    let mut route = ops.authority.open_collection(&ops.mira, c)?;
    let rev = route.revision();
    let mut client = route.client();
    for bytes in [vec![], b"hello".to_vec(), vec![255; 1_048_577]] {
        let item = c.item(Address::of(&bytes));
        let inline = bytes.len() == 5;
        let content = if inline {
            Content::Value(bytes.clone())
        } else {
            Content::Data(Payload::of(&bytes))
        };
        let record = ops.mira.sign(Record {
            item,
            schema: SCHEMA.into(),
            revision: 1,
            content,
        })?;
        if inline {
            client.submit(rev, record)?;
        } else {
            if !bytes.is_empty() {
                assert!(
                    client
                        .submit_data(rev, record.clone(), &bytes[..33])
                        .is_err()
                );
                assert!(client.submit(rev, record.clone()).is_err());
            }
            client.submit_data(rev, record, &bytes[..])?;
        }
        let mut reader = client.open_item(item, SCHEMA)?;
        assert_eq!(reader.data(), &Data::ByteStream);
        if bytes.len() > 1000 {
            let mut sink = vec![];
            reader.range(123..190_000, &(), &mut sink)?;
            assert_eq!(sink, bytes[123..190_000]);
            assert!(!reader.verified());
            assert!(reader.copy(&(), &mut [0; 7][..]).is_err());
            assert!(!reader.verified());
        }
        let mut got = vec![];
        reader.copy(&(), &mut got)?;
        assert!(reader.verified() && bytes == got);
    }
    let page = client.list(query(c))?;
    assert_eq!(page.records.len(), 3);
    assert!(serde_json::to_vec(&page)?.len() < 32 * 1024);
    Ok(())
}

fn grant(ops: &Operators, host: &str) -> Result<()> {
    let c = recordings(ops);
    let target = Target::Item(c.item(Address::of(b"file")));
    let grant = ops.mira.sign(Grant {
        issuance: Id::new()?,
        network: ops.network.credential(),
        subject: ops.jo.id().into(),
        service: ops.locator(host).ids.id,
        profile: profiles::IDS.into(),
        scope: target.scope()?,
        rights: Rights::Direct(vec![target.read()]),
        through: u64::MAX,
    })?;
    ops.authority
        .open_collection(&ops.mira, c)?
        .client()
        .grant(target, grant)?;
    Ok(())
}
fn outside_read(ops: &Operators, service: Option<Id>) -> Result<()> {
    read_item(ops, service, None)
}
fn read_item(ops: &Operators, service: Option<Id>, width: Option<u8>) -> Result<()> {
    let pin: ResourceAddress = fs::read_to_string(ops.root.join("exact"))?.parse()?;
    let mut cmd = Command::new(consumer()?);
    cmd.current_dir(&ops.root).args([
        "network/attachment.json",
        if width.is_some() {
            "--grouped-item"
        } else {
            "--item"
        },
        "reader",
        &pin.to_string(),
    ]);
    if let Some(n) = width {
        cmd.arg(n.to_string());
    }
    if let Some(id) = service {
        cmd.arg(id.to_string());
    }
    let output = cmd.output()?;
    ensure!(
        output.status.success(),
        "outside reader: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    ensure!(
        output.stdout == fs::read(ops.root.join("sealed"))?,
        "different ciphertext"
    );
    ensure!(
        crypto::aead::open(&[77; 32], b"recording", &output.stdout)? == vec![99; 18000],
        "bad plaintext"
    );
    Ok(())
}
#[then("the same authorized item verifies through two layouts and detects a substituted recording")]
fn layouts(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let c = recordings(ops);
    ops.define(&ops.mira, c, vec![SCHEMA.into()], FIRST)?;
    let item = c.item(Address::of(b"file"));
    let bytes = crypto::aead::seal(&[77; 32], b"recording", &vec![99; 18000])?;
    let payload = Payload::of(&bytes);
    let record = ops.mira.sign(Record {
        item,
        schema: SCHEMA.into(),
        revision: 1,
        content: Content::Data(payload),
    })?;
    let mut route = ops.authority.open_collection(&ops.mira, c)?;
    let rev = route.revision();
    let pin = route.client().submit_data(rev, record, &bytes[..])?;
    let exact = ResourceAddress {
        network: Some(ops.network.id()),
        link: Link::Revision(pin.clone()),
    };
    fs::write(ops.root.join("exact"), exact.to_string())?;
    fs::write(ops.root.join("sealed"), &bytes)?;
    store::save(&ops.root.join("reader"), &ops.jo)?;
    ops.directory.permit_lookup(
        &ops.network,
        trust_network::Id::new()?,
        c,
        ops.jo.id(),
        true,
    )?;
    let mut reader = ops.authority.open_collection(&ops.jo, c)?;
    assert!(reader.client().open_item(item, SCHEMA).is_err());
    grant(ops, FIRST)?;
    assert!(reader.client().list(query(c)).is_err());
    outside_read(ops, None)?;
    let original = reader.client().read(item, SCHEMA)?;
    let x = Wallet::new()?;
    let y = Wallet::new()?;
    provision(ops, "intermediary", &x, &[ops.jo.id()])?;
    provision(ops, "supplier", &y, &[ops.jo.id(), ops.mira.id(), x.id()])?;
    let (_node, supplier) = start(ops)?;
    let lab = service_host::Network::open(&ops.root.join(FIRST))?;
    let host = lab.wallet("ids")?;
    let ids =
        identity::collections::Collections::new(&lab.providers, &host, ops.network.credential());
    let mut prior = None;
    let mut buyer = archive::open(&ops.authority, &ops.mira, supplier)?;
    for (mode, correct) in [
        (cas::Mode::Small, true),
        (cas::Mode::Large, false),
        (cas::Mode::Large, true),
    ] {
        let mut blobs = BTreeMap::new();
        let mut value = bytes.clone();
        if !correct {
            value[0] ^= 1;
        }
        let (root, _) = cas::pack(&value[..], payload.length, &[], mode, |hash, b| {
            blobs.insert(hash, b.to_vec());
            Ok(())
        })?;
        assert_ne!(prior, Some(root.root));
        prior = Some(root.root);
        buyer.deposit(Id::new()?, &blobs, u64::MAX)?;
        ids.set_source(
            &pin,
            payload,
            &Data::ArchiveLink {
                service: supplier.id,
                root,
            },
        )?;
        let mut client = reader.client();
        let mut open = client.open_item(item, SCHEMA)?;
        assert_eq!(open.metadata(), &original);
        assert_eq!(open.pin(), &pin);
        assert!(open.copy(&(), std::io::sink()).is_err());
        if correct {
            // Y is online and would admit Jo. Choosing a stock-only X must
            // fail before Jo ever buys from the link's original supplier.
            if matches!(mode, cas::Mode::Small) {
                let (_disabled, _) = start_named(ops, "intermediary", None)?;
                let pool =
                    archive::Pool::connect(&ops.authority, &ops.jo, supplier.id, &[x.id()], &())?;
                assert!(open.copy(&pool, std::io::sink()).is_err());
                assert!(
                    !ops.root
                        .join("supplier/archive/providers")
                        .join(y.id().to_string())
                        .join("market/orders")
                        .exists()
                );
            }
            let (_x, intermediary) = start_named(ops, "intermediary", Some(supplier.id))?;
            read_item(ops, Some(intermediary.id), Some(32))?;
        } else {
            let pool =
                archive::Pool::connect(&ops.authority, &ops.jo, supplier.id, &[supplier.id], &())?;
            let err = open.copy(&pool, std::io::sink()).unwrap_err();
            ensure!(
                err.to_string().contains("payload digest mismatch"),
                "{err:#}"
            );
            assert!(!open.verified());
        }
    }
    Ok(())
}

#[then("the collection moves with Archive offline and a new reader permission restores delivery")]
fn relocate(w: &mut World) -> Result<()> {
    let ops = w.operators.as_ref().unwrap();
    let c = recordings(ops);
    let package = ops.export("recordings", Some(SECOND))?;
    let mut incomplete = package.clone();
    incomplete.backings.clear();
    assert!(
        incomplete
            .verify(ops.network.credential(), c, &package.checkpoint.body.source)
            .is_err()
    );
    let handoff = ops.stage("recordings", SECOND, &package)?;
    ops.switch(&handoff)?;
    let item = c.item(Address::of(b"file"));
    ops.directory.permit_lookup(
        &ops.network,
        trust_network::Id::new()?,
        c,
        ops.jo.id(),
        true,
    )?;
    let mut reader = ops.authority.open_collection(&ops.jo, c)?;
    assert!(reader.client().open_item(item, SCHEMA).is_err());
    grant(ops, SECOND)?;
    let (_node, supplier) = start(ops)?;
    outside_read(ops, Some(supplier.id))
}

#[then(
    "one local start runs an independent Archive and record Directory and reuses a deposit after restart"
)]
fn personal(w: &mut World) -> Result<()> {
    use super::{personal_network::launch_with, tn::tn};
    use trust_network::{Authority, local_operator, resources::Definition};
    let root = &w.temp.0;
    let network: Authority = store::load(&root.join("client/networks/home"))?;
    let owner = Wallet::new()?;
    let collection = Collection::named(owner.id(), "personal");
    let bytes: Vec<_> = (0..1_600_000).map(|n| (n % 251) as u8).collect();
    let item = collection.item(Address::of(&bytes));
    let record = owner.sign(Record {
        item,
        schema: SCHEMA.into(),
        revision: 1,
        content: Content::Data(Payload::of(&bytes)),
    })?;
    let mut previous = None;
    let mut retained = None;
    for run in 0..3 {
        let node = launch_with(root, &"yes\n".repeat(10), &["--archive", "--records"])?;
        if run == 0 {
            local_operator::enroll(&network, &owner)?;
            local_operator::assign(&network, &owner, collection)?;
        }
        let directory: Wallet =
            store::load(&root.join("client/operator/local-directory/directory/wallet.json"))?;
        assert!(
            network
                .directory(&owner, directory.credential())?
                .lookup(item.key, None)?
                .records
                .is_empty()
        );
        let mut route = network.open_collection(&owner, collection)?;
        let rev = route.revision();
        let mut client = route.client();
        client.define(Definition {
            collection,
            schemas: vec![SCHEMA.into(), "sample/note/1".into()],
            metadata: Default::default(),
        })?;
        let supplier =
            service_host::Network::open(&root.join("client/operator/local-archive/archive"))?;
        let provider = supplier.attachment.role("archive")?;
        let events = supplier
            .providers
            .join(provider.id.to_string())
            .join("market/events");
        let receipts = root
            .join("client/operator/ids/deposits")
            .join(record.reference()?.to_string())
            .join(provider.id.to_string())
            .join("large/receipts");
        if run == 0 {
            // The Archive finishes retention, but the IDS cannot install its
            // copy of the receipt. Restart with no acceptance to replay.
            fs::create_dir_all(&receipts)?;
            assert!(client.submit_data(rev, record.clone(), &bytes[..]).is_err());
            fs::remove_dir(&receipts)?;
            assert_eq!(super::history::revisions(&events)?, 2);
            let event: serde_json::Value = store::load(&events.join(format!("{:020}.json", 2)))?;
            let receipt: trust_network::Signed<archive::Receipt> =
                serde_json::from_value(event["Retained"].clone())?;
            receipt.verify(provider)?;
            retained = Some(receipt);
            let mut fresh = network.open_collection(&owner, collection)?;
            assert!(fresh.client().list(query(collection))?.records.is_empty());
            tn(root, &["stop"])?;
            drop(node);
            continue;
        }
        let pin = client.submit_data(rev, record.clone(), &bytes[..])?;
        let recovered: Vec<trust_network::Signed<archive::Receipt>> = store::load(&receipts)?;
        assert_eq!(recovered, retained.as_slice());
        assert_eq!(super::history::revisions(&events)?, 2);
        let mut reader = client.open_item(item, SCHEMA)?;
        let Data::ArchiveLink {
            service,
            root: layout,
        } = reader.data()
        else {
            anyhow::bail!("expected automatic retention")
        };
        let current = (pin, *service, layout.root);
        assert!(network.public_provider(*service).is_err());
        let pool = archive::Pool::connect(&network, &owner, *service, &[*service], &())?;
        let mut output = vec![];
        reader.copy(&pool, &mut output)?;
        assert!(reader.verified() && output == bytes);
        drop(pool);
        if let Some(old) = previous {
            assert_eq!(old, current);
            let note = client.submit(
                rev,
                owner.sign(Record {
                    item: collection.item(Address::of(b"note")),
                    schema: "sample/note/1".into(),
                    revision: 1,
                    content: Content::Document {
                        definition: None,
                        links: vec![trust_network::resources::Relation {
                            name: "attachment".into(),
                            target: Link::Revision(current.0.clone()),
                        }],
                        value: br#"{"title":"Orchard"}"#.to_vec(),
                    },
                })?,
            )?;
            let address = ResourceAddress {
                network: Some(network.issuer.id),
                link: Link::Revision(note),
            };
            store::save(&root.join("owner.json"), &owner)?;
            let output = Command::new(consumer()?)
                .current_dir(root)
                .args([
                    "client/operator/network/attachment.json",
                    "--document",
                    "owner.json",
                    &address.to_string(),
                    &current.1.to_string(),
                ])
                .output()?;
            ensure!(
                output.status.success(),
                "outside attachment: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(output.stdout == bytes);
        }
        previous = Some(current);
        tn(root, &["stop"])?;
        drop(node);
    }
    Ok(())
}

#[then(
    "three partial suppliers cover one recording and losing coverage identifies the missing block"
)]
fn partial_suppliers(w: &mut World) -> Result<()> {
    use super::{personal_network::launch, record_directory::service};
    use trust_network::{
        Authority,
        data::Blocks,
        local_operator::{self, Request},
    };
    let root = &w.temp.0;
    w.personal.node = Some(launch(root, &"yes\n".repeat(32))?);
    let network: Authority = store::load(&root.join("client/networks/home"))?;
    let buyer = Wallet::new()?;
    local_operator::apply(
        &network,
        Request::EnrollService(buyer.sign(Registration {
            network: network.issuer.id,
            recovery: network.issuer,
        })?),
    )?;
    let bytes: Vec<_> = (0..36000).map(|i| (i % 251) as u8).collect();
    let mut blocks = Vec::new();
    let length = bytes.len() as u64;
    let (share, stats) = cas::pack(&bytes[..], length, &[], cas::Mode::Small, |h, b| {
        blocks.push((h, b.to_vec()));
        Ok(())
    })?;
    let child = cas::Child {
        share,
        logical_bytes: length,
    };
    let through = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs()
        + 3600;
    let mut nodes = vec![];
    let mut ids = vec![];
    for (k, name) in ["north", "east", "west"].iter().enumerate() {
        let (node, service) = service(root, name, "archive", &[])?;
        local_operator::permit(
            &network,
            trust_network::Id::new()?,
            buyer.id(),
            service.id,
            true,
        )?;
        let inventory = blocks
            .iter()
            .enumerate()
            .filter(|(n, _)| *n >= stats.data_blocks as usize || *n % 3 != k)
            .map(|(_, b)| b.clone())
            .collect::<BTreeMap<_, _>>();
        assert!(inventory.len() < blocks.len());
        let mut provider = archive::open(&network, &buyer, service)?;
        provider.deposit(Id::new()?, &inventory, through)?;
        ids.push(service.id);
        nodes.push(node);
    }
    let host = local_storage::Installation::open(&root.join("reader-cache"))?;
    let cache = host.cache(1 << 20)?;
    let read = |pool: &archive::Pool, range: std::ops::Range<u64>| -> Result<()> {
        let mut output = vec![];
        cas::read_child_batched(
            &child,
            range.clone(),
            |h| pool.fetch(ids[0], h),
            |hs| pool.prepare(ids[0], hs),
            &mut output,
        )?;
        assert_eq!(output, &bytes[range.start as usize..range.end as usize]);
        Ok(())
    };
    let pool = archive::Pool::connect(&network, &buyer, ids[0], &ids, &cache)?;
    drop(nodes.remove(0));
    read(&pool, 901..27772)?;
    assert_eq!(
        pool.traffic()
            .iter()
            .filter(|(_, bytes)| *bytes > 0)
            .count(),
        2
    );
    read(&pool, 0..length)?;
    assert_eq!(
        pool.traffic().iter().map(|(_, n)| n).sum::<usize>(),
        blocks.len() * 4096
    );
    drop(pool);
    let cache = host.cache(1 << 20)?;
    let warm = archive::Pool::connect(&network, &buyer, ids[0], &[], &cache)?;
    read(&warm, 0..length)?;
    assert_eq!(warm.hits(), blocks.len());
    let cold = archive::Pool::connect(&network, &buyer, ids[0], &ids[1..2], &())?;
    let err = read(&cold, 4051..8102).unwrap_err();
    assert!(
        format!("{err:#}").contains(&blocks[1].0.to_string()),
        "{err:#}"
    );
    let resumed = archive::Pool::connect(&network, &buyer, ids[0], &ids[1..], &())?;
    read(&resumed, 4051..8102)?;
    Ok(())
}

#[then("two outside buyers share one upstream fill and a third buys after the origin leaves")]
fn demand(w: &mut World) -> Result<()> {
    use archive::Supply;
    let ops = w.operators.as_mut().unwrap();
    ops.stop(FIRST)?;
    ops.stop(SECOND)?;
    let ops = &*ops;
    let x = Wallet::new()?;
    let y = Wallet::new()?;
    let lee = Wallet::new()?;
    directory_host::enroll(
        &ops.root.join("network"),
        Enrollment {
            participants: vec![lee.sign(Registration {
                network: ops.network.id(),
                recovery: ops.network.credential(),
            })?],
            identity: None,
            permissions: vec![],
        },
    )?;
    provision(
        ops,
        "x",
        &x,
        &[ops.mira.id(), ops.jo.id(), lee.id(), y.id()],
    )?;
    provision(ops, "y", &y, &[x.id()])?;
    let (origin, yc) = start_named(ops, "y", Some(x.id()))?;
    let (seller, xc) = start_named(ops, "x", Some(y.id()))?;
    let data = vec![232; BLOCK_LIMIT];
    let hash = Address::of(&data);
    let through = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs()
        + 3600;
    let mut upstream = archive::open(&ops.authority, &x, yc)?;
    let mut customer = archive::open(&ops.authority, &ops.jo, xc)?;
    // A mutual preference with no stock must terminate without a purchase.
    assert!(customer.quote(hash).is_err());
    assert!(upstream.quote(hash).is_err());
    upstream.deposit(Id::new()?, &BTreeMap::from([(hash, data.clone())]), through)?;
    let market = |home: &str, id: Id| {
        ops.root
            .join(home)
            .join("archive/providers")
            .join(id.to_string())
            .join("market")
    };
    let orders = |home: &str, id: Id| market(home, id).join("orders");
    let refused = customer.quote(hash)?;
    assert_eq!(refused.body.supply, Supply::OnDemand);
    assert!(customer.stock_quote(hash).is_err());
    for _ in 0..2 {
        assert!(customer.have(hash)?.is_none());
    }
    assert!(!ops.root.join("x/upstream").exists());
    assert!(!orders("y", y.id()).exists());
    assert!(!orders("x", x.id()).exists());
    let outside = consumer()?;
    for actor in [&ops.jo, &ops.mira, &lee] {
        store::save(&ops.root.join(actor.id().to_string()), actor)?;
    }
    let buy = |actor: Id, wanted: Address| -> Result<_> {
        Ok(Command::new(&outside)
            .current_dir(&ops.root)
            .args([
                "network/attachment.json",
                "--pool-block",
                &actor.to_string(),
                &y.id().to_string(),
                &x.id().to_string(),
                &wanted.to_string(),
            ])
            .output()?)
    };
    let check = |actor| -> Result<()> {
        let output = buy(actor, hash)?;
        ensure!(
            output.status.success(),
            "outside buyer: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        ensure!(
            output.stdout == data,
            "buyer did not receive original bytes"
        );
        Ok(())
    };
    std::thread::scope(|scope| -> Result<()> {
        let first = scope.spawn(|| check(ops.jo.id()));
        let second = check(ops.mira.id());
        first.join().unwrap()?;
        second
    })?;
    assert_eq!(customer.have(hash)?, Some(refused.body.block));
    let stock = customer.stock_quote(hash)?;
    assert_eq!(stock.body.supply, Supply::Stock);
    let ledger = |home: &str, id: Id| -> Result<Vec<_>> {
        let mut receipts = vec![];
        for entry in fs::read_dir(orders(home, id))? {
            for row in fs::read_dir(entry?.path())? {
                let path = row?.path();
                if path.extension().is_some_and(|s| s == "json") {
                    let event: serde_json::Value = store::load(&path)?;
                    if let Some(d) = event.get("Dispatched") {
                        let receipt: trust_network::Signed<archive::Dispatch> =
                            serde_json::from_value(d.clone())?;
                        receipt.verify(if id == x.id() { xc } else { yc })?;
                        receipts.push(receipt.body.buyer);
                    }
                }
            }
        }
        receipts.sort();
        Ok(receipts)
    };
    assert_eq!(ledger("y", y.id())?, [x.id()]);
    let mut buyers = vec![ops.jo.id(), ops.mira.id()];
    buyers.sort();
    assert_eq!(ledger("x", x.id())?, buyers);
    // Lose the response after committing an order and resume on another circuit.
    let retry = Id::new()?;
    let mut channel = ops.authority.channel(&ops.jo, xc, profiles::ARCHIVE)?;
    let _: archive::Reply = channel.call(
        trust_network::Pattern::Command,
        &archive::Request::Fetch {
            order: retry,
            quote: stock.clone(),
            offset: 0,
        },
    )?;
    drop((channel, customer, upstream, origin, seller));
    let (_seller, again) = start_named(ops, "x", Some(y.id()))?;
    assert_eq!(again, xc);
    check(lee.id())?;
    let mut customer = archive::open(&ops.authority, &ops.jo, again)?;
    ensure!(customer.fetch(retry, &stock)?.0 == data);
    assert_eq!(ledger("x", x.id())?.len(), 4);
    assert_eq!(ledger("y", y.id())?, [x.id()]);
    let missing = Address::of(b"missing");
    let output = buy(lee.id(), missing)?;
    assert!(
        !output.status.success()
            && String::from_utf8_lossy(&output.stderr).contains(&missing.to_string())
    );
    Ok(())
}

#[then("disconnecting the first buyer during a miss leaves the second buyer's order intact")]
fn cancel_during_fill(w: &mut World) -> Result<()> {
    use std::time::{Duration, Instant};
    let ops = w.operators.as_ref().unwrap();
    let x = Wallet::new()?;
    let y = Wallet::new()?;
    provision(ops, "x", &x, &[ops.jo.id(), ops.mira.id()])?;
    provision(ops, "y", &y, &[x.id()])?;
    let (_origin, yc) = start_named(ops, "y", None)?;
    let (_seller, _) = start_named(ops, "x", Some(y.id()))?;
    let data = vec![88; 4096];
    let hash = Address::of(&data);
    archive::open(&ops.authority, &x, yc)?.deposit(
        Id::new()?,
        &BTreeMap::from([(hash, data.clone())]),
        u64::MAX,
    )?;
    // Hold the acquisition gate until both accepted orders are durable.
    let gate = ops.root.join("x/upstream").join(hash.to_string());
    fs::create_dir_all(&gate)?;
    let hold = fs::File::open(&gate)?;
    hold.lock()?;
    let outside = consumer()?;
    let start = |wallet: &Wallet| -> Result<Node> {
        let id = wallet.id().to_string();
        store::save(&ops.root.join(&id), wallet)?;
        Ok(Node(
            Command::new(&outside)
                .current_dir(&ops.root)
                .args([
                    "network/attachment.json",
                    "--pool-block",
                    &id,
                    &y.id().to_string(),
                    &x.id().to_string(),
                    &hash.to_string(),
                ])
                .stdout(Stdio::piped())
                .spawn()?,
        ))
    };
    let first = start(&ops.jo)?;
    let mut second = start(&ops.mira)?;
    let orders = ops
        .root
        .join("x/archive/providers")
        .join(x.id().to_string())
        .join("market/orders");
    let start = Instant::now();
    loop {
        let ready = fs::read_dir(&orders)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().join("00000000000000000001.json").exists())
            .count();
        if ready == 2 {
            break;
        }
        ensure!(
            start.elapsed() < Duration::from_secs(20),
            "waiting for accepted orders"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    drop(first);
    drop(hold);
    let mut received = vec![];
    std::io::Read::read_to_end(&mut second.0.stdout.take().unwrap(), &mut received)?;
    ensure!(second.0.wait()?.success() && received == data);
    let origin = ops
        .root
        .join("y/archive/providers")
        .join(y.id().to_string())
        .join("market/orders");
    assert_eq!(fs::read_dir(origin)?.count(), 1);
    Ok(())
}

#[then(
    "a second Archive discovers the first listener's supplier and resells only the requested opening"
)]
fn discovered_opening(w: &mut World) -> Result<()> {
    use super::{
        personal_network::launch,
        record_directory::{configured_service, service},
    };
    use std::time::{Duration, Instant};
    use trust_network::{
        Authority,
        data::Blocks,
        local_operator::{self, Request},
    };
    let root = &w.temp.0;
    w.personal.node = Some(launch(root, &"yes\n".repeat(45))?);
    let network: Authority = store::load(&root.join("client/networks/home"))?;
    let (records, directory) = service(root, "ads", "directory", &[])?;
    let (origin, y) = service(root, "y", "archive", &[])?;
    let start = |name: &str, upstream: Option<Id>| {
        let file = root.join(format!("{name}.json"));
        let known: Vec<_> = upstream.into_iter().map(|id| id.to_string()).collect();
        let policy = serde_json::json!({
            "upstreams":known, "lookup":[directory.id.to_string()],
            "publish":[directory.id.to_string()], "ttl":3600, "max_block_bytes":4096,
            "cache_bytes": 6 * 4096, "concurrency":4,
        });
        store::save(&file, &policy)?;
        configured_service(root, name, "archive", &[], Some(&file))
    };
    let (disabled, x) = service(root, "x", "archive", &[])?;
    let (_last, z) = start("z", None)?;
    let jo = Wallet::new()?;
    let lee = Wallet::new()?;
    let next = Wallet::new()?;
    for actor in [&jo, &lee, &next] {
        local_operator::apply(
            &network,
            Request::EnrollService(actor.sign(Registration {
                network: network.issuer.id,
                recovery: network.issuer,
            })?),
        )?;
    }
    for (actor, service) in [
        (x.id, y.id),
        (z.id, x.id),
        (x.id, directory.id),
        (z.id, directory.id),
        (jo.id(), x.id),
        (lee.id(), z.id),
        (next.id(), z.id),
        (next.id(), directory.id),
    ] {
        local_operator::permit(&network, trust_network::Id::new()?, actor, service, true)?;
    }
    // One minute of unsigned 8-bit mono samples at 1,000 samples a second.
    let samples = (0..60000).map(|i| (i % 251) as u8).collect::<Vec<_>>();
    let mut blobs = BTreeMap::new();
    let (share, _) = cas::pack(
        &samples[..],
        samples.len() as u64,
        &[],
        cas::Mode::Small,
        |h, b| {
            blobs.insert(h, b.to_vec());
            Ok(())
        },
    )?;
    let owner: Wallet = store::load(&root.join("x/archive/wallet.json"))?;
    archive::open(&network, &owner, y)?.deposit(Id::new()?, &blobs, u64::MAX)?;
    let child = cas::Child {
        share,
        logical_bytes: samples.len() as u64,
    };
    let play = |buyer: &Wallet, selected: Id| -> Result<()> {
        let pool = archive::Pool::connect(&network, buyer, y.id, &[selected], &())?;
        let mut output = vec![];
        cas::read_child_batched(
            &child,
            0..15000,
            |h| pool.fetch(y.id, h),
            |hs| pool.prepare(y.id, hs),
            &mut output,
        )?;
        ensure!(output == samples[..15000], "incorrect opening");
        Ok(())
    };
    let inventory = |name: &str, id: Id| -> Result<Vec<Address>> {
        let path = root
            .join(name)
            .join("archive/providers")
            .join(id.to_string())
            .join("market/blocks");
        let mut hashes = fs::read_dir(path)?
            .map(|e| e?.file_name().to_str().unwrap().parse())
            .collect::<Result<Vec<_>>>()?;
        hashes.sort();
        Ok(hashes)
    };
    assert!(play(&jo, x.id).is_err());
    assert!(inventory("x", x.id)?.is_empty());
    assert!(!root.join("x/listings").exists());
    drop((disabled, records));
    let (first, again) = start("x", Some(y.id))?;
    assert_eq!(x, again);
    play(&jo, x.id)?;
    drop((jo, origin));
    let opening = inventory("x", x.id)?;
    assert_eq!(opening.len(), 5);
    assert!(opening.contains(&child.share.root));
    assert!(opening.len() < blobs.len());
    // Let the publisher commit while Directory is unavailable. Retry after restart.
    let wait = |check: &mut dyn FnMut() -> Result<bool>| -> Result<()> {
        let start = Instant::now();
        while !check()? {
            ensure!(
                start.elapsed() < Duration::from_secs(40),
                "listing did not converge"
            );
            std::thread::sleep(Duration::from_millis(200));
        }
        Ok(())
    };
    wait(&mut || {
        Ok(opening.iter().all(|h| {
            root.join("x/listings")
                .join(h.to_string())
                .join("00000000000000000001.json")
                .exists()
        }))
    })?;
    drop(first);
    let (_directory, again) = service(root, "ads", "directory", &[])?;
    assert_eq!(directory, again);
    let (first, again) = start("x", Some(y.id))?;
    assert_eq!(x, again);
    let listed = |hash, supplier| -> Result<bool> {
        let mut client = network.directory(&next, directory)?;
        Ok(archive::discover(&mut client, hash, 1)?
            .offers
            .iter()
            .any(|offer| offer.provider == supplier))
    };
    for &hash in &opening {
        wait(&mut || listed(hash, x.id))?;
    }
    play(&lee, z.id)?;
    drop((lee, first));
    assert_eq!(inventory("z", z.id)?, opening);
    play(&next, z.id)?;
    let removed = child.share.root;
    wait(&mut || listed(removed, z.id))?;
    let corrupt = opening.iter().copied().find(|&h| h != removed).unwrap();
    wait(&mut || listed(corrupt, z.id))?;
    fs::write(
        root.join("z/archive/providers")
            .join(z.id.to_string())
            .join("market/blocks")
            .join(corrupt.to_string()),
        b"damaged",
    )?;
    wait(&mut || Ok(!listed(corrupt, z.id)?))?;
    assert!(
        archive::open(&network, &next, z)?
            .stock_quote(corrupt)
            .is_err()
    );
    let result = Command::new(binary("tn-node"))
        .current_dir(root)
        .args([
            "--home",
            "z",
            "cache",
            "--hash",
            &removed.to_string(),
            "--evict",
        ])
        .output()?;
    ensure!(
        result.status.success(),
        "eviction: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!listed(removed, z.id)?);
    let error = play(&next, z.id).unwrap_err();
    ensure!(
        format!("{error:#}").contains(&removed.to_string()),
        "wrong coverage gap: {error:#}"
    );
    Ok(())
}
