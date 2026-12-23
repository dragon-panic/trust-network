mod participants;
mod recovery;
#[path = "../fixtures/application_studio.rs"]
pub(crate) mod releases;

use super::{
    World,
    tn::{denied, tn},
};
use anyhow::{Context, Result};
use cucumber::then;
use serde_json::json;
use std::fs;
use trust_network::publications::{HOME, SCHEMA};

#[then("she approves one home document and follows its retained entries privately")]
fn personal(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    let uri = tn(root, &["publication", "home"])?;
    let address = uri.as_str().unwrap();
    denied(root, &["publication", "open", address])?;
    tn(root, &["collection", "create", HOME, "--schema", SCHEMA])?;
    tn(root, &["private", "create", "reading", "--cache"])?;
    let pending = tn(
        root,
        &["publication", "follow", "reading", address, "--offline"],
    )?;
    assert_eq!(pending["pending"], true);
    tn(root, &["private", "sync", "reading"])?;
    let refresh = [
        "publication",
        "refresh",
        "reading",
        pending["item"].as_str().unwrap(),
    ];
    let path = root.join("draft.json");
    let mut draft = json!({"title":"Field notes","form":"feed","entries":[]});
    let write = |d: &serde_json::Value| fs::write(&path, d.to_string());
    let mut previous = String::new();
    for revision in 0..=3 {
        let expected = revision.to_string();
        let edit = [
            "publication",
            "edit",
            "home",
            "draft.json",
            "--expected",
            &expected,
        ];
        write(&draft)?;
        let preview = tn(root, &edit)?;
        assert_eq!(preview["address"], uri);
        let approved = preview["approve"].as_str().unwrap();
        let submit = [edit.as_slice(), &["--approve", approved]].concat();
        if revision == 0 {
            write(&json!({"title":"Swapped","form":"feed","entries":[]}))?;
            denied(root, &submit)?;
            write(&draft)?;
        }
        let result = tn(root, &submit)?;
        if !previous.is_empty() {
            denied(root, &["publication", "open", &previous])?;
        }
        previous = result["exact"].as_str().unwrap().to_owned();
        let current = tn(root, &["publication", "open", &previous])?;
        assert_eq!(current["document"], preview["document"]);
        let changed = tn(root, &refresh)?;
        assert_eq!(
            changed["new_entries"],
            match revision {
                1 => json!(["first"]),
                3 => json!([
                    "extra0", "extra1", "extra2", "extra3", "extra4", "extra5", "extra6", "extra7"
                ]),
                _ => json!([]),
            }
        );
        assert_eq!(tn(root, &refresh)?["changed"], false);
        match revision {
            0 => {
                let review = tn(
                    root,
                    &["publication", "review", &previous, "The opening selection"],
                )?;
                draft["entries"] = json!([{"id":"first","references":[{"name":"selection","address":address,"review":review["review"]}]}]);
            }
            1 => draft["entries"][0]["title"] = json!("Edited"),
            2 => {
                for i in 0..8 {
                    draft["entries"].as_array_mut().unwrap().push(json!({"id":format!("extra{i}"),"references":[{"name":"source","address":address}]}));
                }
            }
            _ => assert_eq!(preview["stream"], true),
        }
    }
    Ok(())
}

