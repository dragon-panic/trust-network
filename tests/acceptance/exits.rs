//! Every branch reopens the same stopped operator homes at their original
//! addresses. A control runs the same work without retiring its provider.
mod audience;
mod delivery;
mod support;
use crate::{
    World,
    application_bundles::{self as bundles, Project, Release, catalog},
    archive_trade::start,
    block_market::provision_role,
    resource_operators::{FIRST, Operators, SECOND},
};
use anyhow::{Result, ensure};
use cucumber::then;
use serde::Serialize;
use serde_json::json;
use std::{fs, path::Path, time::Instant};
use tn_app::{
    garden, kit,
    studio::{Handler, PHOTO, Photo, RECIPE, Studio},
};
use trust_network::{
    Address, Id, Signed, Wallet,
    authorization::{Grant, Rights},
    directory::TrackerHint,
    profiles,
    publications::{Entry, Review},
    resources::{Collection, Content, Exact, Item, Link, Record, Target},
};

struct Fixture {
    crop: Release,
    next: Release,
    square: Release,
    source: Item,
    recipe: Exact,
    gardener: Wallet,
    substitute: Wallet,
    provider: delivery::Services,
}

fn submit(ops: &Operators, owner: &Wallet, record: Signed<Record>) -> Result<Exact> {
    let mut route = ops
        .authority
        .open_collection(owner, record.body.item.collection)?;
    let rev = route.revision();
    route.client().submit(rev, record)
}

fn publish(ops: &Operators, r: &Release) -> Result<Exact> {
    let mut route = ops
        .authority
        .open_collection(&ops.mira, r.link.record.body.item.collection)?;
    let rev = route.revision();
    let pin = route
        .client()
        .submit_data(rev, r.link.record.clone(), &r.file[..])?;
    assert_eq!(pin, r.link.pin(ops.mira.credential(), pin.item)?);
    Ok(pin)
}

fn grant(ops: &Operators, item: Item, host: &str) -> Result<()> {
    let target = Target::Item(item);
    let proof = ops.mira.sign(Grant {
        issuance: Id::new()?,
        network: ops.network.credential(),
        subject: ops.jo.id().into(),
        service: ops.locator(host).ids.id,
        profile: profiles::IDS.into(),
        scope: target.scope()?,
        rights: Rights::Direct(vec![target.read(), target.subscribe()]),
        through: u64::MAX,
    })?;
    ops.authority
        .open_collection(&ops.mira, item.collection)?
        .client()
        .grant(target, proof)?;
    Ok(())
}

fn publication(ops: &Operators) -> Result<(Release, Release)> {
    let collection = Collection::named(ops.mira.id(), "applications");
    ops.define(&ops.mira, collection, vec![kit::SCHEMA.into()], FIRST)?;
    let item = collection.item(Address::of(b"crop"));
    let hint = TrackerHint {
        primary: Id::new()?,
        busy: None,
    };
    let project = Project::sample()?;
    let crop = project.build(&ops.mira, item, "1.3", None, hint.clone())?;
    let pin = publish(ops, &crop)?;
    let next = project.build(&ops.mira, item, "1.4", Some(&pin), hint.clone())?;
    ops.directory.permit_lookup(
        &ops.network,
        trust_network::Id::new()?,
        collection,
        ops.jo.id(),
        true,
    )?;
    grant(ops, item, FIRST)?;
    Ok((crop, next))
}

fn directory_item(curator: &Wallet) -> Item {
    Collection::named(curator.id(), "garden").item(Address::of(b"photography"))
}

fn review(network: Id, author: &Wallet, id: &str, pin: &Exact, note: &str) -> Result<Entry> {
    let review = Review {
        network,
        edition: pin.clone(),
        text: note.into(),
    }
    .sign(author)?;
    Ok(catalog::entry(
        network,
        id,
        Link::Revision(pin.clone()),
        note,
        Some(review),
    ))
}

