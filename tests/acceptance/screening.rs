use super::World;
use anyhow::{Result, ensure};
use cucumber::{given, then, when};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    process::Command,
};
use trust_tests::{
    archive::{DeliveryGrant, Purpose, pack},
    archive_client::ArchiveClient,
    circuit::Pattern,
    crypto::{Address, Id, Signed, Wallet},
    screening::{
        access::{KeyDesk, Membership, Release},
        household::{self, Bill, Eligibility, Viewing},
        *,
    },
    store::atomic_write,
};

#[derive(Default)]
pub(super) struct Case {
    season: serde_json::Value,
    actors: Option<Actors>,
    request: Option<Address>,
    introduction: Option<Intro>,
    offers: Vec<Viewing>,
    bills: Vec<Bill>,
}
struct Actors {
    clearer: Wallet,
    reader: Wallet,
    hosts: [Wallet; 2],
    catalogs: [Wallet; 2],
    terms: Signed<Terms>,
    encodings: [Encoding; 2],
}
type Intro = (Signed<Lookup>, Signed<Answer>, Signed<LookupReceipt>);
impl Actors {
    fn service(&self, path: &Path) -> Result<Screening> {
        Screening::open(path, self.clearer.credential(), &self.terms)
    }
    fn batch(&self, s: &Screening, host: usize, intro: Option<Address>) -> Result<Address> {
        let bytes = &self.encodings[host].blocks;
        let salt = trust_tests::crypto::random()?;
        let addresses: Vec<_> = bytes.iter().map(|b| Address::of(b)).collect();
        let order = self.reader.sign(Batch {
            authorization: self.terms.reference()?,
            provider: self.hosts[host].credential(),
            nonce: Id::new()?,
            count: 2,
            list_digest: list_digest(salt, &addresses)?,
            introduction: intro,
        })?;
        order.verify(self.reader.credential())?;
        order
            .body
            .check_list(self.hosts[host].credential(), salt, &addresses)?;
        let mut wrong = addresses.clone();
        wrong.reverse();
        assert!(
            order
                .body
                .check_list(self.hosts[host].credential(), salt, &wrong)
                .is_err()
        );
        s.request(order)
    }
    fn report(
        &self,
        s: &Screening,
        id: Address,
        host: usize,
        side: Side,
        entries: &[(u32, Option<(u64, u64)>)],
    ) -> Result<()> {
        let actor = match side {
            Side::Sent => &self.hosts[host],
            Side::Received => &self.reader,
        };
        let bytes = &self.encodings[host].blocks;
        let entries = entries
            .iter()
            .map(|(p, c)| Entry {
                position: *p,
                bytes: bytes[*p as usize].len() as u32,
                coverage: *c,
            })
            .collect();
        s.report(actor.sign(Report {
            request: id,
            side,
            entries,
        })?)
    }
    fn lookup(&self, tracker: usize, hosts: &[usize]) -> Result<Intro> {
        let lookup = self.reader.sign(Lookup {
            authorization: self.terms.reference()?,
            tracker: self.catalogs[tracker].credential(),
            nonce: Id::new()?,
        })?;
        let answer = self.catalogs[tracker].sign(Answer {
            lookup: lookup.reference()?,
            providers: hosts.iter().map(|h| self.hosts[*h].credential()).collect(),
        })?;
        let receipt = self.reader.sign(LookupReceipt {
            lookup: lookup.reference()?,
            answer: answer.reference()?,
        })?;
        Ok((lookup, answer, receipt))
    }
}
struct Encoding {
    key: [u8; 32],
    blocks: Vec<Vec<u8>>,
}
impl Encoding {
    fn new() -> Result<Self> {
        let key = trust_tests::crypto::random()?;
        let content: Vec<_> = (0..6000).map(|i| (i % 251) as u8).collect();
        let mut blocks = Vec::new();
        for chunk in content.chunks(4051) {
            let mut plain = vec![0; 4056];
            plain[1..5].copy_from_slice(&(chunk.len() as u32).to_be_bytes());
            plain[5..5 + chunk.len()].copy_from_slice(chunk);
            blocks.push(trust_tests::crypto::seal(&key, &plain)?);
        }
        Ok(Self { key, blocks })
    }
    fn transfer(&self, cut_after_first: bool) -> Result<Vec<u8>> {
        let (mut reader, mut node) = std::io::pipe()?;
        std::thread::scope(|scope| -> Result<Vec<u8>> {
            let sent = scope.spawn(move || -> std::io::Result<()> {
                for block in &self.blocks {
                    node.write_all(block)?;
                }
                Ok(())
            });
            let mut content = Vec::new();
            for expected in &self.blocks {
                let mut bytes = vec![0; 4096];
                reader.read_exact(&mut bytes)?;
                ensure!(
                    Address::of(&bytes) == Address::of(expected),
                    "corrupt rendition"
                );
                let plain = trust_tests::crypto::open(&self.key, &bytes)?;
                let used = u32::from_be_bytes(plain[1..5].try_into()?) as usize;
                content.extend_from_slice(&plain[5..5 + used]);
                if cut_after_first {
                    break;
                }
            }
            sent.join().unwrap()?;
            // The sender finished writing. Closing the receiver discards the unread block.
            drop(reader);
            Ok(content)
        })
    }
}
fn actors(w: &World) -> &Actors {
    w.screening.actors.as_ref().unwrap()
}
#[given("a funded screening for a two-block 6000-unit cut")]
fn begin(w: &mut World) -> Result<()> {
    let clearer = Wallet::new()?;
    let reader = Wallet::new()?;
    let hosts = [Wallet::new()?, Wallet::new()?];
    let catalogs = [Wallet::new()?, Wallet::new()?];
    let terms = clearer.sign(Terms {
        block_profile: Default::default(),
        session: Id::new()?,
        payee: Id::new()?,
        delivery_picodollars_per_byte: 10,
        release: Address::of(b"screening edition"),
        viewer: reader.credential(),
        providers: hosts.iter().map(Wallet::credential).collect(),
        catalogs: catalogs.iter().map(Wallet::credential).collect(),
        allowance: 12288,
        extent: 6000,
        royalty: 900,
        referral_bps: 1000,
    })?;
    w.screening.actors = Some(Actors {
        clearer,
        encodings: [Encoding::new()?, Encoding::new()?],
        reader,
        hosts,
        catalogs,
        terms,
    });
    Ok(())
}
#[when("the reader files position zero and the host files only position one")]
fn partial(w: &mut World) -> Result<()> {
    let a = actors(w);
    let s = a.service(&w.temp.0)?;
    let id = a.batch(&s, 0, None)?;
    let partial = a.encodings[0].transfer(true)?;
    assert_eq!(partial.len(), 4051);
    atomic_write(&w.temp.0.join("verified-prefix"), &partial)?;
    a.report(&s, id, 0, Side::Received, &[(0, Some((0, 4051)))])?;
    a.report(&s, id, 0, Side::Sent, &[(1, None)])?;
    w.screening.request = Some(id);
    Ok(())
}
fn matched(w: &World, bytes: u64, units: u64) -> Result<()> {
    let a = actors(w);
    let state = a.service(&w.temp.0)?.state()?;
    assert_eq!(state.delivered.values().sum::<u64>(), bytes);
    assert_eq!(state.statement()?.covered, units);
    Ok(())
}
#[then("zero bytes and zero creator units have matched")]
fn none(w: &mut World) -> Result<()> {
    matched(w, 0, 0)
}
#[when("the host files both positions twice and the clearer reopens its journal")]
fn retry(w: &mut World) -> Result<()> {
    let a = actors(w);
    for _ in 0..2 {
        a.report(
            &a.service(&w.temp.0)?,
            w.screening.request.unwrap(),
            0,
            Side::Sent,
            &[(0, None), (1, None)],
        )?;
    }
    Ok(())
}
#[then("4096 bytes and 4051 creator units have matched")]
fn first(w: &mut World) -> Result<()> {
    matched(w, 4096, 4051)
}
#[when("the reader finishes at the other host and requests an overlapping rendition")]
fn finish(w: &mut World) -> Result<()> {
    let a = actors(w);
    let s = a.service(&w.temp.0)?;
    let id = a.batch(&s, 1, None)?;
    let other = a.encodings[1].transfer(false)?;
    let mut resumed = fs::read(w.temp.0.join("verified-prefix"))?;
    assert_eq!(resumed, other[..4051]);
    resumed.extend_from_slice(&other[4051..]);
    assert!(
        resumed
            .iter()
            .copied()
            .eq((0..6000).map(|i| (i % 251) as u8))
    );
    a.report(&s, id, 1, Side::Sent, &[(0, None), (1, None)])?;
    a.report(&s, id, 1, Side::Received, &[(1, Some((4051, 6000)))])?;
    a.report(&s, id, 1, Side::Received, &[(0, Some((0, 4051)))])?;
    Ok(())
}
#[then("the hosts earn delivery on 4096 and 8192 bytes and the creator earns 900 cents")]
fn hosts(w: &mut World) -> Result<()> {
    let a = actors(w);
    let state = a.service(&w.temp.0)?.state()?;
    let view = state.statement()?;
    assert_eq!(view.provider_picodollars[&a.hosts[0].id()], 40960);
    assert_eq!(view.provider_picodollars[&a.hosts[1].id()], 81920);
    assert_eq!(view.payee, a.terms.body.payee);
    assert_eq!(
        (
            state.delivered[&a.hosts[0].id()],
            state.delivered[&a.hosts[1].id()],
            view.covered,
            view.author,
            view.remaining
        ),
        (4096, 8192, 6000, 900, 0)
    );
    Ok(())
}
#[then("another delivery that would exceed the shared allowance is refused")]
fn exhausted(w: &mut World) -> Result<()> {
    let a = actors(w);
    let s = a.service(&w.temp.0)?;
    let id = a.batch(&s, 0, None)?;
    a.report(&s, id, 0, Side::Sent, &[(1, None)])?;
    let err = a
        .report(&s, id, 0, Side::Received, &[(1, Some((4051, 6000)))])
        .unwrap_err();
    ensure!(err.to_string().contains("allowance"));
    hosts(w)
}
#[when("the first catalog supplies three dead lists and the second introduces a delivering host")]
fn failover(w: &mut World) -> Result<()> {
    let a = actors(w);
    let s = a.service(&w.temp.0)?;
    for _ in 0..3 {
        let (l, r, v) = a.lookup(0, &[])?;
        s.file_lookup(l.clone(), DiscoveryReport::Answer(r))?;
        s.file_lookup(l, DiscoveryReport::Received(v))?;
    }
    let intro = a.lookup(1, &[1])?;
    let id = a.batch(&s, 1, Some(intro.1.reference()?))?;
    a.report(&s, id, 1, Side::Sent, &[(0, None)])?;
    a.report(&s, id, 1, Side::Received, &[(0, Some((0, 6000)))])?;
    s.file_lookup(intro.0.clone(), DiscoveryReport::Received(intro.2.clone()))?;
    w.screening.introduction = Some(intro);
    Ok(())
}
#[then("the node earns 4096 bytes and the author earns 810 cents while 90 await lookup evidence")]
fn pending(w: &mut World) -> Result<()> {
    let a = actors(w);
    let state = a.service(&w.temp.0)?.state()?;
    let view = state.statement()?;
    assert_eq!(
        (
            state.delivered[&a.hosts[1].id()],
            view.author,
            view.held,
            view.referral
        ),
        (4096, 810, 90, None)
    );
    Ok(())
}
#[when("the successful catalog files its delayed answer twice")]
fn late(w: &mut World) -> Result<()> {
    let s = actors(w).service(&w.temp.0)?;
    for _ in 0..2 {
        let (l, r, v) = w.screening.introduction.clone().unwrap();
        s.file_lookup(l.clone(), DiscoveryReport::Answer(r))?;
        s.file_lookup(l, DiscoveryReport::Received(v))?;
    }
    Ok(())
}
#[then("only the second catalog earns the 90 cents")]
fn credited(w: &mut World) -> Result<()> {
    let a = actors(w);
    let view = a.service(&w.temp.0)?.state()?.statement()?;
    assert_eq!(
        (view.referral, view.held),
        (Some((a.catalogs[1].id(), 90)), 0)
    );
    Ok(())
}
#[when("a competing signed first selection also reconciles against a delivery")]
fn compete(w: &mut World) -> Result<()> {
    let a = actors(w);
    let s = a.service(&w.temp.0)?;
    let (l, r, v) = a.lookup(0, &[0])?;
    let id = a.batch(&s, 0, Some(r.reference()?))?;
    s.file_lookup(l.clone(), DiscoveryReport::Answer(r))?;
    s.file_lookup(l, DiscoveryReport::Received(v))?;
    a.report(&s, id, 0, Side::Received, &[(0, Some((0, 6000)))])?;
    a.report(&s, id, 0, Side::Sent, &[(0, None)])?;
    Ok(())
}
#[then("the hosts keep their delivery and only the 90 cent referral awaits judgment")]
fn disputed(w: &mut World) -> Result<()> {
    pending(w)?;
    matched(w, 8192, 6000)
}
fn save(path: &Path, value: &impl serde::Serialize) -> Result<()> {
    atomic_write(path, &serde_json::to_vec(value)?)
}
#[given("two catalogs carry the same paid cut with a surviving publisher-authorized key desk")]
fn studio(w: &mut World) -> Result<()> {
    w.init(true)?;
    let lab = w.lab()?;
    let owner = lab.wallet("mira")?;
    let viewer = lab.wallet("reader")?;
    let host = lab.wallet("archive")?;
    let archive = ArchiveClient {
        network: lab,
        host: &host,
    };
    let bytes = b"the last screening";
    let (share, parcel) = pack(bytes)?;
    let now = trust_tests::sharing::now()?;
    let receipt = archive.retain(&owner, &parcel, now + 3600, now)?;
    archive.grant(
        &owner,
        &DeliveryGrant {
            reference: Some(Id::new()?),
            root: share.root,
            reader: viewer.id(),
            purpose: Purpose::Retrieval,
            through: now + 3600,
            byte_limit: receipt.body.bytes,
        },
    )?;
    let desk = lab.attachment.role("collection")?;
    lab.call(
        &owner,
        "collection",
        Pattern::Command,
        &share,
        |_, caller, share| {
            KeyDesk::at(&lab.providers, desk, owner.credential()).deposit(caller, &share)
        },
    )?;
    let release = owner.sign(Release { root: share.root })?;
    for catalog in ["studio", "catalog-b"] {
        let dir = w.temp.0.join(catalog);
        fs::create_dir(&dir)?;
        save(&dir.join("release"), &release)?;
    }
    save(
        &w.temp.0.join("membership"),
        &owner.sign(Membership {
            service: desk,
            member: viewer.id(),
            release: share.root,
            through: now + 3600,
        })?,
    )?;
    Ok(())
}
fn player(w: &World, role: &str) -> Result<std::process::Output> {
    let lab = w.lab()?;
    let bin = crate::share_bin();
    Ok(Command::new(bin)
        .arg("member-read")
        .arg(lab.path.join("attachment.json"))
        .arg(lab.path.join(format!("wallets/{role}.json")))
        .arg(w.temp.0.join("catalog-b/release"))
        .arg(w.temp.0.join("membership"))
        .arg(w.temp.0.join(role))
        .args(["--", bin, "serve"])
        .arg(&lab.path)
        .output()?)
}
#[when("the studio and first catalog disappear and a new player presents the existing membership")]
fn fresh(w: &mut World) -> Result<()> {
    fs::remove_dir_all(w.temp.0.join("studio"))?;
    // The provider and fresh client cannot sign a replacement membership.
    fs::remove_file(w.lab()?.path.join("wallets/mira.json"))?;
    let r = player(w, "reader")?;
    ensure!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    Ok(())
}
#[then("its file matches the release and another viewer cannot redeem the same membership")]
fn retrieved(w: &mut World) -> Result<()> {
    assert_eq!(fs::read(w.temp.0.join("reader"))?, b"the last screening");
    let r = player(w, "observer")?;
    ensure!(!r.status.success() && String::from_utf8_lossy(&r.stderr).contains("membership"));
    Ok(())
}
fn item(payee: &str, minutes: u32, eligibility: Eligibility) -> Viewing {
    Viewing {
        payee: payee.into(),
        stored_bytes: u64::from(minutes) * 37_500_000,
        new_minutes: minutes,
        eligibility,
    }
}
#[given("a household with 32 delivered hours including a stopped stream and an access membership")]
fn watching(w: &mut World) {
    use Eligibility::*;
    w.screening.offers = vec![
        item("jazz", 900, Ordinary),
        item("jazz", 60, Ordinary),
        item("history", 480, Ordinary),
        item("member", 480, CoveredMembership),
        item("cached replay", 0, Ordinary),
    ];
}
#[when("the month is priced under the subscription and metered offers")]
fn price(w: &mut World) -> Result<()> {
    for sub in [true, false] {
        w.screening
            .bills
            .push(household::price(&w.screening.offers, sub, 5_000_000)?);
    }
    Ok(())
}
#[then("both statements distinguish delivery, covered minutes, local replay and explicit support")]
fn bills(w: &mut World) {
    let a = &w.screening.bills[0];
    let b = &w.screening.bills[1];
    assert_eq!(
        (
            a.total,
            a.delivery,
            a.creators["jazz"],
            a.creators["history"]
        ),
        (20_990_000, 720_000, 8_846_667, 4_423_333)
    );
    assert_eq!(
        (
            b.total,
            b.delivery,
            b.creators["jazz"],
            b.creators["history"]
        ),
        (17_320_000, 720_000, 6_400_000, 3_200_000)
    );
    for bill in [a, b] {
        assert_eq!((bill.creators.len(), bill.explicit_support), (2, 5_000_000));
    }
}
#[given("two months with identical delivery quantities and destinations")]
fn steering(w: &mut World) {
    w.screening.offers = vec![
        item("history", 960, Eligibility::Ordinary),
        item("jazz", 960, Eligibility::Ordinary),
    ];
}
#[when("only one has separate evidence of a paid inducement")]
fn promotion(w: &mut World) -> Result<()> {
    w.screening
        .bills
        .push(household::price(&w.screening.offers, true, 0)?);
    w.screening.offers[1].eligibility = Eligibility::DocumentedInducement;
    w.screening
        .bills
        .push(household::price(&w.screening.offers, true, 0)?);
    Ok(())
}
#[then("only the documented promotion loses automatic creator weight")]
fn fans(w: &mut World) {
    let fan = &w.screening.bills[0];
    let promo = &w.screening.bills[1];
    assert_eq!(fan.creators["jazz"], 6_635_000);
    assert!(!promo.creators.contains_key("jazz"));
    assert_eq!(
        (promo.creators["history"], promo.delivery),
        (13_270_000, fan.delivery)
    );
}