#[then("only an explicitly released home is visible to another enrolled reader")]
fn public(w: &mut World) -> Result<()> {
    let root = &w.temp.0;
    tn(root, &["collection", "create", HOME, "--schema", SCHEMA])?;
    fs::write(
        root.join("home.json"),
        r#"{"title":"Field notes","form":"set","entries":[]}"#,
    )?;
    let edit = [
        "publication",
        "edit",
        "home",
        "home.json",
        "--expected",
        "0",
    ];
    let preview = tn(root, &edit)?;
    let address = preview["address"].as_str().unwrap();
    let accepted = tn(
        root,
        &[
            edit.as_slice(),
            &["--approve", preview["approve"].as_str().unwrap()],
        ]
        .concat(),
    )?;
    let exact = accepted["exact"].as_str().unwrap();
    tn(root, &["persona", "create", "jo"])?;
    tn(root, &["network", "enroll", "jo", "--network", "home"])?;
    let read = ["--context", "jo@home", "publication", "public", address];
    let release = ["publication", "release", exact, "--expected", "0"];
    denied(root, &read)?;
    denied(root, &release)?;
    let disclosure = tn(root, &["publication", "disclose", address])?;
    tn(
        root,
        &[
            "publication",
            "disclose",
            address,
            "--approve",
            disclosure["approve"].as_str().unwrap(),
        ],
    )?;
    denied(root, &read)?;
    let first = tn(root, &release)?;
    assert_eq!(first["sequence"], 1);
    assert_eq!(first["decision"], "release");
    assert_eq!(tn(root, &release)?, first);
    assert_eq!(tn(root, &read)?["exact"], exact);
    tn(
        root,
        &[
            "--context",
            "jo@home",
            "private",
            "create",
            "reading",
            "--cache",
        ],
    )?;
    let follow = tn(
        root,
        &[
            "--context",
            "jo@home",
            "publication",
            "follow",
            "reading",
            address,
            "--offline",
        ],
    )?;
    tn(
        root,
        &["--context", "jo@home", "private", "sync", "reading"],
    )?;
    let refresh = [
        "--context",
        "jo@home",
        "publication",
        "refresh",
        "reading",
        follow["item"].as_str().unwrap(),
        "--public",
    ];
    assert_eq!(tn(root, &refresh)?["exact"], exact);
    assert_eq!(tn(root, &refresh)?["changed"], false);
    tn(
        root,
        &["--context", "jo@home", "publication", "save", exact],
    )?;
    tn(
        root,
        &[
            "--context",
            "jo@home",
            "publication",
            "review",
            exact,
            "First edition",
            "--public",
        ],
    )?;
    denied(
        root,
        &["--context", "jo@home", "publication", "open", address],
    )?;
    denied(
        root,
        &[
            "--context",
            "jo@home",
            "publication",
            "suspend",
            address,
            "--expected",
            "1",
        ],
    )?;
    let suspend = ["publication", "suspend", address, "--expected", "1"];
    let second = tn(root, &suspend)?;
    assert_eq!(second["sequence"], 2);
    assert_eq!(second["decision"], "suspension");
    assert_eq!(tn(root, &read)?["withdrawn"], true);
    assert_eq!(tn(root, &refresh)?["withdrawn"], true);
    tn(
        root,
        &[
            "--context",
            "jo@home",
            "publication",
            "offline",
            exact,
            "--extract",
            "saved.json",
        ],
    )?;
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(root.join("saved.json"))?)?;
    assert_eq!(saved, preview["document"]);
    assert_eq!(tn(root, &release)?, first);
    assert_eq!(tn(root, &read)?["withdrawn"], true);
    tn(root, &["publication", "release", exact, "--expected", "2"])?;
    assert_eq!(tn(root, &suspend)?, second);
    assert_eq!(tn(root, &read)?["exact"], exact);
    let restored = tn(root, &refresh)?;
    assert_eq!(restored["withdrawn"], false);
    assert_eq!(restored["changed"], false);
    Ok(())
}

