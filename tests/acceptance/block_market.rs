use super::{
    World, binary,
    personal_network::Node,
    record_directory::consumer,
    resource_operators::{FIRST, Operators, SECOND},
};
use anyhow::{Result, ensure};
use cucumber::{then, when};
use runtime::directory_host::{self, Enrollment};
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
    let home = ops.root.join("supplier");
    fs::DirBuilder::new().mode(0o700).create(&home)?;
    fs::DirBuilder::new()
        .mode(0o700)
        .create(home.join("archive"))?;
    let wallet = home.join("archive/wallet.json");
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
            permissions: vec![(ops.mira.id(), supplier.id()), (ops.jo.id(), supplier.id())],
        },
    )?;
    assert!(ops.authority.public_provider(supplier.id()).is_err());
    Ok(())
}

fn start(ops: &Operators) -> Result<(Node, Credential)> {
    let mut child = Node(
        Command::new(binary("tn-node"))
            .current_dir(&ops.root)
            .args(["--home", "supplier", "archive", "--network", "pin"])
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
        local_operator::permit(&network, buyer.id(), dest.id, true)?;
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
    local_operator::permit(&network, a.id, b.id, true)?;
    for (supplier, home) in [(b, "supplier-b"), (a, "supplier-a")] {
        for dest in [one, two] {
            local_operator::permit(&network, supplier.id, dest.id, true)?;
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
    for dir in [one, two] {
        let candidates = lookup(dir)?;
        assert!(candidates.complete && candidates.offers.len() == 2);
        for offer in candidates.offers {
            assert_eq!(archive::buy_advertised(&network, &buyer, &offer)?, block);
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
    assert!(archive::buy_advertised(&network, &buyer, &stale).is_err());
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
        subject: ops.jo.id(),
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
    let pin: ResourceAddress = fs::read_to_string(ops.root.join("exact"))?.parse()?;
    let mut cmd = Command::new(consumer()?);
    cmd.current_dir(&ops.root).args([
        "network/attachment.json",
        "--item",
        "reader",
        &pin.to_string(),
    ]);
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
    ops.directory
        .permit_lookup(&ops.network, c, ops.jo.id(), true)?;
    let mut reader = ops.authority.open_collection(&ops.jo, c)?;
    assert!(reader.client().open_item(item, SCHEMA).is_err());
    grant(ops, FIRST)?;
    assert!(reader.client().list(query(c)).is_err());
    outside_read(ops, None)?;
    let original = reader.client().read(item, SCHEMA)?;
    enroll_supplier(ops)?;
    let (_node, supplier) = start(ops)?;
    let lab = runtime::Network::open(&ops.root.join(FIRST))?;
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
            outside_read(ops, Some(supplier.id))?;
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
    ops.directory
        .permit_lookup(&ops.network, c, ops.jo.id(), true)?;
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
    for run in 0..2 {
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
        let pin = client.submit_data(rev, record.clone(), &bytes[..])?;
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
        local_operator::permit(&network, buyer.id(), service.id, true)?;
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
