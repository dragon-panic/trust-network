use super::*;
use trust_tests::{media::indexed::Draft, payment::Balance};

fn balance(r: &Run<'_>, who: &str) -> Result<Balance> {
    Ok(serde_json::from_slice(
        &r.ok(crate::share_bin(), &["swarm", "balance", "village", who])?
            .stdout,
    )?)
}

fn offer(r: &Run<'_>, providers: &[&str]) -> Result<Output> {
    let mut args = vec![
        "offer".to_string(),
        "village".into(),
        "staging".into(),
        "access".into(),
        "--credits".into(),
        "100".into(),
    ];
    for p in providers {
        args.extend([
            "--custody".into(),
            format!("{p}/offer.json"),
            format!("{p}.agreement"),
            format!("{p}.receipt"),
        ]);
    }
    r.cmd(
        crate::kerux_bin(),
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    )
}

#[given("three households with funded overlapping custody of an indexed film")]
fn custody(w: &mut World) -> Result<()> {
    super::published(w)?;
    let r = Run(&w.temp.0);
    r.ok(
        crate::kerux_bin(),
        &[
            "index",
            "village/wallets/mira.json",
            "source/film.m3u8",
            "Night screening",
            "staging",
            "indexed",
        ],
    )?;
    let draft: Draft = load(&w.temp.0.join("staging/draft.json"))?;
    r.ok(
        crate::share_bin(),
        &["swarm", "issue", "village", "jo", "10000"],
    )?;
    for (i, p) in ["alice", "bob", "carol"].iter().enumerate() {
        r.ok(
            crate::share_bin(),
            &[
                "swarm",
                "init",
                p,
                "--capacity",
                "1048576",
                "--period-seconds",
                "600",
                "--installment",
                "12",
                "--credits-per-kib",
                "1",
            ],
        )?;
        let host = format!("{p}/offer.json");
        r.ok(
            crate::share_bin(),
            &[
                "swarm", "enroll", "village", &host, "mira", "jo", "reader", "observer",
            ],
        )?;
        let inventory = draft
            .data
            .iter()
            .enumerate()
            .filter(|(idx, _)| idx % 3 != i)
            .map(|(_, a)| a)
            .chain(&draft.index)
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n");
        fs::write(w.temp.0.join("inventory"), inventory)?;
        let agreement = format!("{p}.agreement");
        r.ok(
            crate::share_bin(),
            &[
                "swarm",
                "agree",
                &host,
                "village/wallets/mira.json",
                &draft.child.share.root.to_string(),
                "staging/blocks",
                "inventory",
                &agreement,
            ],
        )?;
        r.ok(
            crate::share_bin(),
            &[
                "swarm",
                "place",
                "village",
                &host,
                "village/wallets/mira.json",
                &agreement,
                "staging/blocks",
                &format!("{p}.receipt"),
            ],
        )?;
    }
    let short = offer(&r, &["alice", "bob", "bob"])?;
    ensure!(
        !short.status.success() && !w.temp.0.join("access").exists(),
        "repeated host accepted"
    );
    let complete = offer(&r, &["alice", "bob", "carol"])?;
    ensure!(
        complete.status.success(),
        "{}",
        String::from_utf8_lossy(&complete.stderr)
    );
    Ok(())
}

fn buy(r: &Run<'_>, limit: &str) -> Result<Output> {
    r.cmd(
        crate::kerux_bin(),
        &[
            "buy",
            "village",
            "village/wallets/jo.json",
            "access",
            "member",
            "--max-credits",
            limit,
        ],
    )
}

#[when("the key service is unavailable between membership posting and activation")]
fn interrupted(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    assert!(!buy(&r, "99")?.status.success());
    assert_eq!(balance(&r, "jo")?.available, 10000);
    for file in [
        "village/wallets/collection.json",
        "village/wallets/mira.json",
        "staging",
    ] {
        let path = w.temp.0.join(file);
        fs::rename(&path, path.with_extension("offline"))?;
    }
    let result = buy(&r, "100")?;
    ensure!(!result.status.success() && !w.temp.0.join("member").exists());
    let jo = balance(&r, "jo")?;
    assert_eq!((jo.available, jo.reserved), (9900, 0));
    Ok(())
}