#[then("a stranger opens the grower's home and a saved video through a warm mirror")]
fn mirrored(w: &mut World) -> Result<()> {
    use super::{personal_network::launch, record_directory::service};
    use trust_network::{
        Address, Authority, Id, Wallet, archive, cas, local_operator as operator,
        public::{Evidence, History, Release, Reliance, Scope, edition},
        publications::{Document, home},
        resources::{Content, Definition, Link, Payload, Record, address::ResourceAddress},
    };
    let root = &w.temp.0;
    let mut node = launch(root, &"yes\n".repeat(60))?;
    let network: Authority = store::load(&root.join("client/networks/home"))?;
    let (directory, mirror) = service(root, "mirror", "directory", &[])?;
    let (stock, supplier) = service(root, "stock", "archive", &[])?;
    let publisher = Wallet::new()?;
    let reader = Wallet::new()?;
    for actor in [&reader, &publisher] {
        operator::enroll(&network, actor)?;
        for provider in [mirror, supplier] {
            operator::permit(
                &network,
                trust_network::Id::new()?,
                actor.id(),
                provider.id,
                true,
            )?;
        }
    }
    let start = home(network.issuer.id, publisher.id());
    let c = start.link.item().collection;
    operator::assign(&network, &publisher, c)?;
    let mut route = network
        .open_collection(&publisher, c)
        .context("network.open_collection")?;
    let assignment = route.resolution().body.assignment.clone().unwrap();
    operator::permit(
        &network,
        trust_network::Id::new()?,
        mirror.id,
        assignment.locator.ids.id,
        true,
    )?;
    let video = c.item(Address::of(b"water"));
    let media = "garden/video/1";
    let link = Link::Address {
        item: video,
        schema: media.into(),
    };
    let revision = route.revision();
    let mut ids = route.client();
    ids.define(Definition {
        collection: c,
        schemas: vec![SCHEMA.into(), media.into()],
        metadata: Default::default(),
    })?;
    let bytes = b"Watch the ditch at 2:35".repeat(900);
    let mut objects = std::collections::BTreeMap::new();
    let (share, _) = cas::merkle::pack(
        bytes.as_slice(),
        bytes.len() as u64,
        cas::Mode::Small,
        |h, b| {
            objects.insert(h, b.to_vec());
            Ok(())
        },
    )?;
    let record = publisher.sign(Record {
        item: video,
        schema: media.into(),
        revision: 1,
        content: Content::MerkleV1 {
            payload: Payload::of(&bytes),
            root: share.root,
            previous: None,
        },
    })?;
    let pin = ids
        .submit_data(revision, record.clone(), bytes.as_slice())
        .context("ids.submit_data")?;
    let mut seed = archive::open(&network, &publisher, supplier)?;
    seed.deposit(Id::new()?, &objects, u64::MAX)?;
    let mut independent = archive::open(&network, &reader, supplier)?;
    let mut preflight = trust_network::data::Edition::open(
        &pin,
        &record,
        publisher.credential(),
        &serde_json::to_vec(&share)?,
    )?;
    preflight
        .copy(|hash| independent.buy(hash), std::io::sink())
        .context("preflight.copy")?;
    assert!(preflight.verified());
    let address = ResourceAddress {
        network: start.network,
        link: link.clone(),
    };
    let selection = |name: &str, schema: &str| ResourceAddress {
        network: start.network,
        link: Link::Address {
            item: c.item(Address::of(name.as_bytes())),
            schema: schema.into(),
        },
    };
    let journal = selection("journal", SCHEMA);
    let notebook = selection("notebook", SCHEMA);
    let unlisted = selection("unlisted", SCHEMA);
    let app = selection("player", "garden/player/1").to_string();
    let mut submit = |uri: &ResourceAddress, value| -> Result<_> {
        let document: Document = serde_json::from_value(value)?;
        let draft = document.prepare(network.issuer.id, uri.link.item(), 0)?;
        ids.submit(revision, publisher.sign(draft.record)?)
    };
    submit(
        &notebook,
        json!({"title":"Private draft","form":"set","entries":[]}),
    )?;
    let notes = submit(
        &journal,
        json!({"title":"Field notes","form":"feed","entries":[
            {"id":"ditch","references":[{"name":"watch","address":address.to_string()}]},
            {"id":"lab","summary":"Members only","references":[{"name":"notes","address":notebook.to_string()}]}
        ]}),
    )?;
    let direct = submit(
        &unlisted,
        json!({"title":"Tools","form":"ordered_list","entries":[
            {"id":"one","title":"Useful for field work","references":[{"name":"software","address":app}]},
            {"id":"two","title":"Hard to use in direct sun","references":[{"name":"software","address":app}]}
        ]}),
    )?;
    let head = submit(
        &start,
        json!({"title":"Home","form":"single","entries":[
            {"id":"garden","references":[{"name":"read","address":journal.to_string()}]}
        ]}),
    )?;
    // Stage one full frame, then lose the source before the final frame.
    let mut interrupted: Document =
        serde_json::from_value(json!({"title":"Home","form":"set","entries":[]}))?;
    let frame = trust_network::resources::FRAME_BYTES;
    interrupted.description = "x".repeat(frame + 1);
    let draft = interrupted.prepare(network.issuer.id, start.link.item(), 1)?;
    assert!(
        ids.submit_data(
            revision,
            publisher.sign(draft.record)?,
            &draft.stream.unwrap()[..frame]
        )
        .is_err()
    );
    assert_eq!(ids.read(start.link.item(), SCHEMA)?.record.body.revision, 1);
    network
        .disclose_placement(&publisher, assignment.clone())
        .context("network.disclose_placement")?;
    network
        .change_release(
            &publisher,
            &link,
            0,
            Some(Release {
                pin: pin.clone(),
                material: Some(share),
            }),
        )
        .context("release video")?;
    assert!(network.public_copy(&reader, &link)?.accepted.is_some());
    assert!(network.public_copy(&reader, &start.link).is_err());
    for (uri, pin) in [(&journal, notes), (&unlisted, direct), (&start, head)] {
        network.change_release(
            &publisher,
            &uri.link,
            0,
            Some(Release {
                pin,
                material: None,
            }),
        )?;
    }
    assert!(network.public_copy(&reader, &notebook.link).is_err());
    let tools = network
        .public_copy(&reader, &unlisted.link)?
        .accepted
        .unwrap();
    let (_, descriptions) = Document::open(
        network.issuer.id,
        &unlisted.link,
        tools.resolution.body.credential,
        &tools.record,
        |_| unreachable!(),
    )?;
    assert_eq!(
        descriptions.entries[0].references,
        descriptions.entries[1].references
    );
    assert_ne!(descriptions.entries[0].title, descriptions.entries[1].title);
    assert!(network.open_collection(&reader, c).is_err());
    fs::write(root.join("outside.json"), serde_json::to_vec(&reader)?)?;
    let outside = std::process::Command::new(super::record_directory::consumer()?)
        .current_dir(root)
        .args([
            "client/operator/network/attachment.json",
            "--public-home",
            "outside.json",
            &publisher.id().to_string(),
            &mirror.id.to_string(),
        ])
        .output()?;
    anyhow::ensure!(
        outside.status.success(),
        "outside public reader failed: {}",
        String::from_utf8_lossy(&outside.stderr)
    );
    assert_eq!(outside.stdout, b"Field notes 2\n");
    let mut client = network
        .directory(&reader, mirror)
        .context("network.directory")?;
    let mut history = History::default();
    let scope = Scope::Edition(start.link.item(), SCHEMA.into());
    let Evidence::Edition(home_proof) = client
        .discover(scope.clone(), 180, &mut history)
        .context("client.discover")?
    else {
        unreachable!()
    };
    let accepted = home_proof.accepted.as_ref().unwrap();
    let (_, read) = Document::open(
        network.issuer.id,
        &start.link,
        accepted.resolution.body.credential,
        &accepted.record,
        |_| unreachable!(),
    )?;
    let found: ResourceAddress = read.entries[0].references[0].address.parse()?;
    assert_eq!(found, journal);
    assert_eq!(read.entries.len(), 1);
    let journal_scope = Scope::Edition(found.link.item(), SCHEMA.into());
    let Evidence::Edition(journal_proof) =
        client.discover(journal_scope.clone(), 180, &mut history)?
    else {
        unreachable!()
    };
    let mut follow =
        trust_network::publications::Follow::new(network.issuer.id, &found.to_string())?;
    let notes = follow
        .refresh_public(
            network.issuer,
            &journal_proof,
            journal_proof.observation.body.observed,
            180,
            |_| unreachable!(),
        )?
        .unwrap();
    assert_eq!(notes.new_entries, ["ditch", "lab"]);
    let found: ResourceAddress = notes.document.entries[0].references[0].address.parse()?;
    assert_eq!(found, address);
    let movie = Scope::Edition(found.link.item(), media.into());
    let Evidence::Edition(saved) = client
        .discover(movie.clone(), 180, &mut history)
        .context("client.discover")?
    else {
        unreachable!()
    };
    let mut copy = vec![];
    let mut cache = std::collections::BTreeMap::new();
    edition(network.issuer, &pin, &saved)?.copy(
        |hash| {
            let block = independent.buy(hash).context("independent.buy")?;
            cache.insert(hash, block.clone());
            Ok(block)
        },
        &mut copy,
    )?;
    assert_eq!(copy, bytes);
    // Change one supplier at a time. A new Directory has no knowledge of
    // the reader's checkpoint. A different Archive serves the same root.
    let (other, second) = service(root, "alternative", "directory", &[])?;
    operator::permit(
        &network,
        trust_network::Id::new()?,
        reader.id(),
        second.id,
        true,
    )?;
    operator::permit(
        &network,
        trust_network::Id::new()?,
        second.id,
        assignment.locator.ids.id,
        true,
    )?;
    let mut alternate = network.directory(&reader, second)?;
    let Evidence::Edition(other_journal) = alternate.discover(journal_scope, 180, &mut history)?
    else {
        unreachable!()
    };
    assert!(
        follow
            .refresh_public(
                network.issuer,
                &other_journal,
                other_journal.observation.body.observed,
                180,
                |_| unreachable!()
            )?
            .is_none()
    );
    alternate.discover(scope.clone(), 180, &mut history)?;
    let Evidence::Credential(recognition) =
        alternate.discover(Scope::Credential(publisher.id()), 180, &mut history)?
    else {
        unreachable!()
    };
    assert_eq!(recognition.body.credential, publisher.credential());
    let (new_stock, new_supplier) = service(root, "second-stock", "archive", &[])?;
    for actor in [&reader, &publisher] {
        operator::permit(
            &network,
            trust_network::Id::new()?,
            actor.id(),
            new_supplier.id,
            true,
        )?;
    }
    archive::open(&network, &publisher, new_supplier)?.deposit(Id::new()?, &objects, u64::MAX)?;
    drop(stock);
    let mut playback = archive::open(&network, &reader, new_supplier)?;
    let mut replay = vec![];
    edition(network.issuer, &pin, &saved)?.copy(|hash| playback.buy(hash), &mut replay)?;
    assert_eq!(replay, bytes);
    drop(new_stock);
    let replacement = Wallet::for_id(publisher.id())?;
    network
        .rotate(&publisher, &replacement)
        .context("network.rotate")?;
    let after = network
        .public_copy(&reader, &link)
        .context("network.public_copy")?;
    assert_eq!(after.route.body.credential, replacement.credential());
    let mut forged = after.clone();
    forged.accepted.as_mut().unwrap().record = publisher.sign(Record {
        revision: 2,
        ..record.body.clone()
    })?;
    assert!(
        forged
            .verify(
                network.issuer,
                &Link::Revision(pin.clone()),
                Reliance::Historical
            )
            .is_err()
    );
    let mut push = network
        .directory(&replacement, mirror)
        .context("network.directory")?;
    let suspension = network
        .change_release(&replacement, &start.link, 1, None)
        .context("network.change_release")?;
    let withdrawn = Evidence::Edition(Box::new(suspension));
    assert_eq!(
        push.seed(withdrawn.clone()).context("push.seed")?,
        push.seed(withdrawn.clone()).context("push.seed")?
    );
    assert_eq!(
        client
            .discover(scope.clone(), 180, &mut history)
            .context("client.discover")?,
        withdrawn
    );
    // One peer saw the withdrawal, the other still holds a live release.
    // The relay has no circuit permission for the origin IDS.
    let (relay, third) = service(root, "relay", "directory", &[mirror.id, second.id])?;
    for id in [mirror.id, second.id] {
        operator::permit(&network, trust_network::Id::new()?, third.id, id, true)?;
    }
    operator::permit(
        &network,
        trust_network::Id::new()?,
        reader.id(),
        third.id,
        true,
    )?;
    let mut relay_client = network.directory(&reader, third)?;
    assert_eq!(
        relay_client.discover(scope.clone(), 180, &mut History::default())?,
        withdrawn
    );
    drop((relay, other));
    let mut resumed: History = serde_json::from_slice(&serde_json::to_vec(&history)?)?;
    assert!(
        resumed
            .accept(
                network.issuer,
                &scope,
                &Evidence::Edition(home_proof.clone()),
                home_proof.observation.body.observed,
                180
            )
            .is_err()
    );
    push.seed(Evidence::Edition(Box::new(after.clone())))
        .context("push.seed")?;
    tn(root, &["stop"])?;
    assert!(node.0.wait()?.success());
    assert_eq!(
        client
            .discover(movie, 180, &mut resumed)
            .context("client.discover")?,
        Evidence::Edition(Box::new(after))
    );
    assert!(network.public_copy(&reader, &link).is_err());
    drop(directory);
    let mut local = edition(network.issuer, &pin, &saved)?;
    assert!(
        local
            .copy(|_| anyhow::bail!("missing content"), std::io::sink())
            .is_err()
    );
    local
        .copy(|h| Ok(cache[&h].clone()), std::io::sink())
        .context("local.copy")?;
    assert!(local.verified());
    Ok(())
}