impl Fixture {
    fn create(ops: &Operators) -> Result<Self> {
        let (crop, next) = publication(ops)?;
        let who = ops.mira.credential();
        let item = crop.link.record.body.item;
        let square = Project::square()?.build(
            &ops.mira,
            item.collection.item(Address::of(b"square")),
            "1.0",
            None,
            crop.link.tracker.clone(),
        )?;
        publish(ops, &square)?;
        let pinned = crop.link.pin(who, item)?;
        let photos = Collection::named(ops.jo.id(), "work");
        ops.define(&ops.jo, photos, vec![PHOTO.into(), RECIPE.into()], SECOND)?;
        let source = photos.item(Address::of(b"source"));
        let photo = Photo {
            width: 64,
            height: 48,
            pixels: bundles::private_fixture()[..64 * 48].to_vec(),
            inline: Default::default(),
        };
        let image = submit(
            ops,
            &ops.jo,
            ops.jo.sign(Record {
                item: source,
                revision: 1,
                schema: PHOTO.into(),
                content: Content::Value(serde_json::to_vec(&photo)?),
            })?,
        )?;
        let crop_data = kit::Rectangle {
            left: 4,
            top: 8,
            width: 24,
            height: 30,
        };
        let recipe = submit(
            ops,
            &ops.jo,
            ops.jo.sign(Record {
                item: photos.item(Address::of(b"recipe")),
                revision: 1,
                schema: RECIPE.into(),
                content: Content::Linked {
                    target: Link::Revision(image),
                    value: serde_json::to_vec(&crop_data)?,
                },
            })?,
        )?;
        let gardener = Wallet::new()?;
        let substitute = Wallet::new()?;
        let alternative = square.link.pin(who, square.link.record.body.item)?;
        let network = ops.network.id();
        for curator in [&gardener, &substitute] {
            let mut entries = vec![review(
                network,
                curator,
                "crop",
                &pinned,
                "An editable crop",
            )?];
            if curator.id() == gardener.id() {
                entries.push(review(
                    network,
                    curator,
                    "square",
                    &alternative,
                    "Try automatic framing",
                )?);
            }
            let directory = catalog::publish(network, curator, directory_item(curator), entries)?;
            store::save(&ops.root.join(curator.id().to_string()), &directory)?;
        }
        let local = ops.root.join("reader");
        fs::create_dir(&local)?;
        store::save(&local.join("annotation"), &"Use this on the orchard photo")?;
        store::save(
            &local.join("follow"),
            &Link::Address {
                item,
                schema: kit::SCHEMA.into(),
            },
        )?;
        store::save(&local.join("pin"), &pinned)?;
        store::save(&local.join("edition"), &crop.link)?;
        fs::create_dir(local.join("objects"))?;
        for (h, b) in &crop.objects {
            fs::write(local.join("objects").join(h.to_string()), b)?;
        }
        let checked = bundles::inspect(&crop.file, who)?;
        store::save(
            &local.join("approval"),
            &checked.approve(&checked.signed.body.capabilities)?,
        )?;
        fs::create_dir(local.join("crop-private"))?;
        fs::write(local.join("crop-private/draft"), "private")?;
        support::prepare(ops)?;
        let provider = delivery::prepare(ops, [&crop, &square])?;
        Ok(Self {
            crop,
            next,
            square,
            source,
            recipe,
            gardener,
            substitute,
            provider,
        })
    }
    fn offline(&self, ops: &Operators) -> Result<()> {
        let path = ops.root.join("reader");
        let link: kit::PublicLink = store::load(&path.join("edition"))?;
        let pin: Exact = store::load(&path.join("pin"))?;
        let who = ops.mira.credential();
        assert_eq!(link.pin(who, pin.item)?, pin);
        let bytes = link.recover(who, pin.item, |h| {
            Ok(fs::read(path.join("objects").join(h.to_string()))?)
        })?;
        assert_eq!(bytes, self.crop.file);
        assert!(bundles::inspect(&bytes, who)?.authorized(&store::load(&path.join("approval"))?));
        Ok(())
    }
    fn browse(&self, ops: &Operators, replaced: bool) -> Result<Vec<garden::Path>> {
        let author = if replaced {
            &self.substitute
        } else {
            &self.gardener
        };
        let document = store::load(&ops.root.join(author.id().to_string()))?;
        catalog::browse(
            ops.network.id(),
            author.credential(),
            directory_item(author),
            &document,
            |id| (id == author.id()).then(|| author.credential()),
        )
    }
    fn open_project(&self, ops: &Operators, replaced: bool) -> Result<String> {
        let app = if replaced { &self.square } else { &self.crop };
        let pkg = bundles::inspect(&app.file, ops.mira.credential())?;
        let file = if replaced {
            "square-approval"
        } else {
            "approval"
        };
        let approval = store::load(&ops.root.join("reader").join(file))?;
        let mut host = Studio::default();
        host.launch(
            ops.jo.id(),
            Handler::find(&pkg, &approval, &[PHOTO]).unwrap(),
            false,
        );
        let h = host.select(
            &ops.authority,
            &ops.jo,
            self.source,
            Some(&self.recipe),
            true,
        )?;
        host.preview(h)
    }

