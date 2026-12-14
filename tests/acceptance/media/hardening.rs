use super::{
    Account, Archive, Command, Context, Edition, Lab, Output, Result, Run, Signed, Value, World,
    dispatch_root, ensure, fs, load, root_order, then, when,
};

#[when("the viewer loses the only funded dispatch before signing a receipt")]
fn lost_dispatch(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let n = Lab::open(&w.temp.0.join("village"))?;
    let edition: Signed<Edition> = load(&w.temp.0.join("edition"))?;
    let root_file = n
        .providers
        .join(n.wallet("archive")?.id().to_string())
        .join("archive/blocks")
        .join(edition.body.root.to_string());
    r.admit(&fs::metadata(root_file)?.len().to_string())?;
    r.open("catalog-a")?;
    let result = r.lose_message(
        vec![
            "play",
            "listing",
            "pass",
            "receipts",
            "village/attachment.json",
            "village/wallets/reader.json",
        ],
        "archive",
        "--drop-reply",
        1,
    )?;
    assert!(result.stdout.is_empty());
    Ok(())
}

#[then(
    "after restart clearing accrues zero and the archive refuses a fresh order for lack of funds"
)]
fn lost_balance(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let n = Lab::open(&w.temp.0.join("village"))?;
    let pass: trust_tests::media::meter::Pass = load(&w.temp.0.join("pass"))?;
    let funded = pass.terms.body.allowance;
    assert!(funded > 0);
    assert_eq!(r.traffic()?, funded);
    let account = r.account()?.body;
    assert_eq!((account.matched_bytes, account.accrued_picodollars), (0, 0));
    assert_eq!(account.remaining_bytes, funded);
    let status = r.status()?;
    assert_eq!(
        (
            status.archive.body.dispatched_bytes,
            status.archive.body.spendable_bytes
        ),
        (funded, 0)
    );
    assert_eq!(
        (
            status.locally_acknowledged_bytes,
            status.clearing.body.accrued_picodollars
        ),
        (0, 0)
    );
    let denied_retry = r.play("village/wallets/reader.json", &[])?;
    ensure!(
        !denied_retry.status.success()
            && String::from_utf8_lossy(&denied_retry.stderr).contains("unacknowledged order")
    );
    let denied = dispatch_root(&n, &root_order(&n, &pass)?)
        .err()
        .context("exhausted allowance accepted a new order")?;
    ensure!(denied.to_string().contains("byte limit"), "{denied}");
    assert_eq!(r.traffic()?, funded);
    Ok(())
}

#[then("the archive can file its dispatch twice with the viewer offline and no fee accrues")]
fn archive_files_alone(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let viewer = w.temp.0.join("village/wallets/reader.json");
    let offline = w.temp.0.join("offline-reader");
    fs::rename(&viewer, &offline)?;
    let pass = w.temp.0.join("pass");
    let offline_pass = w.temp.0.join("offline-pass");
    fs::rename(&pass, &offline_pass)?;
    let file = || {
        r.ok(
            crate::kerux_bin(),
            &[
                "file-dispatches",
                "village",
                "--",
                crate::share_bin(),
                "serve",
                "village",
            ],
        )
    };
    let first = file()?.stdout;
    assert_eq!(first, file()?.stdout);
    let receipts: trust_tests::media::meter::DispatchFilings = serde_json::from_slice(&first)?;
    assert!(receipts.missing_legacy_orders.is_empty());
    assert_eq!(receipts.filed.len(), 1);
    receipts.filed[0].verify(
        Lab::open(&w.temp.0.join("village"))?
            .attachment
            .role("clearer")?,
    )?;
    fs::rename(offline, viewer)?;
    fs::rename(offline_pass, pass)?;
    assert_eq!(r.status()?.clearing.body.accrued_picodollars, 0);
    Ok(())
}

