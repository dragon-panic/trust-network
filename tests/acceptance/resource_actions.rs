use super::{World, file_sharing::cli, share_bin};
use anyhow::{Result, ensure};
use audit::{Audit, Observation};
use cucumber::{given, then, when};
use files::{
    photo::{self, Crop, Photo},
    sharing,
};
use lab::Lab;
use serde_json::Value;
use std::{collections::BTreeMap, fs};
use trust_network::{
    Address, Id, Inventory, Signed, Wallet,
    authorization::{Grant, Rights},
    resources::{Collection, Content, Definition, Exact, Item, Record, Target},
};

#[derive(Default)]
pub struct Case {
    receipt: Option<Signed<Inventory>>,
    before: Option<Value>,
    reports: Vec<Signed<Audit>>,
    pub(super) photo: Option<Exact>,
    original: Option<Signed<Record>>,
    refusal: Option<String>,
}

#[given("the same signed inventory is available from a file and Mira's IDS")]
fn filed(w: &mut World) -> Result<()> {
    w.init(true)?;
    fs::write(w.temp.0.join("film"), b"The ferry")?;
    cli(w, &["share", "village", "film", "ticket", "--to", "reader"])?;
    let key = cli(
        w,
        &[
            "prepare-audit",
            "village",
            "ticket",
            "inventory",
            "--bytes",
            "131152",
        ],
    )?;
    let receipt: Signed<Inventory> = store::load(&w.temp.0.join("inventory"))?;
    let lab = w.lab()?;
    receipt.verify(lab.attachment.role("archive")?)?;
    assert_eq!(receipt.reference()?.to_string(), key.trim());
    let item =
        Collection::named(lab.wallet("mira")?.id(), "cas/inventories/1").item(receipt.reference()?);
    let ids = lab.wallet("ids")?;
    lab.session(&lab.wallet("auditor")?, &ids, |c| {
        let stored = runtime::resource_client(lab, &ids, c)?.read(item, "cas/retention/1")?;
        assert_eq!(
            stored.record.body.content,
            Content::Value(serde_json::to_vec(&receipt)?)
        );
        Ok(())
    })?;
    w.actions.receipt = Some(receipt);
    Ok(())
}
#[given("the auditor has an audit allowance and no private ticket")]
fn separate(w: &mut World) -> Result<()> {
    fs::remove_file(w.temp.0.join("ticket"))?;
    let lab = w.lab()?;
    let observer = lab.wallet("auditor")?;
    let host = lab.wallet("archive")?;
    let root = w.actions.receipt.as_ref().unwrap().body.root;
    let client = transfer::archive_client::ArchiveClient {
        network: lab,
        host: &host,
    };
    let error = client
        .read(
            &observer,
            root,
            archive::Purpose::Retrieval,
            sharing::now()?,
            |fetch| fetch(root),
        )
        .unwrap_err();
    assert_eq!(error.to_string(), "no delivery grant");
    w.actions.before = Some(sharing::status(lab)?);
    Ok(())
}
#[when("Mira lists actions for the inventory")]
fn actions(w: &mut World) -> Result<()> {
    let menu = cli(w, &["actions", "cas/retention/1"])?;
    let entry: Value = serde_json::from_str(&menu)?;
    assert_eq!(entry[0], "audit/1");
    assert_eq!(entry[1]["permission"]["Command"], "SampleInventory");
    assert_eq!(entry[1]["produces"][0], "cas/audit-sample/1");
    assert!(cli(w, &["actions", "cas/root/1"])?.is_empty());
    Ok(())
}
#[then("no allowance has been spent")]
fn unchanged(w: &mut World) -> Result<()> {
    assert_eq!(w.actions.before.as_ref(), Some(&sharing::status(w.lab()?)?));
    Ok(())
}
#[when("she runs the audit with each source")]
fn run(w: &mut World) -> Result<()> {
    let key = w.actions.receipt.as_ref().unwrap().reference()?.to_string();
    let deadline = (sharing::now()? + 120).to_string();
    for (option, source) in [("--file", "inventory"), ("--ids", key.as_str())] {
        let json = cli(
            w,
            &[
                "sample",
                "village/attachment.json",
                "village/wallets/auditor.json",
                option,
                source,
                "--count",
                "1",
                "--deadline",
                &deadline,
                "--",
                share_bin(),
                "serve",
                "village",
            ],
        )?;
        w.actions.reports.push(serde_json::from_str(&json)?);
    }
    Ok(())
}
#[then("both reports identify the same inventory")]
fn match_reports(w: &mut World) -> Result<()> {
    let receipt = w.actions.receipt.as_ref().unwrap();
    assert_eq!(w.actions.reports.len(), 2);
    for report in &w.actions.reports {
        report.verify(w.lab()?.attachment.role("auditor")?)?;
        assert_eq!(report.body.inventory, receipt.reference()?);
        assert_eq!(report.body.samples.len(), 1);
        let sample = &report.body.samples[0];
        assert!(receipt.body.blocks.contains(&sample.expected));
        assert_eq!(sample.outcome, Observation::Matched);
        assert_eq!(sample.received, Some(sample.expected));
    }
    Ok(())
}
#[then("only the audit allowance has decreased")]
fn charged(w: &mut World) -> Result<()> {
    let mut expected = w.actions.before.clone().unwrap();
    let bytes: u64 = w
        .actions
        .reports
        .iter()
        .map(|r| r.body.samples[0].bytes)
        .sum();
    assert!(bytes > 0);
    assert_eq!(expected["archive"]["audit_bytes"], 0);
    expected["archive"]["audit_bytes"] = bytes.into();
    assert_eq!(expected, sharing::status(w.lab()?)?);
    Ok(())
}

