use super::{
    World,
    custody::{agree, announced_addresses, call, fixture, ok, place},
};
use anyhow::{Context, Result, ensure};
use cucumber::{given, then, when};
use std::{fs, path::Path, process::Output};
use trust_internet::{cas::Child, crypto::Signed, reader::load, swarm};

#[given("a household holds two separately funded one-block inventories for twelve credits each")]
fn two_installments(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let (root, items) = fixture(w, &[])?;
    ok(
        d,
        &[
            "swarm",
            "init",
            "house",
            "--capacity",
            "8192",
            "--period-seconds",
            "15",
            "--installment",
            "12",
            "--credits-per-kib",
            "1",
        ],
    )?;
    ok(
        d,
        &[
            "swarm",
            "enroll",
            "network",
            "house/offer.json",
            "mira",
            "observer",
            "reader",
        ],
    )?;
    agree(d, "house", "reader", "unfunded", &root, &items[..1])?;
    let unfunded = place(d, "house", "reader", "unfunded")?;
    ensure!(
        !unfunded.status.success()
            && String::from_utf8_lossy(&unfunded.stderr).contains("insufficient available credits"),
        "unfunded acceptance"
    );
    for (i, name) in ["quiet", "missing"].iter().enumerate() {
        agree(d, "house", "mira", name, &root, &items[i..i + 1])?;
        let out = place(d, "house", "mira", name)?;
        ensure!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    assert_eq!(balance(d, "mira")?.reserved, 24);
    assert_eq!(balance(d, "house/offer.json")?.available, 0);
    Ok(())
}
fn balance(d: &Path, account: &str) -> Result<trust_internet::payment::Balance> {
    Ok(serde_json::from_slice(
        &ok(d, &["swarm", "balance", "network", account])?.stdout,
    )?)
}
#[when("the observer samples both inventories after one retained block disappears")]
fn sample_terms(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let block = fs::read_to_string(d.join("missing-list"))?;
    fs::remove_file(d.join("house/blocks").join(block.trim()))?;
    for (term, expected) in [("quiet", "Passed"), ("missing", "Failed")] {
        let receipt = format!("{term}-receipt");
        let output = format!("{term}-finding");
        let args = [
            "swarm",
            "audit-retention",
            "network",
            "house/offer.json",
            term,
            &receipt,
            "0",
            &output,
        ];
        assert_eq!(
            serde_json::from_slice::<String>(&ok(d, &args)?.stdout)?,
            expected
        );
        ok(d, &args)?;
    }
    Ok(())
}
fn settle(d: &Path, term: &str, output: &str) -> Result<Output> {
    call(
        d,
        &[
            "swarm",
            "settle-retention",
            "network",
            "house/offer.json",
            term,
            &format!("{term}-receipt"),
            &format!("{term}-finding"),
            output,
        ],
    )
}
#[then("the verified inventory earns twelve credits once across a lost settlement reply")]
fn quiet_paid(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let a: Signed<swarm::custody::Agreement> = load(&d.join("missing"))?;
    while trust_internet::sharing::now()? < a.body.end {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // Lose the first CLI reply after the custodian has committed by directing its
    // output artifact into a missing directory. All four services restart on retry.
    assert!(!settle(d, "quiet", "unavailable/receipt")?.status.success());
    assert_eq!(balance(d, "house/offer.json")?.available, 12);
    for _ in 0..2 {
        let result = settle(d, "quiet", "posting")?;
        ensure!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    let swarm::retention::Disposition::Posted(p) = load(&d.join("posting"))? else {
        anyhow::bail!("missing provider posting")
    };
    let lab = trust_internet::lab::Lab::open(&d.join("network"))?;
    p.verify(lab.attachment.role("payment")?)?;
    assert_eq!(
        p.body.payee,
        swarm::offer(&d.join("house/offer.json"))?.body.payout.id
    );
    assert_eq!(p.body.paid, 12);
    assert_eq!(balance(d, "mira")?.postings, 1);
    Ok(())
}
#[then(
    "the other installment stays on hold until arbitration returns its twelve credits to the publisher"
)]
fn held_refund(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    for _ in 0..2 {
        let result = settle(d, "missing", "hold")?;
        ensure!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    assert_eq!(balance(d, "mira")?.reserved, 12);
    for _ in 0..2 {
        ok(
            d,
            &[
                "swarm",
                "resolve-retention",
                "network",
                "hold",
                "refund",
                "ruling",
            ],
        )?;
    }
    assert!(
        !call(
            d,
            &[
                "swarm",
                "resolve-retention",
                "network",
                "hold",
                "pay",
                "conflict"
            ]
        )?
        .status
        .success()
    );
    let account = balance(d, "mira")?;
    assert_eq!((account.available, account.reserved), (999988, 0));
    assert_eq!(balance(d, "house/offer.json")?.available, 12);
    Ok(())
}

fn swarm_read(d: &Path, role: &str, entry: &str, session: &str, cap: &str) -> Result<Output> {
    call(
        d,
        &[
            "swarm",
            "read",
            "network",
            &format!("network/wallets/{role}.json"),
            &format!("{entry}/offer.json"),
            "share",
            session,
            "--cap",
            cap,
        ],
    )
}
#[when("the reader attempts a range before any household grants delivery")]
fn unpermitted(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let (root, _) = announced_addresses(d)?;
    for host in ["alice", "bob", "carol"] {
        ok(
            d,
            &[
                "swarm",
                "announce",
                "network",
                host,
                "alice/offer.json",
                &root,
            ],
        )?;
    }
    ok(d, &["swarm", "issue", "network", "reader", "100"])?;
    let out = swarm_read(d, "reader", "alice", "viewer-session", "16")?;
    ensure!(
        !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(&root),
        "expected missing authorized root"
    );
    Ok(())
}
#[then("the tracker listing moves no credits")]
fn no_charge(w: &mut World) -> Result<()> {
    assert_eq!(balance(&w.temp.0, "reader")?.available, 100);
    Ok(())
}
#[when("the households permit delivery and the publisher goes offline")]
fn permit_all(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    for host in ["alice", "bob", "carol"] {
        ok(
            d,
            &[
                "swarm",
                "permit",
                "network",
                host,
                &format!("{host}-term"),
                "reader",
            ],
        )?;
    }
    fs::rename(d.join("blocks"), d.join("offline-blocks"))?;
    fs::rename(d.join("network/wallets/mira.json"), d.join("offline-mira"))?;
    Ok(())
}
#[then(
    "the reader reconstructs the release under its signed orders and pays once per verified block"
)]
fn paid_read(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    for _ in 0..2 {
        let o = swarm_read(d, "reader", "alice", "viewer-session", "16")?;
        ensure!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(o.stdout, fs::read(d.join("film"))?);
    }
    let b = balance(d, "reader")?;
    assert_eq!((b.available, b.reserved, b.postings), (84, 0, 4));
    let payouts = ["alice", "bob", "carol"]
        .map(|h| balance(d, &format!("{h}/offer.json")).unwrap().available);
    assert_eq!(payouts.iter().sum::<u64>(), 16);
    assert!(payouts.iter().filter(|v| **v > 0).count() >= 2);
    Ok(())
}
#[then("a fee ceiling covering only the index stops further purchases")]
fn capped(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let o = swarm_read(d, "reader", "alice", "tiny-budget", "4")?;
    ensure!(
        !o.status.success() && String::from_utf8_lossy(&o.stderr).contains("ceiling"),
        "expected a capped read"
    );
    let b = balance(d, "reader")?;
    assert_eq!((b.available, b.reserved, b.postings), (80, 0, 5));
    Ok(())
}
#[then("the reader seeds its cached ciphertext to a second paying viewer")]
fn seed(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let root = load::<Child>(&d.join("share"))?.share.root.to_string();
    ok(
        d,
        &[
            "swarm",
            "init",
            "seed",
            "--capacity",
            "4096",
            "--period-seconds",
            "3600",
            "--installment",
            "0",
            "--credits-per-kib",
            "2",
        ],
    )?;
    for h in ["alice", "bob", "carol"] {
        ok(
            d,
            &[
                "swarm",
                "enroll",
                "network",
                &format!("{h}/offer.json"),
                "seed/offer.json",
                "jo",
            ],
        )?;
    }
    ok(
        d,
        &[
            "swarm",
            "enroll",
            "network",
            "seed/offer.json",
            "reader",
            "jo",
            "alice/offer.json",
            "bob/offer.json",
            "carol/offer.json",
        ],
    )?;
    ok(d, &["swarm", "join", "network", "seed", "alice/offer.json"])?;
    fs::write(d.join("seed-list"), &root)?;
    ok(
        d,
        &[
            "swarm",
            "agree",
            "seed/offer.json",
            "network/wallets/reader.json",
            &root,
            "viewer-session/blocks",
            "seed-list",
            "seed-term",
        ],
    )?;
    ok(
        d,
        &[
            "swarm",
            "place",
            "network",
            "seed/offer.json",
            "network/wallets/reader.json",
            "seed-term",
            "viewer-session/blocks",
            "seed-receipt",
        ],
    )?;
    ok(
        d,
        &["swarm", "permit", "network", "seed", "seed-term", "jo"],
    )?;
    ok(
        d,
        &[
            "swarm",
            "announce",
            "network",
            "seed",
            "alice/offer.json",
            &root,
            "--block",
        ],
    )?;
    // An empty range still authenticates the encrypted index. Only this new
    // household permits Jo to retrieve it.
    let o = ok(
        d,
        &[
            "swarm",
            "read",
            "network",
            "network/wallets/jo.json",
            "seed/offer.json",
            "share",
            "second-session",
            "--isolated-fallback",
            "--cap",
            "8",
            "--length",
            "0",
        ],
    )?;
    assert!(o.stdout.is_empty());
    assert_eq!(balance(d, "seed/offer.json")?.available, 8);
    Ok(())
}