#[when(
    "the player crashes after verification, loses its first receipt filing, then loses the final clearing reply"
)]
fn clearing_loss(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.admit("2000000")?;
    r.open("catalog-a")?;
    use std::{io::Read, process::Stdio};
    let mut player = Command::new(crate::kerux_bin())
        .args([
            "play",
            "listing",
            "pass",
            "receipts",
            "village/attachment.json",
            "village/wallets/reader.json",
            "--count",
            "1",
            "--",
            crate::share_bin(),
            "serve",
            "village",
        ])
        .current_dir(&w.temp.0)
        .stdout(Stdio::piped())
        .spawn()?;
    // The first segment exceeds the pipe capacity. Its first output byte proves that
    // all its batches were verified and the receipts committed before the crash.
    let mut first = [0u8; 1];
    player
        .stdout
        .as_mut()
        .context("no player output")?
        .read_exact(&mut first)?;
    assert_eq!(first[0], r.read("source/cut-00.webm")?[0]);
    player.kill()?;
    ensure!(
        !player.wait()?.success(),
        "player exited before simulated crash"
    );
    let status = r.status()?;
    let bytes = status.archive.body.dispatched_bytes;
    assert!(bytes > 0);
    assert_eq!(status.locally_acknowledged_bytes, bytes);
    assert_eq!(status.archive.body.spendable_bytes, 2_000_000 - bytes);
    assert_eq!(status.clearing.body.matched_bytes, 0);
    let filings = fs::read_dir(w.temp.0.join("receipts"))?
        .collect::<std::io::Result<Vec<_>>>()?
        .iter()
        .filter(|entry| entry.path().extension().is_some_and(|x| x == "json"))
        .count();
    ensure!(filings > 0, "no verified receipts survived the crash");
    let filing = vec![
        "reconcile",
        "pass",
        "receipts",
        "village/attachment.json",
        "village/wallets/reader.json",
    ];
    r.lose_message(filing.clone(), "clearer", "--drop-request", 1)?;
    assert_eq!(r.status()?.clearing.body.matched_bytes, 0);
    r.lose_message(filing, "clearer", "--drop-reply", filings)?;
    Ok(())
}

#[then("the matched fee survives restart and replay changes neither fee nor spendable allowance")]
fn recovered_fee(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let status = r.status()?;
    let bytes = status.locally_acknowledged_bytes;
    assert!(bytes > 0);
    assert_eq!(status.clearing.body.matched_bytes, bytes);
    assert_eq!(status.clearing.body.accrued_picodollars, bytes * 10);
    assert_eq!(r.account()?.reference()?, status.clearing.reference()?);
    let after = r.status()?;
    assert_eq!(after.archive.body.spendable_bytes, 2_000_000 - bytes);
    assert_eq!(after.archive.body.dispatched_bytes, bytes);
    Ok(())
}

fn traffic_at(lab: &Lab, archive: &str) -> Result<u64> {
    Ok(Archive::at(&lab.providers, &lab.wallet(archive)?)
        .traffic()?
        .retrieval_bytes)
}

fn play_offer(r: &Run<'_>, pass: &str, wallet: &str, selection: &[&str]) -> Result<Output> {
    let mut args = vec![
        "play",
        "listing",
        pass,
        "receipts",
        "village/attachment.json",
        wallet,
    ];
    args.extend_from_slice(selection);
    args.extend_from_slice(&["--", crate::share_bin(), "serve", "village"]);
    r.cmd(crate::kerux_bin(), &args)
}

