//! Only service operators have prearranged circuits. Each reading process
//! receives the link, an independent publisher credential and a broker pipe.
use super::*;
use crate::application_bundles::{self as bundles, Project, Release};
use crate::binary;
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::Stdio,
};
use tn_app::kit;
use trust_network::{
    archive::{Pool, RootOffer},
    data::Blocks,
    directory::TrackerHint,
    resources::Exact,
};

fn serve(ops: &Operators, name: &str, primary: Id, root: Option<Address>) -> Result<Node> {
    let file = format!("{name}-{}.json", Id::new()?);
    let roots = root.iter().map(ToString::to_string).collect::<Vec<_>>();
    store::save(
        &ops.root.join(&file),
        &json!({"upstreams":[],"ttl":3600,"max_block_bytes":4096,
      "concurrency":4,"trackers":[{"primary":primary.to_string(),"lookup":true,
      "publish":root.is_some(),"merkle":true,"roots":roots,"lease":6}]}),
    )?;
    start(ops, name, "archive", &["--distribution", &file])
}

fn listed(ops: &Operators, release: &Release, seller: Id) -> Result<bool> {
    let root = release.link.material.root;
    let node = cas::merkle::Node::root(root, &release.objects[&root])?;
    let key = tracker_key(release.link.tracker.primary, archive::merkle_key(root));
    let directory = records::Directory::at(&ops.root.join("a/tracker/providers"), ops.network.id());
    let now = std::time::UNIX_EPOCH.elapsed()?.as_secs();
    for rec in directory.lookup(key, None, now)?.records {
        if rec.issuer.id == seller
            && rec.body.live(now)
            && let Some(data) = rec.body.value
        {
            let RootOffer::MerkleV1(mask) = serde_json::from_slice(&data)?;
            return mask.entire(&node);
        }
    }
    Ok(false)
}

struct Home(PathBuf);
impl Home {
    fn new(ops: &Operators, name: &str) -> Result<Self> {
        let path = ops.root.join(name);
        fs::create_dir(&path)?;
        store::save(&path.join("trusted"), &ops.mira.credential())?;
        Ok(Self(path))
    }

