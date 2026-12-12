use super::*;

#[given("two network directories, a separate identity service and a moving catalog")]
fn empty(w: &mut World) -> Result<()> {
    ensure!(
        fs::read_dir(&w.temp.0)?.next().is_none(),
        "expected an empty installation"
    );
    Ok(())
}

#[when("the library imports a conflicting record and Jo changes credentials after its withdrawal")]
fn trial(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let script = concat!(
        concat!(env!("CARGO_MANIFEST_DIR"), "/.."),
        "/experiments/kerux/kerux_operators.py"
    );
    let result = r.ok(
        "python3",
        &[script, ".", crate::kerux_bin(), crate::share_bin()],
    )?;
    fs::write(r.0.join("decisions.json"), result.stdout)?;
    Ok(())
}

#[then("the unrelated reader retains access and both networks reject Jo's old credential")]
fn isolated(w: &mut World) -> Result<()> {
    let result: Value = load(&w.temp.0.join("decisions.json"))?;
    assert_eq!(
        result,
        serde_json::json!({"moved":true,"isolated_conflict":true,"rotated":true})
    );
    for name in ["society-client", "library-client"] {
        let dir = w.temp.0.join(name);
        assert!(dir.join("attachment.json").is_file());
        assert!(!dir.join("providers").exists() && !dir.join("wallets").exists());
    }
    Ok(())
}

#[given("an empty installation for an independent screening")]
fn fresh(w: &mut World) -> Result<()> {
    empty(w)
}
#[when(
    "Jo rotates after the studio disappears and asks the library and surviving homes for the film"
)]
fn screening(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let script = concat!(
        concat!(env!("CARGO_MANIFEST_DIR"), "/.."),
        "/experiments/kerux/kerux_screen.py"
    );
    let result = r.ok(
        "python3",
        &[script, ".", crate::kerux_bin(), crate::share_bin()],
    )?;
    fs::write(r.0.join("screen.json"), result.stdout)?;
    Ok(())
}
#[then(
    "Jo recovers the same cut and 1024 posted credits plus 256 reserved exhaust the original limit"
)]
fn finished(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let report: Value = load(&r.0.join("screen.json"))?;
    assert_eq!(report["reserved"], 256);
    assert_eq!(report["posted"], 1024);
    assert_eq!(r.read("jo/club.film")?, r.read("jo/shelves.film")?);
    assert_eq!(r.read("jo/third.film")?, r.read("jo/shelves.film")?);
    let mut expected = vec![];
    for n in 0..4 {
        expected.extend(r.read(&format!("offline-source/cut-{n:02}.ts"))?);
    }
    assert_eq!(r.read("jo/play.ts")?, expected);
    Ok(())
}

#[then(
    "withheld delegation and a refused permit stay refused while cached playback survives key service downtime"
)]
fn refusals(w: &mut World) -> Result<()> {
    let report: Value = load(&w.temp.0.join("screen.json"))?;
    assert_eq!(report["cached"], true);
    assert!(!w.temp.0.join("reader/denied").exists());
    assert!(!w.temp.0.join("reader/missing").exists());
    Ok(())
}

fn rebuild(r: &Run<'_>) -> Result<Vec<u8>> {
    Ok(r.ok(
        crate::kerux_bin(),
        &["operator", "rebuild", "town", "payment"],
    )?
    .stdout)
}

fn projection(lab: &Lab) -> Result<PathBuf> {
    Ok(lab
        .providers
        .join(lab.attachment.role("payment")?.id.to_string())
        .join("payment/.projection"))
}

#[given("a credit stream spanning two snapshot intervals")]
fn history(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let lab = Lab::initialize(&r.0.join("town"), true)?;
    let wallet = lab.wallet("payment")?;
    let service = trust_tests::payment::Payment::at(&lab.providers, &wallet);
    for _ in 0..130 {
        service.issue(lab.attachment.role("jo")?.id, 1)?;
    }
    let file = projection(&lab)?;
    assert!(file.exists());
    let stream = file.parent().unwrap();
    let count = fs::read_dir(stream)?.count();
    fs::write(r.0.join("expected"), rebuild(&r)?)?;
    fs::write(r.0.join("count"), count.to_string())?;
    Ok(())
}

#[when("the custodian loses its projection and then reads a torn replacement")]
fn lost_projection(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let file = projection(&Lab::open(&r.0.join("town"))?)?;
    fs::remove_file(&file)?;
    assert_eq!(rebuild(&r)?, r.read("expected")?);
    fs::write(file, b"truncated")?;
    Ok(())
}

#[then("fresh replay gives the same balance and projection digest without a new journal entry")]
fn repaired(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let file = projection(&Lab::open(&r.0.join("town"))?)?;
    assert_eq!(rebuild(&r)?, r.read("expected")?);
    let b: Value = serde_json::from_slice(
        &r.ok(crate::share_bin(), &["swarm", "balance", "town", "jo"])?
            .stdout,
    )?;
    assert_eq!(b["available"], 130);
    assert_eq!(
        fs::read_dir(file.parent().unwrap())?
            .count()
            .to_string()
            .as_bytes(),
        r.read("count")?
    );
    Ok(())
}

#[when("Mira retries the withdrawal while Jo presents a previously signed confirmation")]
fn withdraw_delegation(w: &mut World) -> Result<()> {
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../experiments/kerux/kerux_revocation.py"
    );
    let result = Run(&w.temp.0).ok(
        "python3",
        &["-B", script, ".", crate::kerux_bin(), crate::share_bin()],
    )?;
    fs::write(w.temp.0.join("withdrawal.json"), result.stdout)?;
    Ok(())
}

#[then("the delegate, key service and all three households enforce and sign their own withdrawals")]
fn delegation_receipts(w: &mut World) -> Result<()> {
    use trust_network::{Credential, authorization::RevocationReceipt};
    let dir = &w.temp.0;
    let report: Value = load(&dir.join("withdrawal.json"))?;
    let offer: Signed<trust_tests::media::membership::Offer> = load(&dir.join("public/access"))?;
    let reference = offer.reference()?;
    assert_eq!(report["offer"], serde_json::to_value(reference)?);
    assert_eq!(report["pending"], serde_json::json!([]));
    for (i, name) in ["delegate", "collection", "alice", "bob", "carol"]
        .iter()
        .enumerate()
    {
        let pin: Credential = load(&dir.join(format!("public/{name}.json")))?;
        let receipt = load(&dir.join(format!("mira/withdrawal/{}.json", pin.id)))?;
        RevocationReceipt::verify(&receipt, pin, "kerux/membership/1", reference)?;
        assert_eq!(report["acknowledged"][i], serde_json::to_value(pin.id)?);
    }
    Ok(())
}