fn refused(result: Output, reason: &str) -> Result<()> {
    ensure!(
        !result.status.success()
            && result.stdout.is_empty()
            && String::from_utf8_lossy(&result.stderr).contains(reason),
        "expected refusal ({reason}), got {}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(())
}

#[when("the viewer finishes two segments and the first archive goes offline")]
fn archive_exit(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.open("catalog-a")?;
    r.admit("2000000")?;
    r.stats(&["--count", "2"], "first-half.webm")?;
    fs::rename(
        w.temp.0.join("village/wallets/archive.json"),
        w.temp.0.join("offline-archive"),
    )?;
    Ok(())
}

#[then("the second archive requires local custody and delivery permission")]
fn fallback_consent(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let replicate = ["replicate", "village", "edition"];
    ensure!(
        !r.cmd(crate::kerux_bin(), &replicate)?.status.success(),
        "replica accepted custody without capacity"
    );
    r.ok(
        crate::kerux_bin(),
        &[
            "capacity",
            "village",
            "mira",
            "--archive",
            "archive-b",
            "--bytes",
            "2000000",
        ],
    )?;
    r.ok(crate::kerux_bin(), &replicate)?;
    let lab = Lab::open(&w.temp.0.join("village"))?;
    let pass: trust_tests::media::meter::Pass = load(&w.temp.0.join("pass"))?;
    // A genuine clearing offer and a genuine membership still confer no authority
    // over the second host's delivery budget.
    let mut clearing_offer = pass.clone();
    let mut terms = pass.terms.body.clone();
    terms.session = trust_tests::crypto::Id::new()?;
    terms.providers = vec![lab.attachment.role("archive-b")?];
    clearing_offer.terms = lab.wallet("clearer")?.sign(terms)?;
    trust_tests::media::save(&w.temp.0.join("offer-only"), &clearing_offer)?;
    refused(
        play_offer(
            &r,
            "offer-only",
            "village/wallets/reader.json",
            &["--resume", "--max-picodollars", "20000000"],
        )?,
        "no delivery grant",
    )?;
    assert_eq!(traffic_at(&lab, "archive-b")?, 0);
    r.ok(
        crate::kerux_bin(),
        &[
            "admit",
            "village",
            "edition",
            "reader",
            "--archive",
            "archive-b",
            "--bytes",
            "1000000",
            "--picodollars-per-byte",
            "7",
            "fallback",
        ],
    )?;
    let second: trust_tests::media::meter::Pass = load(&w.temp.0.join("fallback"))?;
    assert_eq!(second.access, pass.access);
    assert_ne!(second.terms.reference()?, pass.terms.reference()?);
    Ok(())
}

#[then("the viewer refuses an unpriced or over-ceiling fallback before any dispatch")]
fn fallback_price(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let wallet = "village/wallets/reader.json";
    refused(
        play_offer(&r, "fallback", wallet, &["--resume"])?,
        "fallback archive requires",
    )?;
    refused(
        play_offer(
            &r,
            "fallback",
            wallet,
            &["--resume", "--max-picodollars", "6999999"],
        )?,
        "exceeds authorized cost ceiling",
    )?;
    assert_eq!(
        traffic_at(&Lab::open(&w.temp.0.join("village"))?, "archive-b")?,
        0
    );
    Ok(())
}

#[then(
    "within the ceiling the viewer resumes the same membership at segment two and reconstructs the edition"
)]
fn fallback_resume(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let result = play_offer(
        &r,
        "fallback",
        "village/wallets/reader.json",
        &["--resume", "--max-picodollars", "7000000"],
    )?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let mut film = r.read("first-half.webm")?;
    film.extend(result.stdout);
    ensure!(
        film == r.full()?,
        "resumed film differs from continuous WebM"
    );
    let invoice = r.ok(
        crate::kerux_bin(),
        &[
            "reconcile",
            "fallback",
            "receipts",
            "village/attachment.json",
            "village/wallets/reader.json",
            "--",
            crate::share_bin(),
            "serve",
            "village",
        ],
    )?;
    let charge: Signed<Account> = serde_json::from_slice(&invoice.stdout)?;
    let lab = Lab::open(&w.temp.0.join("village"))?;
    charge.verify(lab.attachment.role("clearer")?)?;
    assert_eq!(
        charge.body.accrued_picodollars,
        traffic_at(&lab, "archive-b")? * 7
    );
    assert!(charge.body.matched_bytes > 0);
    Ok(())
}

