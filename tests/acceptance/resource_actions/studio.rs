//! Use the same host for the scripted contract test and the restricted
//! component experiment. Only the origin of the proposed rectangle differs.
use crate::{
    World, binary,
    resource_operators::{FIRST, Operators},
    tn::tn,
};
use anyhow::{Result, ensure};
use cucumber::then;
use serde_json::json;
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};
use tn_app::{
    kit::{self, Project, Rectangle, Selection},
    studio::{DEFINITION, Handler, PHOTO, Photo, RECIPE, Save, Studio},
};
use trust_network::{
    Address, Id, Wallet,
    authorization::{Grant, Rights},
    directory::TrackerHint,
    profiles,
    resources::{Collection, Content, Item, Record, Target},
};

fn write_original(ops: &Operators, item: Item, revision: u64) -> Result<()> {
    let mut route = ops.authority.open_collection(&ops.jo, item.collection)?;
    let assignment = route.revision();
    let mut pixels = kit::private_fixture()
        .as_chunks::<128>()
        .0
        .iter()
        .step_by(2)
        .flat_map(|row| row.iter().step_by(2))
        .copied()
        .collect::<Vec<_>>();
    pixels[0] = revision as u8;
    let photo = Photo {
        width: 64,
        height: 48,
        pixels,
        inline: [("private/location/1".into(), b"secret".to_vec())].into(),
    };
    route.client().submit(
        assignment,
        ops.jo.sign(Record {
            item,
            schema: PHOTO.into(),
            revision,
            content: Content::Value(serde_json::to_vec(&photo)?),
        })?,
    )?;
    Ok(())
}

