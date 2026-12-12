use super::*;

fn results(w: &World) -> Result<Value> {
    load(&w.temp.0.join("results.json"))
}

#[given("a release trial over 16 MiB and four paced Kerux exit comparisons")]
fn comparisons(w: &mut World) -> Result<()> {
    let script = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
        .join("experiments/kerux/kerux-exit.py");
    let mut cmd = Command::new("python3");
    cmd.arg(script);
    if let Some(path) = std::env::var_os("KERUX_EXIT_RUN") {
        cmd.arg(path).arg("--suite").arg("--existing");
    } else {
        cmd.arg(w.temp.0.join("trials")).arg("--suite");
    }
    let result = cmd
        .arg("--summary")
        .arg(w.temp.0.join("results.json"))
        .output()?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok(())
}

#[when(
    "the independent verifier checks the signed evidence after operators rebuild their read models"
)]
fn finance(w: &mut World) -> Result<()> {
    let result = results(w)?;
    let cases = result["cases"]
        .as_object()
        .context("expected comparisons")?;
    assert_eq!(cases.len(), 5);
    for item in cases.values() {
        assert_eq!(item["money"]["verified"], true);
        assert_eq!(item["money"]["unpaid_dispatches"], 0);
        assert_eq!(item["money"]["repeated_bytes"], 0);
        assert_eq!(item["money"]["membership_credits"], 200);
        assert_eq!(item["rebuild_verified"], true);
    }
    Ok(())
}

#[then("the short and paced swarm exits recover the exact cut within the original cap")]
fn exact(w: &mut World) -> Result<()> {
    let result = results(w)?;
    let cases = &result["cases"];
    assert!(cases["short"]["size"].as_u64().unwrap() > 16 * 1024 * 1024);
    for name in ["short", "swarm-interrupted"] {
        let item = &cases[name];
        assert_eq!(item["completed"], true);
        assert_eq!(item["source_sha256"], item["output_sha256"]);
        assert_eq!(item["money"]["posted"]["jo"], item["cap"]);
        assert!(item["money"]["delivery"]["jo"].as_object().unwrap().len() >= 2);
        assert_eq!(item["money"]["retention_held"], 12);
    }
    assert_eq!(cases["swarm-interrupted"]["frames"], 3000);
    Ok(())
}

#[then(
    "a single interrupted route preserves its prefix and every attempted screening counts toward cost"
)]
fn denominator(w: &mut World) -> Result<()> {
    let result = results(w)?;
    let cases = &result["cases"];
    assert_eq!(cases["single-interrupted"]["completed"], false);
    assert!(
        cases["single-interrupted"]["output_bytes"]
            .as_u64()
            .unwrap()
            > 0
    );
    for (name, count) in [("single", 1), ("swarm", 2)] {
        let item = &result["comparison"][name];
        assert_eq!(item["attempts"], 2);
        assert_eq!(item["completed"], count);
        let sum: u64 = ["healthy", "interrupted"]
            .into_iter()
            .map(|run| {
                cases[format!("{name}-{run}")]["money"]["committed"]
                    .as_u64()
                    .unwrap()
            })
            .sum();
        assert_eq!(item["committed"], sum);
    }
    Ok(())
}

#[then("Jo earns from the second member and no publisher or administrator intervenes")]
fn independent(w: &mut World) -> Result<()> {
    for item in results(w)?["cases"].as_object().unwrap().values() {
        assert!(item["money"]["seed_income"].as_u64().unwrap() > 0);
        assert!(
            item["publisher_or_admin_calls"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(item["manual_interventions"].as_array().unwrap().is_empty());
    }
    Ok(())
}