    fn audit(&self, ops: &Operators, measure: &Measure) -> Result<Counts> {
        let path = ops.root.join("reader");
        let direct: Link = store::load(&path.join("follow"))?;
        let mut route = ops
            .authority
            .open_collection(&ops.jo, direct.item().collection)?;
        let mut client = route.client();
        client.snapshot(Target::Item(direct.item()))?;
        let reader = client.open_item(direct.item(), direct.schema())?;
        assert!(direct.matches(reader.pin()));
        let paths = self.browse(ops, measure.curator)?;
        assert!(paths[0].check(ops.mira.credential(), &self.crop.link)?.1);
        assert_eq!(
            store::load::<String>(&path.join("annotation"))?,
            "Use this on the orchard photo"
        );
        self.offline(ops)?;
        self.open_project(ops, measure.handler)?;
        let history = ops.export("applications", None)?;
        fs::rename(
            ops.root.join("backup.json"),
            ops.root.join(Id::new()?.to_string()),
        )?;
        for release in [&self.crop, &self.square] {
            assert!(
                history
                    .records
                    .iter()
                    .any(|entry| entry.record == release.link.record)
            );
        }
        let pending = support::audit(ops, measure.payment)?;
        Ok(Counts {
            subscriptions: 2,
            pins: 1,
            recommendations: paths.len(),
            broken: 0,
            inaccessible: 0,
            lost_history: 0,
            obligations: pending,
            stranded: 0,
        })
    }
}

#[derive(Default, Serialize)]
struct Measure {
    decisions: Vec<&'static str>,
    steps: Vec<&'static str>,
    download: usize,
    repeated: usize,
    fee: u64,
    charges: Vec<u64>,
    unavailable_ms: u128,
    interrupted: bool,
    pending_peak: usize,
    #[serde(skip)]
    curator: bool,
    #[serde(skip)]
    handler: bool,
    #[serde(skip)]
    payment: bool,
}
#[derive(Serialize)]
struct Counts {
    subscriptions: usize,
    pins: usize,
    recommendations: usize,
    broken: usize,
    inaccessible: usize,
    lost_history: usize,
    obligations: usize,
    stranded: u64,
}

fn ids(
    ops: &mut Operators,
    f: &Fixture,
    move_it: bool,
    fault: bool,
    m: &mut Measure,
) -> Result<()> {
    let item = f.crop.link.record.body.item;
    let target = Target::Item(item);
    let mut old = ops.authority.open_collection(&ops.jo, item.collection)?;
    let cursor = old.client().snapshot(target)?.cursor;
    let mut fresh = cursor;
    if move_it {
        let start = Instant::now();
        let package = ops.export("applications", Some(SECOND))?;
        m.steps.push("freeze and export");
        m.decisions.push("select replacement");
        ensure!(old.client().poll(target, cursor).is_err());
        if fault {
            let mut incomplete = package.clone();
            incomplete.records.remove(0);
            assert!(ops.stage("applications", SECOND, &incomplete).is_err());
            assert!(publish(ops, &f.next).is_err());
            f.offline(ops)?;
            m.interrupted = true;
            m.steps.push("recover complete cutoff");
            m.download += serde_json::to_vec(&incomplete)?.len();
            m.repeated = m.download;
            assert_eq!(ops.export("applications", Some(SECOND))?, package);
        }
        let ready = ops.stage("applications", SECOND, &package)?;
        m.download += serde_json::to_vec(&package)?.len();
        ops.switch(&ready)?;
        ops.stop(FIRST)?;
        m.steps
            .extend(["verify import", "switch placement", "retire original"]);
        let mut route = ops.authority.open_collection(&ops.jo, item.collection)?;
        assert!(route.client().open_item(item, kit::SCHEMA).is_err());
        grant(ops, item, SECOND)?;
        m.decisions.push("grant read and notices");
        let mut route = ops.authority.open_collection(&ops.jo, item.collection)?;
        fresh = route.client().snapshot(target)?.cursor;
        assert_ne!(fresh, cursor);
        m.unavailable_ms = start.elapsed().as_millis();
    }
    let update = publish(ops, &f.next)?;
    let mut route = ops.authority.open_collection(&ops.jo, item.collection)?;
    let changes = route.client().poll(target, fresh)?;
    assert_eq!(changes.notices.len(), 1);
    assert_eq!(changes.notices[0].revision, update.revision);
    assert!(
        route
            .client()
            .poll(target, changes.cursor)?
            .notices
            .is_empty()
    );
    assert_eq!(route.client().open_item(item, kit::SCHEMA)?.pin(), &update);
    Ok(())
}