#[then("Jo keeps the original review and sees one correction after the publication moves")]
fn move_publication(w: &mut World) -> Result<()> {
    use super::resource_operators::{FIRST, SECOND};
    use trust_network::{
        Address, Wallet,
        public::{Evidence, History, Release, Reliance, Scope},
        publications::{Document, Follow, Reading, Review, group, home},
        resolution::Registration,
        resources::{Content, Link, Record, address::ResourceAddress},
    };
    let ops = w.operators.as_ref().unwrap();
    let net = &ops.authority;
    let owner = &ops.mira;
    let reader = &ops.jo;
    let network = net.issuer.id;
    let maria = Wallet::new()?;
    let uri = home(network, owner.id());
    let c = uri.link.item().collection;
    let schema = "garden/recording/1";
    let item = c.item(Address::of(b"recording"));
    let work = Link::Address {
        item,
        schema: schema.into(),
    };
    let address = ResourceAddress {
        network: Some(network),
        link: work.clone(),
    }
    .to_string();
    let cut = |revision| {
        owner.sign(Record {
            item,
            schema: schema.into(),
            revision,
            content: Content::Value(vec![revision as u8]),
        })
    };
    ops.define(owner, c, vec![SCHEMA.into(), schema.into()], FIRST)?;
    let mut route = net.open_collection(owner, c)?;
    net.disclose_placement(owner, route.resolution().body.assignment.clone().unwrap())?;
    let mut first = route.client();
    let original = first.submit(1, cut(1)?)?;
    let release = |pin| {
        Some(Release {
            pin,
            material: None,
        })
    };
    net.change_release(owner, &work, 0, release(original.clone()))?;
    let saved = net.public_copy(reader, &work)?;
    assert!(net.public_copy(reader, &uri.link).is_err());
    let review = Review {
        network,
        edition: original.clone(),
        text: "The ditch at 2:35".into(),
    }
    .sign(&maria)?;
    let mut doc: Document = serde_json::from_value(
        json!({"title":"Field notes","form":"feed","entries":[{"id":"first","references":[{"name":"watch","address":address}]}]}),
    )?;
    let publish = |doc: &Document, expected| {
        owner.sign(doc.prepare(network, uri.link.item(), expected)?.record)
    };
    let friday = first.submit(1, publish(&doc, 0)?)?;
    net.change_release(owner, &uri.link, 0, release(friday.clone()))?;
    let mut follow = Follow::new(network, &uri.to_string())?;
    let mut history = History::default();
    let refresh = |reader_state: &mut Follow, marks: &mut History| -> Result<_> {
        let proof = net.public_copy(reader, &uri.link)?;
        let observed = proof.observation.body.observed;
        let evidence = Evidence::Edition(Box::new(proof.clone()));
        marks.accept(
            net.issuer,
            &Scope::Edition(uri.link.item(), SCHEMA.into()),
            &evidence,
            observed,
            60,
        )?;
        let accepted = proof.accepted.unwrap();
        reader_state.refresh(
            network,
            accepted.resolution.body.credential,
            &accepted.record,
            |_| unreachable!(),
        )
    };
    let direct = refresh(&mut follow, &mut history)?.unwrap();
    assert_eq!(direct.new_entries, ["first"]);
    // A second editor can carry María's signed note without her private key.
    let curate = |curator: &Wallet| -> Result<_> {
        ops.directory.register(
            &ops.network,
            curator.sign(Registration {
                network,
                recovery: ops.network.credential(),
            })?,
            ops.locator(FIRST),
        )?;
        let ncs = circuit::Ncs::at(&ops.root.join("network/providers"), net.issuer);
        for destination in [network, ops.locator(FIRST).ids.id] {
            ncs.permit(
                &ops.network,
                trust_network::Id::new()?,
                curator.id(),
                destination,
                true,
            )?;
        }
        let page = home(network, curator.id());
        let collection = page.link.item().collection;
        ops.define(curator, collection, vec![SCHEMA.into()], FIRST)?;
        let mut catalog = net.open_collection(curator, collection)?;
        net.disclose_placement(
            curator,
            catalog.resolution().body.assignment.clone().unwrap(),
        )?;
        let mut choices = doc.clone();
        choices.title = "Recommended".into();
        choices.entries[0].references[0].review = Some(review.clone());
        let signed = curator.sign(choices.prepare(network, page.link.item(), 0)?.record)?;
        let edition = catalog.client().submit(1, signed)?;
        net.change_release(curator, &page.link, 0, release(edition))?;
        let mut subscription = Follow::new(network, &page.to_string())?;
        let record = net.public_copy(reader, &page.link)?.accepted.unwrap();
        let selection = subscription
            .refresh(
                network,
                record.resolution.body.credential,
                &record.record,
                |_| unreachable!(),
            )?
            .unwrap();
        Ok((page, selection))
    };
    let (page, recommended) = curate(&maria)?;
    let mut reading = Reading::default();
    reading
        .notes
        .push((original.clone(), "Find this ditch".into()));
    reading.pins.push(original.clone());
    let combine = |sources: Vec<&trust_network::publications::Selection>| {
        group(
            network,
            sources,
            &reading,
            |link| {
                let earlier = saved.accepted.as_ref().unwrap();
                let record = match link {
                    Link::Revision(exact) if exact == &original => earlier.clone(),
                    _ => net.public_copy(reader, link)?.accepted.unwrap(),
                };
                Ok((record.resolution.body.credential, record.record))
            },
            |id| Ok(net.resolve(id)?.credential),
        )
    };
    let gathered = combine(vec![&direct, &recommended])?;
    assert_eq!(gathered.len(), 1);
    assert_eq!(gathered[0].introductions.len(), 2);
    assert_eq!(gathered[0].reviews.len(), 1);
    net.change_release(&maria, &page.link, 1, None)?;
    assert!(net.public_copy(reader, &page.link)?.accepted.is_none());
    assert_eq!(combine(vec![&direct])?[0].edition, original);
    let (_, syndicated) = curate(&Wallet::new()?)?;
    assert_eq!(
        combine(vec![&direct, &syndicated])?[0].reviews,
        gathered[0].reviews
    );
    let portable = serde_json::to_vec(&(&follow, &history, &reading))?;
    let package = ops.export(HOME, Some(SECOND))?;
    let handoff = ops.stage(HOME, SECOND, &package)?;
    ops.switch(&handoff)?;
    assert!(net.public_copy(reader, &uri.link).is_err());
    let mut moved = net.open_collection(owner, c)?;
    net.disclose_placement(owner, moved.resolution().body.assignment.clone().unwrap())?;
    assert!(
        net.change_release(owner, &uri.link, 0, release(friday))
            .is_err()
    );
    let corrected = moved.client().submit(2, cut(2)?)?;
    net.change_release(owner, &work, 0, release(corrected.clone()))?;
    let current = net.public_copy(reader, &work)?;
    assert_eq!(current.observation.body.release.unwrap().pin, corrected);
    let cuts = combine(vec![&direct, &syndicated])?;
    assert_eq!(cuts.len(), 2);
    assert!(
        cuts.iter()
            .any(|g| g.edition == corrected && g.reviews.is_empty())
    );
    assert!(
        cuts.iter()
            .any(|g| g.edition == original && g.reviews.len() == 1)
    );
    let earlier = Review::verify(&review, net.resolve(maria.id())?.credential, network, &work)?;
    assert_ne!(earlier.edition, corrected);
    saved.verify(
        net.issuer,
        &Link::Revision(earlier.edition),
        Reliance::Historical,
    )?;
    doc.entries.insert(
        0,
        serde_json::from_value(
            json!({"id":"correction","references":[{"name":"watch","address":address}]}),
        )?,
    );
    let saturday = moved.client().submit(2, publish(&doc, 1)?)?;
    net.change_release(owner, &uri.link, 0, release(saturday))?;
    let (mut replacement, mut marks, restored): (Follow, History, Reading) =
        serde_json::from_slice(&portable)?;
    assert_eq!(restored.notes, reading.notes);
    assert_eq!(restored.pins, reading.pins);
    assert_eq!(
        refresh(&mut replacement, &mut marks)?.unwrap().new_entries,
        ["correction"]
    );
    assert!(refresh(&mut replacement, &mut marks)?.is_none());
    Ok(())
}