#[when("the viewer retains a receipt and rotates the signing key under the same identity")]
fn viewer_rotates(w: &mut World) -> Result<()> {
    use trust_tests::{crypto::Wallet, store::atomic_write};
    let r = Run(&w.temp.0);
    r.admit("2000000")?;
    r.open("catalog-a")?;
    r.stats(&["--count", "1"], "before-rotation.webm")?;
    let lab = Lab::open(&w.temp.0.join("village"))?;
    let old = lab.wallet("reader")?;
    let new = Wallet::for_id(old.id())?;
    atomic_write(&w.temp.0.join("new-wallet"), &serde_json::to_vec(&new)?)?;
    lab.rotate(&old, &new)?;
    Ok(())
}

#[then("only the new credential can introduce itself and refile the historical receipt")]
fn historical_filing(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let reconcile = |wallet: &str| {
        r.cmd(
            crate::kerux_bin(),
            &[
                "reconcile",
                "pass",
                "receipts",
                "village/attachment.json",
                wallet,
                "--",
                crate::share_bin(),
                "serve",
                "village",
            ],
        )
    };
    let old = reconcile("village/wallets/reader.json")?;
    ensure!(
        !old.status.success() && old.stdout.is_empty(),
        "old credential connected"
    );
    let first = reconcile("new-wallet")?;
    ensure!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let second = reconcile("new-wallet")?;
    ensure!(second.status.success());
    assert_eq!(first.stdout, second.stdout);
    let account: Signed<Account> = serde_json::from_slice(&first.stdout)?;
    account.verify(
        Lab::open(&w.temp.0.join("village"))?
            .attachment
            .role("clearer")?,
    )?;
    assert_eq!(account.body.matched_bytes, r.traffic()?);
    assert!(account.body.accrued_picodollars > 0);
    Ok(())
}

#[then("the new credential needs fresh spending terms for the existing membership")]
fn refresh_offer(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    refused(
        play_offer(&r, "pass", "new-wallet", &["--count", "1"])?,
        "pass does not cover viewer",
    )?;
    let status = r.ok(
        crate::kerux_bin(),
        &[
            "status",
            "pass",
            "receipts",
            "village/attachment.json",
            "new-wallet",
            "--",
            crate::share_bin(),
            "serve",
            "village",
        ],
    )?;
    let status: trust_tests::media::meter::Status = serde_json::from_slice(&status.stdout)?;
    assert_eq!(status.archive.body.spendable_bytes, 0);
    assert_eq!(status.archive.body.dispatched_bytes, r.traffic()?);
    r.ok(
        crate::kerux_bin(),
        &[
            "admit", "village", "edition", "reader", "--bytes", "500000", "renewed",
        ],
    )?;
    let old: trust_tests::media::meter::Pass = load(&w.temp.0.join("pass"))?;
    let new: trust_tests::media::meter::Pass = load(&w.temp.0.join("renewed"))?;
    assert_eq!(old.access, new.access);
    assert_ne!(old.terms.body.viewer, new.terms.body.viewer);
    let played = play_offer(
        &r,
        "renewed",
        "new-wallet",
        &["--start", "2", "--count", "1"],
    )?;
    ensure!(
        played.status.success(),
        "{}",
        String::from_utf8_lossy(&played.stderr)
    );
    assert_eq!(played.stdout, r.read("source/cut-02.webm")?);
    Ok(())
}

#[when("the viewer caches the share and its publisher withdraws key issuance")]
fn withdraw_keys(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.open("catalog-a")?;
    r.admit("2000000")?;
    r.stats(
        &["--key-cache", "private-share", "--count", "1"],
        "first.webm",
    )?;
    r.ok(crate::kerux_bin(), &["withdraw", "village", "pass", "key"])?;
    Ok(())
}