#[when("the society closes conditional pledges and runs its seeded paid-fallback comparison")]
fn society(w: &mut World) -> Result<()> {
    let r = Command::new("python3")
        .arg(
            Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
                .join("experiments/network/season.py"),
        )
        .output()?;
    ensure!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    w.screening.season = serde_json::from_slice(&r.stdout)?;
    Ok(())
}
#[then("254 confirmations fund the season and 249 lapse without collection")]
fn commitments(w: &mut World) {
    let s = &w.screening.season;
    assert_eq!(
        s["funded"],
        serde_json::json!({"confirmed":254,"threshold":250,"collected":381000,"margin_after_costs":4800,"lapsed":0})
    );
    assert_eq!(
        s["near_miss"],
        serde_json::json!({"confirmed":249,"threshold":250,"collected":0,"margin_after_costs":0,"lapsed":249})
    );
}
#[then("the society accounts for staff time and paid bytes per additional on-time screening")]
fn trade(w: &mut World) {
    let t = &w.screening.season["fallback_trial"];
    let groups = &t["groups"];
    assert_eq!(groups["volunteer"]["attempts"], 500);
    assert_eq!(groups["with_fallback"]["attempts"], 500);
    let n = |a: &serde_json::Value| a.as_i64().unwrap();
    assert_eq!(
        n(&t["estimated_extra_on_time"]),
        n(&groups["with_fallback"]["on_time"]) - n(&groups["volunteer"]["on_time"])
    );
    assert_eq!(
        n(&t["incremental_cost_cents"]),
        n(&t["labor_minutes"]) * 40 + 200 + n(&groups["with_fallback"]["paid_gb"])
    );
    assert!(t["cost_cents_per_extra_on_time"].as_f64().unwrap() > 0.0);
}