#[then("she corrects a separate work without silently changing its listed cut")]
fn separate_post(w: &mut World) -> Result<()> {
    use trust_network::{publications::work, resources::address::ResourceAddress};
    let root = &w.temp.0;
    tn(root, &["collection", "create", HOME, "--schema", SCHEMA])?;
    let home = tn(root, &["publication", "home"])?;
    let source: ResourceAddress = home.as_str().unwrap().parse()?;
    let item = work::item(source.link.item(), "venue", "notice")?;
    assert_ne!(source.link.item().collection, item.collection);
    tn(
        root,
        &[
            "collection",
            "create",
            work::COLLECTION,
            "--schema",
            work::POST,
        ],
    )?;
    tn(root, &["collections"])?;
    let address = format!("{}/{}", work::COLLECTION, item.key);
    let write = |text: &str, expected: &str| -> Result<()> {
        fs::write(root.join("notice.txt"), text)?;
        tn(
            root,
            &[
                "put",
                &address,
                "notice.txt",
                "--schema",
                work::POST,
                "--expected",
                expected,
            ],
        )?;
        Ok(())
    };
    write("North door", "0")?;
    let old = tn(root, &["address", &address, "--pin"])?;
    let stable = tn(root, &["address", &address])?;
    let entry = json!({"id":"venue","references":[{"name":"notice","address":old}]});
    let draft = json!({"title":"Friday","form":"feed","entries":[entry]});
    fs::write(root.join("list.json"), draft.to_string())?;
    let edit = [
        "publication",
        "edit",
        "home",
        "list.json",
        "--expected",
        "0",
    ];
    let preview = tn(root, &edit)?;
    let approved = preview["approve"].as_str().unwrap();
    tn(root, &[edit.as_slice(), &["--approve", approved]].concat())?;
    write("Garden entrance", "1")?;
    assert_eq!(
        tn(root, &["get", stable.as_str().unwrap()])?["value"],
        "Garden entrance"
    );
    denied(root, &["get", old.as_str().unwrap()])?;
    assert_eq!(
        tn(root, &["publication", "open", home.as_str().unwrap()])?["document"]["entries"][0],
        entry
    );
    Ok(())
}