#[then("Jo recovers one paid membership and its indexed share with Mira offline")]
fn recovered(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let dir = w.temp.0.join("village/wallets");
    fs::rename(dir.join("collection.offline"), dir.join("collection.json"))?;
    let first = buy(&r, "100")?;
    ensure!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let pass = r.read("member")?;
    fs::remove_file(w.temp.0.join("member"))?;
    assert!(buy(&r, "100")?.status.success());
    assert_eq!(pass, r.read("member")?);
    assert_eq!(balance(&r, "jo")?.available, 9900);
    assert_eq!(balance(&r, "mira")?.available, 1_000_000 - 36 + 100);
    let request = |wallet: &str| {
        r.cmd(
            crate::kerux_bin(),
            &["member-share", "village", wallet, "member", "private"],
        )
    };
    assert!(!request("village/wallets/reader.json")?.status.success());
    assert!(!w.temp.0.join("private").exists());
    let response = request("village/wallets/jo.json")?;
    ensure!(
        response.status.success(),
        "{}",
        String::from_utf8_lossy(&response.stderr)
    );
    assert_eq!(r.read("private")?, r.read("staging.offline/share.json")?);
    Ok(())
}

fn screen(r: &Run<'_>, session: &str, cap: &str, opts: &[&str]) -> Result<Output> {
    let mut args = vec![
        "screen",
        "village",
        "village/wallets/jo.json",
        "member",
        "indexed",
        "alice/offer.json",
        session,
        "--cap",
        cap,
    ];
    args.extend_from_slice(opts);
    r.cmd(crate::kerux_bin(), &args)
}

#[when("Jo starts the film and loses a household and the studio")]
fn begin(w: &mut World) -> Result<()> {
    ready(w)?;
    let r = Run(&w.temp.0);
    let start = screen(
        &r,
        "session",
        "1024",
        &["--count", "1", "--output", "paid.webm"],
    )?;
    ensure!(
        start.status.success(),
        "{}",
        String::from_utf8_lossy(&start.stderr)
    );
    assert_eq!(r.read("paid.webm")?, r.read("source/cut-00.webm")?);
    assert_eq!(balance(&r, "jo")?.available, 9900 - 512);
    for file in ["village/wallets/mira.json", "staging", "bob/wallet.json"] {
        let path = w.temp.0.join(file);
        fs::rename(&path, path.with_extension("offline"))?;
    }
    // The same viewer cannot reset the agreed cap by starting another process.
    assert!(!screen(&r, "other", "2048", &[])?.status.success());
    assert_eq!(balance(&r, "jo")?.available, 9900 - 512);
    Ok(())
}

fn ready(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let draft: Draft = load(&w.temp.0.join("staging/draft.json"))?;
    let root = draft.child.share.root.to_string();
    for name in ["alice", "bob", "carol"] {
        r.ok(
            crate::share_bin(),
            &[
                "swarm",
                "enroll",
                "village",
                &format!("{name}/offer.json"),
                "alice/offer.json",
                "bob/offer.json",
                "carol/offer.json",
            ],
        )?;
        if name != "alice" {
            r.ok(
                crate::share_bin(),
                &["swarm", "join", "village", name, "alice/offer.json"],
            )?;
        }
    }
    for name in ["alice", "bob", "carol"] {
        r.ok(
            crate::share_bin(),
            &[
                "swarm",
                "permit",
                "village",
                name,
                &format!("{name}.agreement"),
                "jo",
            ],
        )?;
        r.ok(
            crate::share_bin(),
            &[
                "swarm",
                "announce",
                "village",
                name,
                "alice/offer.json",
                &root,
            ],
        )?;
    }
    let purchase = buy(&r, "100")?;
    ensure!(
        purchase.status.success(),
        "{}",
        String::from_utf8_lossy(&purchase.stderr)
    );
    Ok(())
}