pub(super) fn photos(lab: &Lab) -> Result<Collection> {
    Ok(Collection::named(
        lab.attachment.role("mira")?.id,
        "photo/library/1",
    ))
}
pub(super) fn recipes(lab: &Lab) -> Result<Collection> {
    Ok(Collection::named(
        lab.attachment.role("mira")?.id,
        "photo/adjustments/1",
    ))
}
pub(super) fn ratings(lab: &Lab) -> Result<Collection> {
    Ok(Collection::named(
        lab.attachment.role("jo")?.id,
        "photo/ratings/1",
    ))
}
pub(super) fn image(lab: &Lab) -> Result<Item> {
    Ok(photos(lab)?.item(Address::of(b"Ferry landing")))
}
fn crop() -> Crop {
    Crop {
        left: 1,
        top: 0,
        width: 2,
        height: 2,
    }
}

fn setup(lab: &Lab, author: &Wallet, collection: Collection, schema: &str) -> Result<()> {
    let ids = lab.wallet("ids")?;
    lab.directory()?.assign(
        &lab.wallet("network")?,
        author.id(),
        collection.collection,
        0,
        directory::Locator {
            ids: ids.credential(),
            access_point: "local".into(),
        },
    )?;
    lab.session(author, &ids, |c| {
        runtime::resource_client(lab, &ids, c)?.define(Definition {
            metadata: Default::default(),
            collection,
            schemas: vec![schema.into()],
        })
    })
}

fn original(w: &mut World, inline: BTreeMap<String, Vec<u8>>) -> Result<()> {
    w.init(true)?;
    let lab = w.lab()?;
    let mira = lab.wallet("mira")?;
    let ids = lab.wallet("ids")?;
    setup(lab, &mira, photos(lab)?, photo::PHOTO)?;
    let photo = Photo {
        width: 3,
        height: 2,
        pixels: vec![0, 50, 100, 150, 200, 250],
        inline,
    };
    let record = photo.sign(&mira, image(lab)?, 1)?;
    let pin = lab.session(&mira, &ids, |c| {
        runtime::resource_client(lab, &ids, c)?.submit(1, record.clone())
    })?;
    w.actions.original = Some(record);
    w.actions.photo = Some(pin);
    Ok(())
}

fn share(lab: &Lab, owner: &Wallet, subject: Id, target: Target) -> Result<()> {
    let ids = lab.wallet("ids")?;
    let grant = owner.sign(Grant {
        issuance: Id::new()?,
        subject,
        service: ids.id(),
        profile: "ids/1".into(),
        scope: target.scope()?,
        rights: Rights::Direct(vec![target.read()]),
        through: u64::MAX,
    })?;
    lab.session(owner, &ids, |c| {
        runtime::resource_client(lab, &ids, c)?.grant(target, grant)?;
        Ok(())
    })
}