fn handler(ops: &Operators, f: &Fixture, move_it: bool, m: &mut Measure) -> Result<()> {
    let expected = f.open_project(ops, false)?;
    if move_it {
        let p = ops.root.join("reader");
        let pkg = bundles::inspect(&f.square.file, ops.mira.credential())?;
        store::save(
            &p.join("square-approval"),
            &pkg.approve(&pkg.signed.body.capabilities)?,
        )?;
        m.decisions.push("approve Square");
        m.steps.push("retire Crop");
        m.download = f.square.file.len();
        fs::rename(p.join("crop-private"), ops.root.join("retired"))?;
        assert!(!p.join("crop-private").exists() && !p.join("square-private").exists());
        m.handler = true;
    }
    m.decisions.push("select source and recipe");
    assert_eq!(expected, f.open_project(ops, m.handler)?);
    Ok(())
}

fn curator(ops: &Operators, f: &Fixture, move_it: bool, m: &mut Measure) -> Result<()> {
    let old = f.browse(ops, false)?;
    if move_it {
        m.decisions.push("subscribe to substitute");
        m.steps.push("retire directory");
        let new = f.browse(ops, true)?;
        assert_eq!(new.len(), 1);
        assert_ne!(
            new[0].review.as_ref().unwrap().reviewer,
            old[0].review.as_ref().unwrap().reviewer
        );
        assert_eq!(new[0].target, old[0].target);
        assert!(!new.iter().any(|p| p.target == old[1].target));
        fs::rename(
            ops.root.join(f.gardener.id().to_string()),
            ops.root.join("retired"),
        )?;
        assert!(f.browse(ops, false).is_err());
        m.download = fs::metadata(ops.root.join(f.substitute.id().to_string()))?.len() as usize;
        m.curator = true;
    }
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let dest = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if !entry.file_name().to_string_lossy().ends_with("-pipe") {
                copy_tree(&entry.path(), &dest)?;
            }
        } else if kind.is_file() {
            fs::copy(entry.path(), dest)?;
        }
    }
    fs::set_permissions(to, fs::metadata(from)?.permissions())?;
    Ok(())
}

#[then("six provider changes and two interrupted handoffs preserve the saved account")]
fn exits(w: &mut World) -> Result<()> {
    let base = &w.temp.0;
    let path = base.join("live");
    let mut ops = Operators::new(&path)?;
    let f = Fixture::create(&ops)?;
    for host in [FIRST, SECOND, "network"] {
        ops.stop(host)?;
    }
    let frozen = base.join("stopped");
    fs::rename(&path, &frozen)?;
    for role in ["ids", "seed", "seller", "handler", "curator", "payment"] {
        for mode in ["control", "replace", "repair"] {
            if mode == "repair" && !matches!(role, "ids" | "payment") {
                continue;
            }
            copy_tree(&frozen, &path)?;
            for host in ["network", FIRST, SECOND] {
                ops.start(host)?;
            }
            let mut m = Measure::default();
            let before = f.audit(&ops, &m)?;
            let change = mode != "control";
            let fault = mode == "repair";
            let clock = Instant::now();
            match role {
                "ids" => ids(&mut ops, &f, change, fault, &mut m)?,
                "seed" => delivery::seed(&ops, &f, change, &mut m)?,
                "seller" => delivery::seller(&ops, &f, change, &mut m)?,
                "handler" => handler(&ops, &f, change, &mut m)?,
                "curator" => curator(&ops, &f, change, &mut m)?,
                "payment" => support::handoff(&ops, &f, change, fault, &mut m)?,
                _ => unreachable!(),
            }
            let elapsed = clock.elapsed().as_millis();
            let after = f.audit(&ops, &m)?;
            println!(
                "{}",
                json!({"role":role,"mode":mode,"before":before,"after":after,"elapsed_ms":elapsed,"trial":m})
            );
            for host in ["network", FIRST, SECOND] {
                if host != FIRST || role != "ids" || !change {
                    ops.stop(host)?;
                }
            }
            fs::rename(&path, base.join(format!("{role}-{mode}")))?;
        }
    }
    Ok(())
}