#[then("Jo finishes the exact cut and replay adds no membership or delivery charge")]
fn finish(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let resumed = screen(
        &r,
        "session",
        "1024",
        &["--resume", "--output", "paid.webm"],
    )?;
    ensure!(
        resumed.status.success(),
        "{}",
        String::from_utf8_lossy(&resumed.stderr)
    );
    assert_eq!(r.read("paid.webm")?, r.full()?);
    let bill = || -> Result<Value> {
        Ok(serde_json::from_slice(
            &r.ok(
                crate::kerux_bin(),
                &["bill", "village", "village/wallets/jo.json", "member"],
            )?
            .stdout,
        )?)
    };
    let before = bill()?;
    assert_eq!(before["membership"]["body"]["paid"], 100);
    let usage = &before["delivery"]["body"];
    assert_eq!(usage["posted"], 1024);
    assert_eq!(usage["reserved"], 0);
    assert_eq!(usage["unused"], 0);
    assert!(!screen(&r, "other", "1024", &[])?.status.success());
    let replay = screen(&r, "session", "1024", &[])?;
    ensure!(
        replay.status.success(),
        "{}",
        String::from_utf8_lossy(&replay.stderr)
    );
    assert_eq!(replay.stdout, r.full()?);
    let stats: Value = serde_json::from_slice(&replay.stderr)?;
    assert_eq!(stats["network"]["dispatches"], 0);
    assert_eq!(bill()?, before);
    assert_eq!(balance(&r, "jo")?.available, 9900 - 1024);
    let mut payouts = 0;
    for name in ["alice", "bob", "carol"] {
        payouts += balance(&r, &format!("{name}/offer.json"))?.available;
    }
    assert_eq!(payouts, 1024);
    Ok(())
}

fn spending(r: &Run<'_>) -> Result<Value> {
    Ok(serde_json::from_slice(
        &r.ok(crate::share_bin(), &["swarm", "spending", "session"])?
            .stdout,
    )?)
}
fn statement(r: &Run<'_>) -> Result<Value> {
    Ok(serde_json::from_slice(
        &r.ok(
            crate::kerux_bin(),
            &["bill", "village", "village/wallets/jo.json", "member"],
        )?
        .stdout,
    )?)
}
fn exposure(r: &Run<'_>, node: &str) -> Result<Value> {
    Ok(serde_json::from_slice(
        &r.ok(crate::share_bin(), &["swarm", "exposure", node])?
            .stdout,
    )?)
}
const HOSTS: [&str; 3] = ["alice", "bob", "carol"];

#[when("a failed cache write leaves one household at its acknowledgment limit")]
fn uncertain(w: &mut World) -> Result<()> {
    ready(w)?;
    let r = Run(&w.temp.0);
    let draft: Draft = load(&r.0.join("staging/draft.json"))?;
    for host in HOSTS {
        r.ok(
            crate::share_bin(),
            &["swarm", "exposure", host, "--bytes", "262144"],
        )?;
    }
    fs::create_dir_all(r.0.join("session/blocks"))?;
    let path =
        r.0.join("session/blocks")
            .join(draft.child.share.root.to_string());
    fs::write(&path, [0u8; 262144])?;
    let stopped = screen(&r, "session", "1280", &["--count", "1"])?;
    ensure!(
        !stopped.status.success()
            && String::from_utf8_lossy(&stopped.stderr).contains("wrong stored address"),
        "{}",
        String::from_utf8_lossy(&stopped.stderr)
    );
    fs::remove_file(path)?;
    assert_eq!(balance(&r, "jo")?.reserved, 256);
    let mut outstanding = 0;
    for host in HOSTS {
        let info = exposure(&r, host)?;
        outstanding += info["outstanding_bytes"].as_u64().unwrap();
        assert_eq!(balance(&r, &format!("{host}/offer.json"))?.available, 0);
    }
    assert_eq!(outstanding, 262144);
    Ok(())
}

#[then("a restart cannot spend again until Jo names the uncertain request")]
fn confirm(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let before = spending(&r)?;
    assert_eq!(before["transfers"][0]["state"], "dispatch uncertain");
    for opts in [
        vec![],
        vec![
            "--replace-order",
            "0000000000000000000000000000000000000000000000000000000000000000",
        ],
    ] {
        let refused = screen(&r, "session", "1280", &opts)?;
        ensure!(
            !refused.status.success()
                && String::from_utf8_lossy(&refused.stderr).contains("uncertain dispatch")
        );
        assert_eq!(spending(&r)?, before);
    }
    // Only the host awaiting a receipt remains enabled. It must refuse
    // even a fresh order before the player reserves anything else.
    for host in HOSTS {
        if exposure(&r, host)?["outstanding_bytes"] == 0 {
            r.ok(
                crate::share_bin(),
                &["swarm", "exposure", host, "--bytes", "0"],
            )?;
        }
    }
    let request = before["transfers"][0]["request"].as_str().unwrap();
    let refused = screen(&r, "session", "1280", &["--replace-order", request])?;
    ensure!(
        !refused.status.success()
            && String::from_utf8_lossy(&refused.stderr).contains("no authorized delivery")
    );
    assert_eq!(spending(&r)?, before);
    for host in HOSTS {
        r.ok(
            crate::share_bin(),
            &["swarm", "exposure", host, "--bytes", "262144"],
        )?;
    }
    Ok(())
}