#[then("fresh key issuance fails and the cached share still plays within the delivery grant")]
fn cached_play(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let before = r.traffic()?;
    refused(
        r.play("village/wallets/reader.json", &["--count", "1"])?,
        "key authority withdrawn",
    )?;
    assert_eq!(r.traffic()?, before);
    r.stats(
        &[
            "--key-cache",
            "private-share",
            "--start",
            "2",
            "--count",
            "1",
        ],
        "cached.webm",
    )?;
    assert_eq!(r.read("cached.webm")?, r.read("source/cut-02.webm")?);
    Ok(())
}

#[then("withdrawing delivery stops new dispatch even with the cached share")]
fn stop_cached(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.ok(
        crate::kerux_bin(),
        &["withdraw", "village", "pass", "delivery"],
    )?;
    let before = r.traffic()?;
    refused(
        r.play(
            "village/wallets/reader.json",
            &["--key-cache", "private-share", "--count", "1"],
        )?,
        "no delivery grant",
    )?;
    assert_eq!(before, r.traffic()?);
    let status = r.status()?;
    assert_eq!(status.archive.body.spendable_bytes, 0);
    assert_eq!(status.archive.body.dispatched_bytes, before);
    assert_eq!(r.account()?.body.matched_bytes, before);
    Ok(())
}

#[when("the publisher withdraws delivery before the viewer requests a key")]
fn withdraw_delivery(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.open("catalog-a")?;
    r.admit("2000000")?;
    r.ok(
        crate::kerux_bin(),
        &["withdraw", "village", "pass", "delivery"],
    )?;
    Ok(())
}

#[then("the viewer can obtain its key and the archive dispatches zero bytes")]
fn key_without_delivery(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    refused(
        r.play(
            "village/wallets/reader.json",
            &["--key-cache", "private-share", "--count", "1"],
        )?,
        "no delivery grant",
    )?;
    let share: trust_tests::archive::Share = load(&w.temp.0.join("private-share"))?;
    assert_eq!(
        share.root,
        load::<Signed<Edition>>(&w.temp.0.join("edition"))?
            .body
            .root
    );
    assert_eq!(r.traffic()?, 0);
    Ok(())
}

#[when("a funded member loses a dispatch reply with enough allowance left to retry")]
fn ambiguous_funded(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.admit("2000000")?;
    r.open("catalog-a")?;
    r.lose_message(
        vec![
            "play",
            "listing",
            "pass",
            "receipts",
            "village/attachment.json",
            "village/wallets/reader.json",
            "--count",
            "1",
        ],
        "archive",
        "--drop-reply",
        1,
    )?;
    Ok(())
}

#[then(
    "the member sees the outstanding debit and must accept the cost ceiling for a fresh paid play"
)]
fn funded_retry(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let wallet = "village/wallets/reader.json";
    let before = r.status()?;
    let debit = before.archive.body.dispatched_bytes;
    assert!(debit > 0);
    assert_eq!(before.archive.body.spendable_bytes, 2_000_000 - debit);
    refused(r.play(wallet, &["--count", "1"])?, "unacknowledged order")?;
    refused(
        r.play(wallet, &["--count", "1", "--max-picodollars", "19999999"])?,
        "exceeds authorized cost ceiling",
    )?;
    assert_eq!(debit, r.traffic()?);
    let played = r.stats(
        &["--count", "1", "--max-picodollars", "20000000"],
        "recovered.webm",
    )?;
    assert_eq!(r.read("recovered.webm")?, r.read("source/cut-00.webm")?);
    let acknowledged = played["ciphertext_bytes"]
        .as_u64()
        .context("missing byte count")?;
    let account = r.account()?;
    assert_eq!(account.body.matched_bytes, acknowledged);
    assert_eq!(account.body.accrued_picodollars, 10 * acknowledged);
    assert_eq!(r.traffic()?, debit + acknowledged);
    Ok(())
}

