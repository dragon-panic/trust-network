use super::*;

#[given("a forty-second indexed film in the publisher's private staging store")]
fn prepare(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let script = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
        .join("experiments/kerux/kerux-indexed-film.sh");
    r.ok("sh", &[script.to_str().unwrap(), "film"])?;
    r.ok(crate::share_bin(), &["init", "village"])?;
    let args = [
        "index",
        "village/wallets/mira.json",
        "film/film.m3u8",
        "Night screening",
        "staging",
        "edition",
    ];
    let first = r.ok(crate::kerux_bin(), &args)?;
    let edition = r.read("edition")?;
    fs::remove_file(w.temp.0.join("edition"))?;
    assert_eq!(r.ok(crate::kerux_bin(), &args)?.stdout, first.stdout);
    assert_eq!(r.read("edition")?, edition);
    let info: Value = serde_json::from_slice(&edition)?;
    assert!(info["body"]["logical_bytes"].as_u64().unwrap() > 16 * 1024 * 1024);
    assert_eq!(info["body"]["segments"].as_array().unwrap().len(), 20);
    Ok(())
}

fn playback(r: &Run<'_>, options: &[&str]) -> Result<Output> {
    let mut args = vec![
        "play-indexed",
        "edition",
        "staging/share.json",
        "staging/blocks",
        "session",
        "village/attachment.json",
        "village/wallets/reader.json",
    ];
    args.extend_from_slice(options);
    r.cmd(crate::kerux_bin(), &args)
}

fn play(r: &Run<'_>, options: &[&str]) -> Result<(Vec<u8>, Value)> {
    let result = playback(r, options)?;
    ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    Ok((result.stdout, serde_json::from_slice(&result.stderr)?))
}

#[when("the player seeks twice and finishes an interrupted indexed file")]
fn seek_resume(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let seek = ["--start", "12", "--count", "1"];
    let (bytes, cold) = play(&r, &seek)?;
    assert_eq!(bytes, r.read("film/cut-12.ts")?);
    assert!((2..=7).contains(&cold["fetched_blocks"].as_u64().unwrap()));
    fs::rename(w.temp.0.join("staging/blocks"), w.temp.0.join("offline"))?;
    let (same, warm) = play(&r, &seek)?;
    assert_eq!(same, bytes);
    assert_eq!(warm["fetched_blocks"], 0);
    fs::rename(w.temp.0.join("offline"), w.temp.0.join("staging/blocks"))?;
    let (_, start) = play(&r, &["--output", "copy.ts", "--count", "7"])?;
    let (_, end) = play(&r, &["--output", "copy.ts", "--resume"])?;
    let fetched = [cold, start, end]
        .iter()
        .map(|s| s["fetched_blocks"].as_u64().unwrap())
        .sum::<u64>();
    assert_eq!(
        fetched,
        fs::read_dir(w.temp.0.join("staging/blocks"))?.count() as u64
    );
    Ok(())
}

#[then("the indexed cut decodes exactly and a cached replay uses no source blocks")]
fn verify(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let mut original = Vec::new();
    for i in 0..20 {
        original.extend(r.read(&format!("film/cut-{i:02}.ts"))?);
    }
    assert_eq!(r.read("copy.ts")?, original);
    r.ok(
        "ffmpeg",
        &[
            "-v", "error", "-xerror", "-i", "copy.ts", "-map", "0:v:0", "-map", "0:a:0", "-f",
            "null", "-",
        ],
    )?;
    fs::rename(w.temp.0.join("staging/blocks"), w.temp.0.join("offline"))?;
    let (copy, stats) = play(&r, &[])?;
    assert_eq!(copy, original);
    assert_eq!(stats["fetched_blocks"], 0);
    Ok(())
}

#[when("the player requests a range beyond the indexed film")]
fn invalid_range(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let o = playback(
        &r,
        &["--start", "19", "--count", "2", "--output", "invalid.ts"],
    )?;
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("invalid playback range"));
    assert!(!w.temp.0.join("invalid.ts").exists());
    assert!(!w.temp.0.join("session/blocks").exists());
    Ok(())
}

#[then("a corrupted index also fails before emitting any media")]
fn corrupt(w: &mut World) -> Result<()> {
    use trust_tests::cas::Child;
    let r = Run(&w.temp.0);
    let child: Child = load(&w.temp.0.join("staging/share.json"))?;
    let root = w
        .temp
        .0
        .join("staging/blocks")
        .join(child.share.root.to_string());
    let mut bytes = fs::read(&root)?;
    bytes[100] ^= 1;
    fs::write(root, bytes)?;
    let o = playback(&r, &[])?;
    assert!(!o.status.success() && o.stdout.is_empty());
    assert!(String::from_utf8_lossy(&o.stderr).contains("wrong stored address"));
    Ok(())
}