#[when("the clearer posts the replacement but its reply disappears")]
fn lost_post(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let before = spending(&r)?;
    let request = before["transfers"][0]["request"].as_str().unwrap();
    let script = concat!(
        concat!(env!("CARGO_MANIFEST_DIR"), "/.."),
        "/experiments/kerux/kerux-link.py"
    );
    let lost = screen(
        &r,
        "session",
        "1280",
        &[
            "--replace-order",
            request,
            "--count",
            "1",
            "--",
            "python3",
            script,
            "--drop-role",
            "clearer",
            "village/attachment.json",
            crate::share_bin(),
            "serve",
            "village",
        ],
    )?;
    assert!(!lost.status.success());
    let after = spending(&r)?;
    let attempts = after["transfers"].as_array().unwrap();
    assert_eq!(attempts.len(), 2);
    assert_ne!(attempts[0]["request"], attempts[1]["request"]);
    assert_eq!(attempts[1]["state"], "verified");
    assert_eq!(attempts[1]["acknowledgment_pending"], false);
    let bill = statement(&r)?;
    assert_eq!(bill["delivery"]["body"]["posted"], 256);
    let posted = bill["lines"]["body"]["orders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| !row["posting"].is_null())
        .unwrap();
    fs::write(
        r.0.join("first-posting"),
        serde_json::to_vec(&posted["posting"])?,
    )?;
    Ok(())
}

#[then("replay recovers the same paid order and leaves the original fee reserved")]
fn replay_post(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let before = statement(&r)?;
    fs::rename(
        r.0.join("village/wallets/collection.json"),
        r.0.join("key-offline"),
    )?;
    for _ in 0..2 {
        let report: Value = serde_json::from_slice(
            &r.ok(
                crate::kerux_bin(),
                &[
                    "reconcile-screen",
                    "village",
                    "village/wallets/jo.json",
                    "session",
                ],
            )?
            .stdout,
        )?;
        assert_eq!(report["spending"]["posted"], 256);
        assert_eq!(report["spending"]["allocated"], 512);
        assert_eq!(report["spending"]["verified_bytes"], 262144);
        assert_eq!(statement(&r)?, before);
    }
    fs::rename(
        r.0.join("key-offline"),
        r.0.join("village/wallets/collection.json"),
    )?;
    let replay = screen(
        &r,
        "session",
        "1280",
        &["--count", "1", "--output", "paid.webm"],
    )?;
    ensure!(
        replay.status.success(),
        "{}",
        String::from_utf8_lossy(&replay.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&replay.stderr)?["network"]["dispatches"],
        1
    );
    let posted: Value = load(&r.0.join("first-posting"))?;
    let log = spending(&r)?;
    assert!(
        log["transfers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["posting"] == posted)
    );
    assert_eq!(balance(&r, "jo")?.reserved, 256);
    assert_eq!(log["posted"], 512);
    assert_eq!(r.read("paid.webm")?, r.read("source/cut-00.webm")?);
    Ok(())
}

#[then("losing every copy of the last block identifies it and preserves the playable prefix")]
fn lost_block(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let draft: Draft = load(&r.0.join("staging/draft.json"))?;
    let address = draft.data.last().unwrap().to_string();
    for host in HOSTS {
        let path = r.0.join(host).join("blocks").join(&address);
        if path.try_exists()? {
            fs::rename(path, r.0.join(format!("{host}.missing")))?;
        }
    }
    let resume = || {
        screen(
            &r,
            "session",
            "1280",
            &["--resume", "--output", "paid.webm"],
        )
    };
    let stopped = resume()?;
    ensure!(
        !stopped.status.success() && String::from_utf8_lossy(&stopped.stderr).contains(&address),
        "{}",
        String::from_utf8_lossy(&stopped.stderr)
    );
    let prefix = r.read("paid.webm")?;
    let status: Value = serde_json::from_slice(
        &r.ok(crate::kerux_bin(), &["screen-status", "session"])?
            .stdout,
    )?;
    assert!(
        status["progress"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["output_bytes"] == prefix.len())
    );
    assert!(prefix.len() >= r.read("source/cut-00.webm")?.len() && r.full()?.starts_with(&prefix));
    for host in HOSTS {
        let path = r.0.join(format!("{host}.missing"));
        if path.try_exists()? {
            fs::rename(path, r.0.join(host).join("blocks").join(&address))?;
        }
    }
    let done = resume()?;
    ensure!(
        done.status.success(),
        "{}",
        String::from_utf8_lossy(&done.stderr)
    );
    assert_eq!(r.read("paid.webm")?, r.full()?);
    let bill = statement(&r)?;
    let usage = &bill["delivery"]["body"];
    assert_eq!(usage["posted"], 1024);
    assert_eq!(usage["reserved"], 256);
    assert_eq!(usage["unused"], 0);
    assert_eq!(bill["lines"]["body"]["orders"].as_array().unwrap().len(), 5);
    Ok(())
}

#[when("Jo offers only his two cached blocks at two credits per KiB")]
fn seed(w: &mut World) -> Result<()> {
    ready(w)?;
    let r = Run(&w.temp.0);
    let prefix = screen(&r, "session", "1024", &["--count", "1"])?;
    ensure!(
        prefix.status.success(),
        "{}",
        String::from_utf8_lossy(&prefix.stderr)
    );
    assert_eq!(prefix.stdout, r.read("source/cut-00.webm")?);
    let draft: Draft = load(&r.0.join("staging/draft.json"))?;
    let root = draft.child.share.root.to_string();
    let attachment: Value = load(&r.0.join("village/attachment.json"))?;
    fs::write(
        r.0.join("payout"),
        serde_json::to_vec(&attachment["roles"]["jo"])?,
    )?;
    let inventory = format!("{}\n{}", root, draft.data[0]);
    fs::write(r.0.join("cached"), inventory)?;
    let seed = "seed/offer.json";
    let wallet = "village/wallets/jo.json";
    r.ok(
        crate::share_bin(),
        &[
            "swarm",
            "init",
            "seed",
            "--capacity",
            "524288",
            "--period-seconds",
            "600",
            "--installment",
            "0",
            "--credits-per-kib",
            "2",
            "--payout",
            "payout",
        ],
    )?;
    r.ok(
        crate::share_bin(),
        &["swarm", "enroll", "village", seed, seed, "jo", "reader"],
    )?;
    r.ok(
        crate::share_bin(),
        &["swarm", "exposure", "seed", "--bytes", "262144"],
    )?;
    r.ok(
        crate::share_bin(),
        &[
            "swarm",
            "agree",
            seed,
            wallet,
            &root,
            "session/blocks",
            "cached",
            "seed.agreement",
        ],
    )?;
    r.ok(
        crate::share_bin(),
        &[
            "swarm",
            "place",
            "village",
            seed,
            wallet,
            "seed.agreement",
            "session/blocks",
            "seed.receipt",
        ],
    )?;
    r.ok(
        crate::share_bin(),
        &["swarm", "announce", "village", "seed", seed, &root],
    )?;
    Ok(())
}

#[then("a second member needs his permit and pays Jo without increasing his delivery limit")]
fn earn(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let before = statement(&r)?;
    let available = balance(&r, "jo")?.available;
    let reader = "village/wallets/reader.json";
    r.ok(
        crate::share_bin(),
        &["swarm", "issue", "village", "reader", "2000"],
    )?;
    r.ok(
        crate::kerux_bin(),
        &[
            "buy",
            "village",
            reader,
            "access",
            "second",
            "--max-credits",
            "100",
        ],
    )?;
    let args = [
        "screen",
        "village",
        reader,
        "second",
        "indexed",
        "seed/offer.json",
        "second-session",
        "--cap",
        "1024",
        "--count",
        "1",
    ];
    let refused = r.cmd(crate::kerux_bin(), &args)?;
    ensure!(
        !refused.status.success()
            && String::from_utf8_lossy(&refused.stderr).contains("no authorized delivery"),
        "{}",
        String::from_utf8_lossy(&refused.stderr)
    );
    assert_eq!(exposure(&r, "seed")?["dispatches"], 0);
    assert_eq!(balance(&r, "reader")?.available, 1900);
    r.ok(
        crate::share_bin(),
        &[
            "swarm",
            "permit",
            "village",
            "seed",
            "seed.agreement",
            "reader",
        ],
    )?;
    // A 512-credit offer exceeds this explicit range limit by one credit.
    let too_much = r.cmd(
        crate::share_bin(),
        &[
            "swarm",
            "read",
            "village",
            reader,
            "seed/offer.json",
            "staging/share.json",
            "too-costly",
            "--cap",
            "511",
            "--length",
            "1",
        ],
    )?;
    ensure!(
        !too_much.status.success()
            && String::from_utf8_lossy(&too_much.stderr).contains("fee ceiling"),
        "{}",
        String::from_utf8_lossy(&too_much.stderr)
    );
    assert_eq!(exposure(&r, "seed")?["dispatches"], 0);
    assert_eq!(balance(&r, "reader")?.available, 1900);
    for _ in 0..2 {
        assert_eq!(
            r.ok(crate::kerux_bin(), &args)?.stdout,
            r.read("source/cut-00.webm")?
        );
    }
    let report = exposure(&r, "seed")?;
    assert_eq!(report["dispatches"], 2);
    assert_eq!(report["outstanding_bytes"], 0);
    assert_eq!(balance(&r, "reader")?.available, 1900 - 1024);
    assert_eq!(balance(&r, "jo")?.available, available + 1024);
    let after = statement(&r)?;
    assert_eq!(before["delivery"], after["delivery"]);
    assert_eq!(before["membership"], after["membership"]);
    let earnings = after["lines"]["body"]["earnings"].as_array().unwrap();
    assert_eq!(earnings.len(), 2);
    let second: Value = serde_json::from_slice(
        &r.ok(crate::kerux_bin(), &["bill", "village", reader, "second"])?
            .stdout,
    )?;
    for posting in earnings {
        assert_eq!(posting["body"]["paid"], 512);
        assert!(
            second["lines"]["body"]["orders"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["posting"] == *posting)
        );
    }
    Ok(())
}

#[when("the bootstrap household leaves after the index and Carol begins advertising")]
fn change_hosts(w: &mut World) -> Result<()> {
    ready(w)?;
    let r = Run(&w.temp.0);
    let draft: Draft = load(&r.0.join("staging/draft.json"))?;
    let root = draft.child.share.root.to_string();
    r.ok(
        crate::share_bin(),
        &[
            "swarm",
            "announce",
            "village",
            "carol",
            "alice/offer.json",
            &root,
            "--withdraw",
        ],
    )?;
    r.ok(
        crate::share_bin(),
        &["swarm", "exposure", "bob", "--bytes", "0"],
    )?;
    // The first filing can start only after the index is verified locally.
    fs::write(
        r.0.join("handoff.sh"),
        r#"set -eu
if test -f alice/wallet.json; then
    "$1" swarm announce village carol alice/offer.json "$2" </dev/null >/dev/null
    mv alice/wallet.json alice/offline
fi
exec "$1" serve village
"#,
    )?;
    let result = screen(
        &r,
        "session",
        "512",
        &[
            "--count",
            "1",
            "--",
            "sh",
            "handoff.sh",
            crate::share_bin(),
            &root,
        ],
    )?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(result.stdout, r.read("source/cut-00.webm")?);
    Ok(())
}
#[then("Jo finds Carol through a surviving tracker without restarting or buying the index twice")]
fn refreshed(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    assert_eq!(balance(&r, "alice/offer.json")?.available, 256);
    assert_eq!(balance(&r, "carol/offer.json")?.available, 256);
    assert_eq!(balance(&r, "bob/offer.json")?.available, 0);
    assert_eq!(spending(&r)?["transfers"].as_array().unwrap().len(), 2);
    Ok(())
}