fn install(ops: &Operators, name: &str, project: Project, version: &str) -> Result<Handler> {
    let developer = Wallet::new()?;
    let item = Collection::named(developer.id(), "applications").item(Address::of(name.as_bytes()));
    let r = project.build(
        &developer,
        item,
        version,
        None,
        TrackerHint {
            primary: Id::new()?,
            busy: None,
        },
    )?;
    let home = ops.root.join(name);
    fs::create_dir(&home)?;
    store::save(&home.join("publisher"), &developer.credential())?;
    fs::write(home.join("release"), &r.file)?;
    let mut child = Command::new(binary("tn-app"))
        .current_dir(&home)
        .env_clear()
        .args(["--photo", "install", "publisher", "release", "installed"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()?;
    child.stdin.take().unwrap().write_all(b"yes\n")?;
    ensure!(child.wait()?.success(), "installation failed");
    let pkg = kit::inspect(&r.file, developer.credential())?;
    let approval = store::load(&home.join("installed/approval"))?;
    assert!(Handler::find(&pkg, &approval, &[RECIPE]).is_none());
    Handler::find(&pkg, &approval, &[PHOTO]).ok_or_else(|| anyhow::anyhow!("missing photo handler"))
}

fn develop(
    ops: &Operators,
    name: &str,
    input: Selection,
    expected: Rectangle,
) -> Result<Rectangle> {
    if std::env::var("TN_PHOTO_TRIAL").as_deref() != Ok("1") {
        return Ok(expected);
    }
    let mut child = Command::new(binary("tn-app"))
        .current_dir(ops.root.join(name))
        .env_clear()
        .args(["--photo", "develop", "publisher", "installed"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(&input)?)?;
    let out = child.wait_with_output()?;
    ensure!(out.status.success(), "worker declined");
    let text = String::from_utf8(out.stdout)?;
    let crop: Rectangle = serde_json::from_str(text.lines().last().unwrap())?;
    assert_eq!(crop, expected);
    Ok(crop)
}

#[then("Jo changes handlers and grants the composer only a flattened rendition")]
fn studio(w: &mut World) -> Result<()> {
    let ops = Operators::new(&w.temp.0)?;
    let (owner, a) = (&ops.jo, &ops.authority);
    let collection = Collection::named(owner.id(), "private-images");
    ops.define(owner, collection, vec![PHOTO.into(), RECIPE.into()], FIRST)?;
    let [source, first, second, flat, unused] =
        ["original", "manual", "square", "rendition", "cancelled"]
            .map(|key| collection.item(Address::of(key.as_bytes())));
    write_original(&ops, source, 1)?;
    let mut host = Studio::default();
    let menu = tn(&ops.root, &["actions", "--schema", PHOTO])?;
    assert_eq!(menu[0]["definition"], DEFINITION);
    assert_eq!(menu[0]["operation"]["permission"]["Command"], "Develop");
    assert!(!menu.to_string().contains(&owner.id().to_string()));
    let manual = install(&ops, "crop", Project::sample()?, "1.4")?;
    let square = install(&ops, "square", Project::square()?, "1.0")?;
    assert!(host.reads.is_empty() && host.writes.is_empty());
    host.launch(owner.id(), manual, true);
    assert!(host.select(a, owner, source, None, false).is_err());
    assert!(host.reads.is_empty());
    let h = host.select(a, owner, source, None, true)?;
    let rect = Rectangle {
        left: 3,
        top: 2,
        width: 43,
        height: 30,
    };
    assert!(
        host.propose(
            h,
            Rectangle {
                left: u32::MAX,
                ..rect
            }
        )
        .is_err()
    );
    let proposed = develop(&ops, "crop", host.input(h, Some(rect))?, rect)?;
    host.propose(h, proposed)?;
    let preview = host.preview(h)?;
    let original = host.save(a, owner, h, first, Save::Recipe, true)?;
    assert!(host.preview(h).is_err());
    let prior = host.select(a, owner, source, Some(&original), true)?;
    host.launch(owner.id(), square, false);
    assert!(host.input(prior, None).is_err());
    fs::remove_dir_all(ops.root.join("crop"))?;
    assert_eq!(host.preference(owner.id(), &[square]), None);
    let h = host.select(a, owner, source, Some(&original), true)?;
    assert_eq!(host.preview(h)?, preview);
    let input = host.input(h, None)?;
    assert_eq!(input.prior, Some(rect));
    let centered = Rectangle {
        left: 8,
        top: 0,
        width: 48,
        height: 48,
    };
    host.propose(h, develop(&ops, "square", input, centered)?)?;
    let changed = host.preview(h)?;
    assert_ne!(changed, preview);
    let revised = host.save(a, owner, h, second, Save::Recipe, true)?;
    for (pin, expected) in [(&original, &preview), (&revised, &changed)] {
        let h = host.select(a, owner, source, Some(pin), true)?;
        assert_eq!(host.preview(h)?, *expected);
        host.cancel();
        assert!(host.input(h, None).is_err());
    }
    let h = host.select(a, owner, source, Some(&original), true)?;
    assert!(
        host.save(a, owner, h, unused, Save::Rendition, false)
            .is_err()
    );
    assert_eq!(host.writes.len(), 2);
    let h = host.select(a, owner, source, Some(&revised), true)?;
    host.launch(ops.mira.id(), square, false);
    assert!(host.preview(h).is_err());
    assert!(host.select(a, owner, source, None, true).is_err());
    host.launch(owner.id(), square, true);
    let chosen = host.select(a, owner, source, Some(&revised), true)?;
    host.close();
    assert!(host.preview(chosen).is_err());
    let preferred = host.preference(owner.id(), &[square]).unwrap();
    host.launch(owner.id(), preferred, false);
    assert!(host.preview(chosen).is_err());
    let h = host.select(a, owner, source, Some(&revised), true)?;
    let rendition = host.save(a, owner, h, flat, Save::Rendition, true)?;

    // A distinct reader identity represents the composer. It gets one IDS
    // read grant and no editor session or copy of the private source.
    let composer = &ops.mira;
    ops.directory
        .permit_lookup(&ops.network, collection, composer.id(), true)?;
    let mut reader = a.open_collection(composer, collection)?;
    assert!(reader.client().read(flat, PHOTO).is_err());
    let target = Target::Item(flat);
    let grant = owner.sign(Grant {
        issuance: Id::new()?,
        subject: composer.id(),
        service: ops.locator(FIRST).ids.id,
        profile: profiles::IDS.into(),
        scope: target.scope()?,
        rights: Rights::Direct(vec![target.read()]),
        through: u64::MAX,
    })?;
    a.open_collection(owner, collection)?
        .client()
        .grant(target, grant)?;
    for (item, schema) in [(source, PHOTO), (first, RECIPE), (second, RECIPE)] {
        assert!(reader.client().read(item, schema).is_err());
    }
    let received = reader.client().read(flat, PHOTO)?;
    rendition.verify(&received.record, owner.credential())?;
    let Content::Value(bytes) = received.record.body.content else {
        anyhow::bail!("linked rendition")
    };
    let pixels: Photo = serde_json::from_slice(&bytes)?;
    assert!(pixels.inline.is_empty() && pixels.width == 48 && pixels.height == 48);
    assert_eq!(
        kit::preview(
            &pixels.pixels,
            48,
            48,
            Rectangle {
                left: 0,
                ..centered
            }
        )?,
        changed
    );

    let h = host.select(a, owner, source, Some(&original), true)?;
    write_original(&ops, source, 2)?;
    assert!(host.save(a, owner, h, unused, Save::Recipe, true).is_err());
    assert!(
        host.select(a, owner, source, Some(&original), true)
            .is_err()
    );
    assert!(
        a.open_collection(owner, collection)?
            .client()
            .read(unused, RECIPE)
            .is_err()
    );
    assert_eq!(host.writes.len(), 3);
    let role = |item: Item| {
        if item == source {
            "source"
        } else if item == first {
            "manual"
        } else if item == second {
            "square"
        } else {
            "rendition"
        }
    };
    println!(
        "{}",
        json!({"worker":std::env::var("TN_PHOTO_TRIAL").is_ok(),"reads":host.reads.iter().copied().map(role).collect::<Vec<_>>(),
       "writes":host.writes.iter().map(|pin|role(pin.item)).collect::<Vec<_>>(),"composer_bytes":bytes.len(),"composer_denials":4})
    );
    Ok(())
}