#[when("two hosts race their signed reports for the last 4096 bytes")]
fn race(w: &mut World) -> Result<()> {
    let a = actors(w);
    let s = a.service(&w.temp.0)?;
    let paid = a.batch(&s, 0, None)?;
    a.report(&s, paid, 0, Side::Sent, &[(0, None), (1, None)])?;
    a.report(
        &s,
        paid,
        0,
        Side::Received,
        &[(0, Some((0, 4051))), (1, Some((4051, 6000)))],
    )?;
    let mut orders = Vec::new();
    for i in 0..2 {
        let id = a.batch(&s, i, None)?;
        a.report(&s, id, i, Side::Received, &[(0, Some((0, 4051)))])?;
        orders.push(id);
    }
    let barrier = std::sync::Barrier::new(2);
    let results = std::thread::scope(|scope| {
        let handles: Vec<_> = orders
            .into_iter()
            .enumerate()
            .map(|(i, id)| {
                let barrier = &barrier;
                let service = &s;
                scope.spawn(move || {
                    barrier.wait();
                    a.report(service, id, i, Side::Sent, &[(0, None)])
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(
        results
            .into_iter()
            .find_map(Result::err)
            .unwrap()
            .to_string()
            .contains("allowance")
    );
    // The contrary length is itself signed by the original provider.
    s.report(a.hosts[0].sign(Report {
        request: paid,
        side: Side::Sent,
        entries: vec![Entry {
            position: 0,
            bytes: 262144,
            coverage: None,
        }],
    })?)?;
    Ok(())
}

#[then("exactly one report wins and a conflicting later claim leaves its credit intact")]
fn conserved(w: &mut World) -> Result<()> {
    let state = actors(w).service(&w.temp.0)?.state()?;
    let view = state.statement()?;
    assert_eq!(
        (
            view.remaining,
            view.disputes,
            view.author,
            state.delivered.values().sum::<u64>()
        ),
        (0, 1, 900, 12288)
    );
    Ok(())
}