#[when("one dispatch in the restarted host’s journal has an order reference but no signed order")]
fn dispatch_without_signed_order(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.admit("2000000")?;
    r.open("catalog-a")?;
    r.stats(&["--count", "1"], "first.webm")?;
    let lab = Lab::open(&w.temp.0.join("village"))?;
    let events = lab
        .providers
        .join(lab.wallet("archive")?.id().to_string())
        .join("archive/events");
    let mut files = fs::read_dir(events)?.collect::<std::io::Result<Vec<_>>>()?;
    files.sort_by_key(|entry| entry.file_name());
    for entry in files {
        let path = entry.path();
        if path.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let mut event: Value = load(&path)?;
        if let Some(batch) = event
            .get_mut("BatchDispatched")
            .and_then(Value::as_object_mut)
        {
            batch
                .remove("order")
                .context("expected signed order in fixture")?;
            fs::write(
                w.temp.0.join("old-request"),
                serde_json::to_vec(&batch["request"])?,
            )?;
            fs::write(path, serde_json::to_vec(&event)?)?;
            return Ok(());
        }
    }
    anyhow::bail!("missing dispatch event")
}

#[then(
    "the host lists the missing order and files other reports while viewer reconciliation matches every byte"
)]
fn file_available_reports(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let result = r.ok(
        crate::kerux_bin(),
        &[
            "file-dispatches",
            "village",
            "--",
            crate::share_bin(),
            "serve",
            "village",
        ],
    )?;
    let filings: trust_tests::media::meter::DispatchFilings =
        serde_json::from_slice(&result.stdout)?;
    let missing: trust_tests::crypto::Address = load(&w.temp.0.join("old-request"))?;
    assert_eq!(filings.missing_legacy_orders, vec![missing]);
    assert!(!filings.filed.is_empty());
    let bytes = r.traffic()?;
    let original = fs::read_dir(w.temp.0.join("receipts"))?
        .collect::<std::io::Result<Vec<_>>>()?
        .into_iter()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|x| x == "json"))
        .context("missing viewer receipt")?;
    fs::copy(original, w.temp.0.join("receipts/backup.json"))?;
    assert_eq!(r.status()?.locally_acknowledged_bytes, bytes);
    assert_eq!(r.account()?.body.matched_bytes, bytes);
    Ok(())
}

fn report(r: &Run<'_>, peer: &[&str]) -> Result<Value> {
    let mut args = vec![
        "status",
        "pass",
        "receipts",
        "village/attachment.json",
        "village/wallets/reader.json",
        "--",
    ];
    args.extend_from_slice(peer);
    Ok(serde_json::from_slice(
        &r.ok(crate::kerux_bin(), &args)?.stdout,
    )?)
}

#[when("the viewer keeps receipts and the archive and clearer go offline independently")]
fn independent_outages(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.admit("2000000")?;
    r.open("catalog-a")?;
    r.stats(&["--count", "1"], "first.webm")?;
    let before = r.traffic()?;
    let wallets = w.temp.0.join("village/wallets");
    for (a, c) in [(false, true), (true, false), (false, false), (true, true)] {
        for (name, online) in [("archive", a), ("clearer", c)] {
            if !online {
                fs::rename(wallets.join(format!("{name}.json")), wallets.join(name))?;
            }
        }
        let s = report(&r, &[crate::share_bin(), "serve", "village"])?;
        for (key, online) in [("archive", a), ("clearing", c)] {
            assert_eq!(s[key].is_object(), online);
            assert_eq!(
                s["observations"][key]["outcome"],
                if online { "verified" } else { "unavailable" }
            );
        }
        assert_eq!(s["locally_acknowledged_bytes"], before);
        assert!(!s["unconfirmed_filings"].as_array().unwrap().is_empty());
        if c {
            assert_eq!(s["clearing"]["body"]["matched_bytes"], 0);
        }
        for (name, online) in [("archive", a), ("clearer", c)] {
            if !online {
                fs::rename(wallets.join(name), wallets.join(format!("{name}.json")))?;
            }
        }
    }
    fs::write(w.temp.0.join("before"), before.to_string())?;
    Ok(())
}