#[given("Jo rated the photo address and Mira developed its first revision")]
fn linked(w: &mut World) -> Result<()> {
    original(w, BTreeMap::new())?;
    let lab = w.lab()?;
    let mira = lab.wallet("mira")?;
    let jo = lab.wallet("jo")?;
    let ids = lab.wallet("ids")?;
    setup(lab, &mira, recipes(lab)?, photo::DEVELOPMENT)?;
    setup(lab, &jo, ratings(lab)?, photo::RATING)?;
    share(lab, &mira, jo.id(), Target::Item(image(lab)?))?;
    lab.session(&jo, &ids, |c| {
        let mut client = runtime::resource_client(lab, &ids, c)?;
        let view = photo::open(&mut client, image(lab)?)?;
        assert!(
            view.extensions(&mut client, recipes(lab)?, photo::DEVELOPMENT)
                .is_err()
        );
        let rating = view.rate(&jo, ratings(lab)?.item(Address::of(b"Jo's rating")), 5)?;
        client.submit(1, rating)?;
        Ok(())
    })?;
    share(lab, &jo, mira.id(), Target::Collection(ratings(lab)?))?;
    lab.session(&mira, &ids, |c| {
        let mut client = runtime::resource_client(lab, &ids, c)?;
        let view = photo::open(&mut client, image(lab)?)?;
        let target = Target::links(recipes(lab)?, image(lab)?, photo::DEVELOPMENT);
        let cursor = client.snapshot(target)?.cursor;
        let other = Target::links(
            recipes(lab)?,
            photos(lab)?.item(Address::of(b"elsewhere")),
            photo::DEVELOPMENT,
        );
        let hidden = client.snapshot(other)?.cursor;
        let recipe = view.recipe(
            &mira,
            recipes(lab)?.item(Address::of(b"Sunday crop")),
            &crop(),
        )?;
        client.submit(1, recipe)?;
        assert_eq!(client.poll(target, cursor)?.notices.len(), 1);
        assert_eq!(client.poll(other, hidden)?.cursor, hidden);
        assert_eq!(
            view.extensions(&mut client, recipes(lab)?, photo::DEVELOPMENT)?
                .len(),
            1
        );
        Ok(())
    })
}
#[when("Mira publishes a second revision")]
fn replace(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let mira = lab.wallet("mira")?;
    let ids = lab.wallet("ids")?;
    let pin = lab.session(&mira, &ids, |c| {
        let mut client = runtime::resource_client(lab, &ids, c)?;
        let view = photo::open(&mut client, image(lab)?)?;
        client.submit(1, view.crop(&mira, &crop())?)
    })?;
    assert_eq!(pin.revision, 2);
    w.actions.photo = Some(pin);
    Ok(())
}
#[then("a basic viewer can display it without extensions")]
fn display(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let ids = lab.wallet("ids")?;
    lab.session(&lab.wallet("jo")?, &ids, |c| {
        let view = photo::open(&mut runtime::resource_client(lab, &ids, c)?, image(lab)?)?;
        assert_eq!(view.photo.pixels, [50, 100, 200, 250]);
        assert_eq!(Some(&view.pin), w.actions.photo.as_ref());
        Ok(())
    })
}
#[then("an authorized editor finds Jo's rating and starts without the old recipe")]
fn find(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let ids = lab.wallet("ids")?;
    lab.session(&lab.wallet("mira")?, &ids, |c| {
        let mut client = runtime::resource_client(lab, &ids, c)?;
        let view = photo::open(&mut client, image(lab)?)?;
        let found = view.extensions(&mut client, ratings(lab)?, photo::RATING)?;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].record.issuer, lab.attachment.role("jo")?);
        assert_eq!(found[0].record.body.content.json()?, 5);
        assert!(
            view.extensions(&mut client, recipes(lab)?, photo::DEVELOPMENT)?
                .is_empty()
        );
        let menu = trust_network::profiles::actions(&[photo::PHOTO]).collect::<Vec<_>>();
        assert_eq!(menu.len(), 1);
        assert!(menu[0].1.optional.iter().any(|s| s == photo::DEVELOPMENT));
        Ok(())
    })
}
#[given("a photo has a signed inline extension the editor cannot preserve")]
fn unfamiliar(w: &mut World) -> Result<()> {
    original(
        w,
        BTreeMap::from([("photography/mask/1".into(), vec![1, 0, 1, 0, 1, 0])]),
    )
}
#[when("the editor tries to save a crop in the base record")]
fn edit(w: &mut World) -> Result<()> {
    let lab = w.lab()?;
    let mira = lab.wallet("mira")?;
    let ids = lab.wallet("ids")?;
    let result = lab.session(&mira, &ids, |c| {
        let mut client = runtime::resource_client(lab, &ids, c)?;
        let view = photo::open(&mut client, image(lab)?)?;
        client.submit(1, view.crop(&mira, &crop())?)
    });
    w.actions.refusal = Some(result.unwrap_err().to_string());
    Ok(())
}
#[then("it declines the edit and the signed record stays unchanged")]
fn declined(w: &mut World) -> Result<()> {
    ensure!(
        w.actions.refusal.as_deref() == Some("cannot preserve inline extension"),
        "wrong crop refusal"
    );
    let lab = w.lab()?;
    let ids = lab.wallet("ids")?;
    lab.session(&lab.wallet("mira")?, &ids, |c| {
        let current = runtime::resource_client(lab, &ids, c)?.read(image(lab)?, photo::PHOTO)?;
        assert_eq!(Some(&current.record), w.actions.original.as_ref());
        Ok(())
    })
}