    fn command(&self, action: &str) -> Command {
        let mut cmd = Command::new(binary("tn-app"));
        cmd.current_dir(&self.0)
            .env_clear()
            .args(["releases", action, "trusted"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    }

    fn receive(
        &self,
        release: &Release,
        name: &str,
        source: Option<(&Pool, Id)>,
        pending: bool,
    ) -> Result<usize> {
        let link = format!("{}.link", release.link.record.body.revision);
        let path = self.0.join(&link);
        if !path.exists() {
            store::save(&path, &release.link)?;
        }
        let mut child = self
            .command("fetch")
            .args([
                &link,
                &release.link.tracker.primary.to_string(),
                "cache",
                name,
            ])
            .spawn()?;
        let mut pipe = child.stdin.take().unwrap();
        let mut count = 0;
        for line in BufReader::new(child.stdout.take().unwrap()).lines() {
            let h: Address = line?.parse()?;
            let (pool, seller) = source.expect("warm reopen requested a network object");
            let data = match pool.fetch(seller, h) {
                Ok(data) => data,
                Err(e)
                    if pending
                        && h == release.link.material.root
                        && e.to_string().contains(&h.to_string()) =>
                {
                    vec![]
                }
                Err(e) => return Err(e),
            };
            count += data.len();
            pipe.write_all(&(data.len() as u32).to_be_bytes())?;
            pipe.write_all(&data)?;
        }
        drop(pipe);
        let result = child.wait_with_output()?;
        let error = String::from_utf8(result.stderr)?;
        if pending {
            ensure!(
                !result.status.success()
                    && error.contains("delivery pending")
                    && !self.0.join(name).exists(),
                "{error}"
            );
        } else {
            ensure!(result.status.success(), "{error}");
            assert_eq!(fs::read(self.0.join(name))?, release.file);
        }
        Ok(count)
    }

    fn install(&self, file: &str, version: &str, yes: bool) -> Result<()> {
        crate::portable::install(
            &self.0.join(version),
            &fs::read(self.0.join(file))?,
            store::load(&self.0.join("trusted"))?,
            std::env::var("TN_PHOTO_TRIAL").as_deref() == Ok("1"),
            yes,
        )
    }

    fn open(&self, version: &str) -> Result<()> {
        let project = self.0.join("project.json");
        let reopening = project.exists();
        let source = tn_app::studio::Photo {
            width: 128,
            height: 96,
            pixels: bundles::private_fixture(),
            inline: Default::default(),
        };
        let manual = kit::Rectangle {
            left: 12,
            top: 14,
            width: 60,
            height: 70,
        };
        let prior = if reopening {
            let (digest, rect): (Address, kit::Rectangle) = store::load(&project)?;
            assert_eq!(digest, Address::of(&source.pixels));
            Some(rect)
        } else {
            None
        };
        let (crop, output) = crate::portable::develop(
            &self.0.join(version),
            "Crop",
            &source,
            prior,
            (!reopening).then_some(manual),
        )?;
        let photo = source.pixels;
        assert_eq!(crop, manual);
        assert!(
            output.contains("60 x 70") && output.contains(&kit::preview(&photo, 128, 96, crop)?)
        );
        let reviewed = (Address::of(&photo), crop);
        if reopening {
            assert_eq!(reviewed, store::load(&project)?);
        } else {
            store::save(&project, &reviewed)?;
        }
        Ok(())
    }
}

pub(super) fn publish_release(ops: &Operators, r: &Release) -> Result<Exact> {
    let item = r.link.record.body.item;
    let mut route = ops.authority.open_collection(&ops.mira, item.collection)?;
    let revision = route.revision();
    let pin = route
        .client()
        .submit_data(revision, r.link.record.clone(), &r.file[..])?;
    assert_eq!(pin, r.link.pin(ops.mira.credential(), item)?);
    Ok(pin)
}

pub(super) fn follow(ops: &Operators, r: &Release) -> Result<()> {
    let item = r.link.record.body.item;
    let mut route = ops.authority.open_collection(&ops.jo, item.collection)?;
    let mut c = route.client();
    let mut reader = c.open_item(item, kit::SCHEMA)?;
    assert_eq!(reader.metadata().record, r.link.record);
    let mut file = vec![];
    reader.copy(&(), &mut file)?;
    assert!(reader.verified() && file == r.file);
    Ok(())
}

fn fetch(
    ops: &Operators,
    home: &Home,
    broker: &Wallet,
    supplier: Id,
    r: &Release,
    file: &str,
    pending: bool,
) -> Result<usize> {
    let pool = Pool::connect(&ops.authority, broker, supplier, &[supplier], &())?
        .tracked(&r.link.tracker)?
        .merkle(r.link.material.root)?;
    home.receive(r, file, Some((&pool, supplier)), pending)
}

#[then("Jo shares Mira's signed editor with Lee and both review the public update independently")]
fn release_trial(w: &mut World) -> Result<()> {
    let clock = Instant::now();
    let run = std::env::var("TN_PHOTO_TRIAL").as_deref() == Ok("1");
    let mut ops = Operators::new(&w.temp.0)?;
    let collection = Collection::named(ops.mira.id(), "applications");
    ops.define(&ops.mira, collection, vec![kit::SCHEMA.into()], FIRST)?;
    let item = collection.item(Address::of(b"crop"));
    let publisher = ops.mira.credential();
    let (a, x, y, z, c) = (
        Wallet::new()?,
        Wallet::new()?,
        Wallet::new()?,
        Wallet::new()?,
        Wallet::new()?,
    );
    let peers = [x.id(), y.id(), z.id(), c.id()];
    let broker = Wallet::new()?;
    service_host::directory_host::enroll(
        &ops.root.join("network"),
        service_host::directory_host::Enrollment {
            participants: vec![broker.sign(directory::Registration {
                network: ops.network.id(),
                recovery: ops.network.credential(),
            })?],
            identity: None,
            permissions: vec![],
        },
    )?;
    provision_role(&ops, "a", "tracker", &a, &peers)?;
    provision_role(
        &ops,
        "y",
        "archive",
        &y,
        &[ops.mira.id(), x.id(), z.id(), c.id()],
    )?;
    provision_role(&ops, "x", "archive", &x, &[broker.id(), z.id(), c.id()])?;
    provision_role(&ops, "z", "archive", &z, &[broker.id()])?;
    provision_role(&ops, "c", "archive", &c, &[broker.id()])?;
    let _tracker = tracker(&ops, "a", 4, &peers, &[x.id(), y.id()])?;
    let hint = TrackerHint {
        primary: a.id(),
        busy: None,
    };
    let project = Project::sample()?;
    let first = project.build(&ops.mira, item, "1.3", None, hint.clone())?;
    let root = first.link.material.root;
    let pin = publish_release(&ops, &first)?;
    let mira = Home::new(&ops, "developer")?;
    fs::write(mira.0.join("signed"), &first.file)?;
    let origin = serve(&ops, "y", a.id(), Some(root))?;
    archive::open(&ops.authority, &ops.mira, y.credential())?.deposit(
        Id::new()?,
        &first.objects,
        u64::MAX,
    )?;
    wait(|| listed(&ops, &first, y.id()))?;
    let available = clock.elapsed().as_millis();
    let jo = Home::new(&ops, "reader-1")?;
    let local = serve(&ops, "x", a.id(), None)?;
    let cold = fetch(&ops, &jo, &broker, x.id(), &first, "signed", false)?;
    jo.install("signed", "1.3", true)?;
    let install = clock.elapsed().as_millis();
    if run {
        jo.open("1.3")?;
    }
    assert!(!listed(&ops, &first, x.id())?);
    drop(local);
    let peer = serve(&ops, "x", a.id(), Some(root))?;
    wait(|| listed(&ops, &first, x.id()))?;
    drop(origin);
    ops.stop(FIRST)?;
    wait(|| Ok(!listed(&ops, &first, y.id())?))?;
    let start = Instant::now();
    let lee = Home::new(&ops, "reader-2")?;
    let client = serve(&ops, "z", a.id(), None)?;
    let before = calls(&ops, "a");
    let peer_bytes = fetch(&ops, &lee, &broker, z.id(), &first, "signed", false)?;
    assert!(cold > 0 && peer_bytes == cold && calls(&ops, "a") > before);
    lee.install("signed", "1.3", true)?;
    let peer_ms = start.elapsed().as_millis();
    if run {
        lee.open("1.3")?;
    }
    for h in [&jo, &lee] {
        assert_eq!(
            fs::read(h.0.join("signed"))?,
            fs::read(mira.0.join("signed"))?
        );
    }
    drop(peer);
    drop(client);
    wait(|| Ok(!listed(&ops, &first, x.id())?))?;
    let gap = Home::new(&ops, "empty")?;
    let empty = serve(&ops, "c", a.id(), None)?;
    assert_eq!(
        fetch(&ops, &gap, &broker, c.id(), &first, "missing", true)?,
        0
    );
    drop(empty);
    fs::write(gap.0.join("attachment"), &first.file)?;
    gap.install("attachment", "1.3", true)?;
    if run {
        gap.open("1.3")?;
    }

    // Jo elects to follow only after anonymous delivery. This separate
    // subscription uses a personal grant for the stable item.
    ops.start(FIRST)?;
    ops.directory.permit_lookup(
        &ops.network,
        trust_network::Id::new()?,
        collection,
        ops.jo.id(),
        true,
    )?;
    let target = Target::Item(item);
    let grant = ops.mira.sign(Grant {
        issuance: Id::new()?,
        network: ops.network.credential(),
        subject: ops.jo.id().into(),
        service: ops.locator(FIRST).ids.id,
        profile: profiles::IDS.into(),
        scope: target.scope()?,
        rights: Rights::Direct(vec![target.read()]),
        through: u64::MAX,
    })?;
    ops.authority
        .open_collection(&ops.mira, collection)?
        .client()
        .grant(target, grant)?;
    follow(&ops, &first)?;
    let next = project.build(&ops.mira, item, "1.4", Some(&pin), hint)?;
    publish_release(&ops, &next)?;
    follow(&ops, &next)?;
    let old = bundles::inspect(&first.file, publisher)?;
    let update = bundles::inspect(&next.file, publisher)?;
    assert_eq!(
        update.signed.body.additions(&old.signed.body),
        ["propose-save"]
    );
    assert!(!update.authorized(&store::load(&jo.0.join("1.3/approval"))?));
    assert_eq!(first.link.pin(publisher, item)?, pin);
    let origin = serve(&ops, "y", a.id(), Some(next.link.material.root))?;
    archive::open(&ops.authority, &ops.mira, y.credential())?.deposit(
        Id::new()?,
        &next.objects,
        u64::MAX,
    )?;
    wait(|| listed(&ops, &next, y.id()))?;
    let alternate = serve(&ops, "c", a.id(), None)?;
    let mut incremental = vec![];
    for home in [&jo, &lee] {
        assert!(!home.0.join("1.4").exists());
        incremental.push(fetch(&ops, home, &broker, c.id(), &next, "update", false)?);
        home.install("update", "1.4", false)?;
        home.install("update", "1.4", true)?;
    }
    let delta: usize = next
        .objects
        .iter()
        .filter(|(h, _)| !first.objects.contains_key(*h))
        .map(|(_, v)| v.len())
        .sum();
    let total: usize = next.objects.values().map(Vec::len).sum();
    assert_eq!(incremental, [delta, delta]);
    drop((origin, alternate, _tracker));
    ops.stop(FIRST)?;
    ops.stop(SECOND)?;
    ops.stop("network")?;
    let reopen = Instant::now();
    for home in [&jo, &lee] {
        assert_eq!(home.receive(&first, "offline", None, false)?, 0);
        if run {
            home.open("1.3")?;
            home.open("1.4")?;
        }
    }
    println!(
        "{}",
        json!({"worker":run,"first_offer_ms":available,"first_install_ms":install,
       "peer_ms":peer_ms,"offline_ms":reopen.elapsed().as_millis(),"link":serde_json::to_vec(&first.link)?.len(),
       "direct":first.file.len(),"cold":cold,"peer":peer_bytes,"update":incremental,"reused":total-delta,
       "delivery_fees":0,"first":Address::of(&first.file).to_string(),"second":Address::of(&next.file).to_string()})
    );
    Ok(())
}