#[then("each unavailable balance stays unknown and status spends nothing")]
fn bounded_status(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let before: u64 = serde_json::from_slice(&r.read("before")?)?;
    let started = std::time::Instant::now();
    let s = report(&r, &["sleep", "10"])?;
    assert!(started.elapsed().as_secs() < 7);
    assert_eq!(s["locally_acknowledged_bytes"], before);
    for key in ["archive", "clearing"] {
        assert_eq!(s["observations"][key]["outcome"], "unavailable");
        assert!(s[key].is_null());
    }
    assert_eq!(r.traffic()?, before);
    assert_eq!(r.account()?.body.matched_bytes, before);
    let s = report(&r, &[crate::share_bin(), "serve", "village"])?;
    assert_eq!(s["unconfirmed_filings"], serde_json::json!([]));
    assert_eq!(r.traffic()?, before);
    Ok(())
}

#[when("a member stops after one file segment and interrupts another play inside a pipe segment")]
fn interrupt_outputs(w: &mut World) -> Result<()> {
    use std::{io::Read, process::Stdio};
    let r = Run(&w.temp.0);
    r.admit("4000000")?;
    r.open("catalog-a")?;
    let file = r.play(
        "village/wallets/reader.json",
        &["--output", "play.webm", "--count", "1"],
    )?;
    ensure!(
        file.status.success() && file.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&file.stderr)
    );
    assert_eq!(r.read("play.webm")?, r.read("source/cut-00.webm")?);
    let mut player = Command::new(crate::kerux_bin())
        .args([
            "play",
            "listing",
            "pass",
            "receipts",
            "village/attachment.json",
            "village/wallets/reader.json",
            "--start",
            "1",
            "--",
            crate::share_bin(),
            "serve",
            "village",
        ])
        .stdout(Stdio::piped())
        .current_dir(&w.temp.0)
        .spawn()?;
    player.stdout.as_mut().unwrap().read_exact(&mut [0; 1])?;
    player.kill()?;
    ensure!(!player.wait()?.success());
    let s = report(&r, &[crate::share_bin(), "serve", "village"])?;
    let cursors = s["checkpoints"].as_array().context("missing cursors")?;
    assert_eq!(cursors.len(), 2);
    for c in cursors {
        assert_eq!(c["next_segment"], 1);
        assert_eq!(c["writing_segment"], c["file"].is_null());
    }
    assert!(s["locally_acknowledged_bytes"].as_u64().unwrap() > r.read("play.webm")?.len() as u64);
    Ok(())
}

#[then("the file resumes exactly and the pipe warns before repeating the unfinished segment")]
fn resume_outputs(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let file = r.play(
        "village/wallets/reader.json",
        &["--output", "play.webm", "--resume"],
    )?;
    ensure!(
        file.status.success(),
        "{}",
        String::from_utf8_lossy(&file.stderr)
    );
    assert_eq!(r.read("play.webm")?, r.full()?);
    let pipe = r.play("village/wallets/reader.json", &["--resume"])?;
    ensure!(
        pipe.status.success(),
        "{}",
        String::from_utf8_lossy(&pipe.stderr)
    );
    assert!(String::from_utf8_lossy(&pipe.stderr).contains("may repeat"));
    // The interrupted pipe started at cut 1. A replay of that first cut needs
    // initialization again, while subsequent cuts carry only the clusters.
    let mut expected = r.read("source/init.webm")?;
    expected.extend_from_slice(&r.full()?[r.read("source/cut-00.webm")?.len()..]);
    ensure!(
        pipe.stdout == expected,
        "wrong initialization on interrupted seek"
    );
    let before = r.traffic()?;
    assert_eq!(r.account()?.reference()?, r.account()?.reference()?);
    assert_eq!(r.traffic()?, before);
    Ok(())
}
