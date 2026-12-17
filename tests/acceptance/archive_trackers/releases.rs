//! Only service operators have prearranged circuits. Each reading process
//! receives the link, an independent publisher credential and a broker pipe.
use super::*;
use crate::binary;
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::Stdio,
};
use tn_app::kit::{self, Project, Release};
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
            .args(["--photo", action, "trusted"])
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
            .command("receive")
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
        let mut child = self.command("install").args([file, version]).spawn()?;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(if yes { b"yes\n" } else { b"no\n" })?;
        let result = child.wait_with_output()?;
        ensure!(
            result.status.success() == yes,
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(self.0.join(version).exists(), yes);
        if yes {
            assert_eq!(
                fs::read(self.0.join(version).join("package"))?,
                fs::read(self.0.join(file))?
            );
        }
        Ok(())
    }

    fn open(&self, version: &str) -> Result<()> {
        let mut command = self.command("open");
        command.args([version, "private-fixture"]);
        let project = self.0.join("project.json");
        let reopening = project.exists();
        if reopening {
            command.arg("project.json");
        }
        let mut child = command.spawn()?;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(if reopening { b"\n" } else { b"12 14 60 70\n" })?;
        let result = child.wait_with_output()?;
        ensure!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let output = String::from_utf8(result.stdout)?;
        let crop: kit::Rectangle = serde_json::from_str(output.lines().last().unwrap())?;
        let photo = kit::private_fixture();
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

#[derive(serde::Serialize, serde::Deserialize)]
struct Mandate {
    purpose: Address,
    payee: Id,
    monthly: u64,
    stop: Option<u64>,
}
impl trust_network::Statement for Mandate {
    const SCHEMA: &'static str = "trial/voluntary-support/1";
}

// Exercise actual custodian balances and duplicate suppression under a
// simulated monthly mandate. This clock is independent of Archive leases.
fn support(ops: &Operators) -> Result<()> {
    use circuit::{Ncs, Pattern};
    use payment::{Funding, Instruction, Limit, Payment, Unit};
    let bank = Wallet::new()?;
    let clear = Wallet::new()?;
    let payer = &ops.jo;
    let home = ops.root.join("support");
    let directory = directory::Directory::attach(&home, ops.network.credential());
    let ncs = Ncs::at(&home, ops.network.credential());
    for w in [&bank, &clear, payer] {
        directory.register(
            &ops.network,
            w.sign(directory::Registration {
                network: ops.network.id(),
                recovery: ops.network.credential(),
            })?,
            None,
        )?;
    }
    for w in [&clear, payer] {
        ncs.permit(&ops.network, w.id(), bank.id(), true)?;
    }
    let ledger = Payment::at(&home, &bank);
    ledger.admit(clear.credential())?;
    ledger.issue(payer.id(), 8)?;
    let purpose = Address::of(format!("personal-support/{}", ops.mira.id()).as_bytes());
    let limit = Limit {
        payer: payer.id(),
        purpose,
        cap: 6,
    };
    let mut channel = ncs.establish(&directory, payer, &bank, "payment/1")?;
    channel.call(Pattern::Command, &limit, |caller, l| {
        ledger.authorize_limit(caller, l)
    })?;
    let mut clearing = ncs.establish(&directory, &clear, &bank, "payment/1")?;
    let schedule = home.join("mandate");
    let cancelled = home.join("cancellation");
    store::save(
        &schedule,
        &payer.sign(Mandate {
            purpose,
            payee: ops.mira.id(),
            monthly: 2,
            stop: None,
        })?,
    )?;
    for month in [1, 1, 2, 3] {
        if month == 2 {
            store::save(
                &cancelled,
                &payer.sign(Mandate {
                    purpose,
                    payee: ops.mira.id(),
                    monthly: 2,
                    stop: Some(month),
                })?,
            )?;
        }
        let mandate: trust_network::Signed<Mandate> = store::load(if cancelled.try_exists()? {
            &cancelled
        } else {
            &schedule
        })?;
        mandate.verify(payer.credential())?;
        ensure!(mandate.body.purpose == purpose && mandate.body.payee == ops.mira.id());
        if mandate.body.stop.is_some_and(|end| month >= end) {
            continue;
        }
        let terms = Funding {
            order: orders::OrderId {
                production: payer.id(),
                reference: Id::for_obligation(Address::of(format!("{purpose}/{month}").as_bytes())),
            },
            offer: purpose,
            payer: payer.credential(),
            payee: ops.mira.credential(),
            clearer: clear.credential(),
            arbiter: clear.credential(),
            custodian: bank.credential(),
            unit: Unit::CooperativeCredit,
            limit: mandate.body.monthly,
            through: month,
        };
        let funds = channel.call(Pattern::Command, &terms, |caller, f| {
            ledger.reserve_under_limit(caller, purpose, f, month)
        })?;
        let instruction = clear.sign(Instruction {
            order: terms.order,
            reservation: funds.reference()?,
            payee: ops.mira.id(),
            unit: terms.unit,
            amount: mandate.body.monthly,
        })?;
        let receipt = clearing.call(Pattern::Command, &instruction, |caller, i| {
            ledger.post(caller, i, month)
        })?;
        receipt.verify(bank.credential())?;
        assert_eq!((receipt.body.payee, receipt.body.paid), (ops.mira.id(), 2));
    }
    let jo = ledger.balance(payer.id())?;
    assert_eq!((jo.available, jo.reserved, jo.postings), (6, 0, 1));
    assert_eq!(ledger.balance(ops.mira.id())?.available, 2);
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
    runtime::directory_host::enroll(
        &ops.root.join("network"),
        runtime::directory_host::Enrollment {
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
    support(&ops)?;
    let paid = clock.elapsed().as_millis();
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
    ops.directory
        .permit_lookup(&ops.network, collection, ops.jo.id(), true)?;
    let target = Target::Item(item);
    let grant = ops.mira.sign(Grant {
        issuance: Id::new()?,
        subject: ops.jo.id(),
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
    let old = kit::inspect(&first.file, publisher)?;
    let update = kit::inspect(&next.file, publisher)?;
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
        json!({"worker":run,"first_offer_ms":available,"first_install_ms":install,"contributed_ms":paid,
       "peer_ms":peer_ms,"offline_ms":reopen.elapsed().as_millis(),"link":serde_json::to_vec(&first.link)?.len(),
       "direct":first.file.len(),"cold":cold,"peer":peer_bytes,"update":incremental,"reused":total-delta,
       "receipts":2,"delivery_fees":0,"first":Address::of(&first.file).to_string(),"second":Address::of(&next.file).to_string()})
    );
    Ok(())
}