#[given("an admitted viewer with eight credits and a four-credit index offer")]
fn index_offer(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let (root, _) = fixture(w, &[("home", "4096")])?;
    ok(
        d,
        &[
            "swarm",
            "enroll",
            "network",
            "home/offer.json",
            "home/offer.json",
        ],
    )?;
    agree(
        d,
        "home",
        "mira",
        "custody",
        &root,
        std::slice::from_ref(&root),
    )?;
    let out = place(d, "home", "mira", "custody")?;
    ensure!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    ok(
        d,
        &["swarm", "permit", "network", "home", "custody", "reader"],
    )?;
    ok(
        d,
        &[
            "swarm",
            "announce",
            "network",
            "home",
            "home/offer.json",
            &root,
        ],
    )?;
    ok(d, &["swarm", "issue", "network", "reader", "8"])?;
    Ok(())
}
fn open_index(d: &Path, session: &str) -> Result<Output> {
    call(
        d,
        &[
            "swarm",
            "read",
            "network",
            "network/wallets/reader.json",
            "home/offer.json",
            "share",
            session,
            "--length",
            "0",
            "--cap",
            "4",
        ],
    )
}
#[when("a conflicting ciphertext cache prevents verification after dispatch")]
fn cache_failure(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let root = load::<Child>(&d.join("share"))?.share.root;
    fs::create_dir_all(d.join("uncertain/blocks"))?;
    fs::write(
        d.join("uncertain/blocks").join(root.to_string()),
        [0u8; 4096],
    )?;
    let out = open_index(d, "uncertain")?;
    ensure!(
        !out.status.success()
            && String::from_utf8_lossy(&out.stderr).contains("wrong stored address"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    fs::remove_file(d.join("uncertain/blocks").join(root.to_string()))?;
    Ok(())
}
#[then("restart exposes four reserved credits and sends no second request for the uncertain order")]
fn uncertain_retry(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let out = open_index(d, "uncertain")?;
    let log = String::from_utf8_lossy(&out.stderr);
    ensure!(
        !out.status.success()
            && log.contains("uncertain dispatch")
            && log.contains("\"dispatches\":0"),
        "{log}"
    );
    let s: serde_json::Value =
        serde_json::from_slice(&ok(d, &["swarm", "spending", "uncertain"])?.stdout)?;
    assert_eq!(s["transfers"][0]["state"], "dispatch uncertain");
    let b = balance(d, "reader")?;
    assert_eq!((b.available, b.reserved, b.postings), (4, 4, 0));
    assert_eq!(balance(d, "home/offer.json")?.available, 0);
    Ok(())
}
#[then(
    "a separately authorized order earns its own four credits while the first remains unacknowledged"
)]
fn explicit_retry(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let out = open_index(d, "approved-retry")?;
    ensure!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let b = balance(d, "reader")?;
    assert_eq!((b.available, b.reserved, b.postings), (0, 4, 1));
    assert_eq!(balance(d, "home/offer.json")?.available, 4);
    // A real viewer signature over an unrelated dispatch cannot match this provider's filing.
    let root = load::<Child>(&d.join("share"))?.share.root;
    let events = d.join("approved-retry/orders").join(root.to_string());
    let mut evidence = None;
    for f in events.read_dir()? {
        let path = f?.path();
        if path.extension().is_some_and(|e| e == "json") {
            let event: serde_json::Value = load(&path)?;
            if let Some(e) = event.get("Verified") {
                evidence = Some(serde_json::from_value::<swarm::delivery::Evidence>(
                    e.clone(),
                )?);
            }
        }
    }
    let mut e = evidence.context("missing acknowledged filing")?;
    let lab = trust_internet::lab::Lab::open(&d.join("network"))?;
    e.ack = lab.wallet("reader")?.sign(swarm::delivery::Ack {
        dispatch: root,
        item: e.dispatch.body.item,
    })?;
    assert!(e.clear(&lab).is_err());
    Ok(())
}
#[given("a publisher can afford only the first of two twelve-credit installments")]
fn batch_funding(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let (root, _) = fixture(w, &[])?;
    ok(
        d,
        &[
            "swarm",
            "init",
            "home",
            "--capacity",
            "4096",
            "--period-seconds",
            "12",
            "--installment",
            "12",
            "--credits-per-kib",
            "1",
        ],
    )?;
    ok(
        d,
        &[
            "swarm",
            "enroll",
            "network",
            "home/offer.json",
            "reader",
            "observer",
        ],
    )?;
    ok(d, &["swarm", "issue", "network", "reader", "12"])?;
    fs::write(d.join("one-block"), &root)?;
    ok(
        d,
        &[
            "swarm",
            "agree",
            "home/offer.json",
            "network/wallets/reader.json",
            &root,
            "blocks",
            "one-block",
            "--periods",
            "2",
            "term",
        ],
    )?;
    let out = place(d, "home", "reader", "term")?;
    ensure!(
        !out.status.success()
            && String::from_utf8_lossy(&out.stderr).contains("insufficient available"),
        "expected funding rejection"
    );
    let b = balance(d, "reader")?;
    assert_eq!((b.available, b.reserved), (12, 0));
    Ok(())
}
#[when("the publisher tops up and the first audit cannot reach the provider")]
fn inconclusive(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    ok(d, &["swarm", "issue", "network", "reader", "12"])?;
    let out = place(d, "home", "reader", "term")?;
    ensure!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    fs::rename(d.join("home/wallet.json"), d.join("offline-key"))?;
    let out = ok(
        d,
        &[
            "swarm",
            "audit-retention",
            "network",
            "home/offer.json",
            "term",
            "term-receipt",
            "0",
            "first",
        ],
    )?;
    assert_eq!(
        serde_json::from_slice::<String>(&out.stdout)?,
        "Inconclusive"
    );
    fs::rename(d.join("offline-key"), d.join("home/wallet.json"))?;
    let early = call(
        d,
        &[
            "swarm",
            "settle-retention",
            "network",
            "home/offer.json",
            "term",
            "term-receipt",
            "first",
            "early",
        ],
    )?;
    ensure!(
        !early.status.success() && String::from_utf8_lossy(&early.stderr).contains("still open"),
        "premature payment"
    );
    Ok(())
}
fn wait_until(t: u64) -> Result<()> {
    while trust_internet::sharing::now()? < t {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Ok(())
}
#[then("only that installment is held while the second period passes its audit")]
fn second_audit(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let a: Signed<swarm::custody::Agreement> = load(&d.join("term"))?;
    wait_until(a.body.start + 12)?;
    let out = ok(
        d,
        &[
            "swarm",
            "audit-retention",
            "network",
            "home/offer.json",
            "term",
            "term-receipt",
            "1",
            "second",
        ],
    )?;
    assert_eq!(serde_json::from_slice::<String>(&out.stdout)?, "Passed");
    ok(
        d,
        &[
            "swarm",
            "settle-retention",
            "network",
            "home/offer.json",
            "term",
            "term-receipt",
            "first",
            "hold",
        ],
    )?;
    Ok(())
}
#[then("an arbitration award and the second installment each post once")]
fn installments_post(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    for _ in 0..2 {
        ok(
            d,
            &[
                "swarm",
                "resolve-retention",
                "network",
                "hold",
                "pay",
                "award",
            ],
        )?;
    }
    assert_eq!(balance(d, "home/offer.json")?.available, 12);
    let a: Signed<swarm::custody::Agreement> = load(&d.join("term"))?;
    wait_until(a.body.end)?;
    for _ in 0..2 {
        ok(
            d,
            &[
                "swarm",
                "settle-retention",
                "network",
                "home/offer.json",
                "term",
                "term-receipt",
                "second",
                "second-posting",
            ],
        )?;
    }
    assert_eq!(balance(d, "home/offer.json")?.available, 24);
    let b = balance(d, "reader")?;
    assert_eq!((b.available, b.reserved, b.postings), (0, 0, 2));
    Ok(())
}

#[given("an unfinished historical custody journal with a priced offer and no funding record")]
fn historic(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let (root, items) = fixture(w, &[("old", "8192")])?;
    agree(d, "old", "mira", "old-term", &root, &items[..2])?;
    let a: Signed<swarm::custody::Agreement> = load(&d.join("old-term"))?;
    fs::create_dir_all(d.join("old/custody"))?;
    fs::write(
        d.join("old/custody/00000000000000000001.json"),
        serde_json::to_vec(&serde_json::json!({"Accepted":a}))?,
    )?;
    Ok(())
}
#[when("the publisher resumes and replays the original placement")]
fn replay_historic(w: &mut World) -> Result<()> {
    for _ in 0..2 {
        let r = place(&w.temp.0, "old", "mira", "old-term")?;
        ensure!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    }
    Ok(())
}
#[then("the provider returns its historical receipt format and creates no installment")]
fn historical_receipt(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    let r: serde_json::Value = load(&d.join("old-term-receipt"))?;
    assert!(r["body"].get("prepayment").is_none());
    let r: Signed<swarm::custody::UploadReceipt> = serde_json::from_value(r)?;
    r.verify(swarm::offer(&d.join("old/offer.json"))?.issuer)?;
    let b = balance(d, "mira")?;
    assert_eq!((b.available, b.reserved, b.postings), (1000000, 0, 0));
    Ok(())
}

#[then("the seed operator buys a block with the credits it earned")]
fn operator_spends(w: &mut World) -> Result<()> {
    let d = &w.temp.0;
    ok(d, &["swarm", "admit-payer", "network", "seed/offer.json"])?;
    for h in ["alice", "bob", "carol"] {
        ok(
            d,
            &[
                "swarm",
                "permit",
                "network",
                h,
                &format!("{h}-term"),
                "seed/offer.json",
            ],
        )?;
    }
    ok(
        d,
        &[
            "swarm",
            "read",
            "network",
            "seed/wallet.json",
            "alice/offer.json",
            "share",
            "operator-session",
            "--cap",
            "4",
            "--length",
            "0",
        ],
    )?;
    let b = balance(d, "seed/offer.json")?;
    assert_eq!((b.available, b.reserved, b.postings), (4, 0, 1));
    Ok(())
}