#[then("only the club authority can replace the editor's seat at its current revision")]
fn club(w: &mut World) -> Result<()> {
    use super::{binary, personal_network::Node};
    use std::{
        io::{BufRead, BufReader},
        process::{Command, Stdio},
        time::{SystemTime, UNIX_EPOCH},
    };
    let root = &w.temp.0;
    let chair = tn(root, &["whoami"])?["identity"]
        .as_str()
        .unwrap()
        .to_owned();
    tn(root, &["persona", "create", "editor"])?;
    let person = tn(root, &["network", "enroll", "editor", "--network", "home"])?["subject"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut process = Node(
        Command::new(binary("tn-node"))
            .current_dir(root)
            .args([
                "--home",
                "desk",
                "community",
                "--network",
                "client/networks/home",
                "--authority",
                &chair,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let mut line = String::new();
    BufReader::new(process.0.stdout.take().unwrap()).read_line(&mut line)?;
    let ready: serde_json::Value = serde_json::from_str(&line)?;
    assert_eq!(ready["profile"], "community/1");
    let desk = ready["guid"].as_str().unwrap();
    for actor in [chair.as_str(), person.as_str()] {
        tn(root, &["network", "permit", "home", actor, desk])?;
    }
    let through = (SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs() + 3600).to_string();
    let assign = |expected, role| {
        [
            "community",
            "set",
            desk,
            &person,
            "--expected",
            expected,
            role,
            "--through",
            &through,
        ]
    };
    let edit = assign("0", "--editor");
    assert_eq!(tn(root, &edit)?["recovered"], false);
    assert_eq!(tn(root, &edit)?["recovered"], true);
    denied(root, &assign("0", "--reader"))?;
    tn(root, &["persona", "use", "editor", "--network", "home"])?;
    let status = tn(root, &["community", "status", desk])?;
    assert_eq!(status["seat"]["editor"], true);
    assert_eq!(status["seat"]["reader"], false);
    denied(root, &["community", "status", desk, &chair])?;
    denied(root, &assign("1", "--reader"))?;
    tn(root, &["persona", "use", "personal", "--network", "home"])?;
    assert_eq!(tn(root, &assign("1", "--reader"))?["revision"], 2);
    Ok(())
}
