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
    assert_eq!(bytes, r.read("film/cut-12.webm")?);
    assert!((2..=7).contains(&cold["fetched_blocks"].as_u64().unwrap()));
    fs::rename(w.temp.0.join("staging/blocks"), w.temp.0.join("offline"))?;
    let (same, warm) = play(&r, &seek)?;
    assert_eq!(same, bytes);
    assert_eq!(warm["fetched_blocks"], 0);
    fs::rename(w.temp.0.join("offline"), w.temp.0.join("staging/blocks"))?;
    let (_, start) = play(&r, &["--output", "copy.webm", "--count", "7"])?;
    let (_, end) = play(&r, &["--output", "copy.webm", "--resume"])?;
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
    let original = r.read("film/film.webm")?;
    assert_eq!(r.read("copy.webm")?, original);
    r.check_webm("copy.webm", 1000)?;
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
        &["--start", "19", "--count", "2", "--output", "invalid.webm"],
    )?;
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("invalid playback range"));
    assert!(!w.temp.0.join("invalid.webm").exists());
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

#[given("a local playlist of WebM cuts")]
fn webm_playlist(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../experiments/kerux/kerux-fixture.sh"
    );
    r.ok("sh", &[script, "source"])?;
    r.ok(crate::share_bin(), &["init", "village"])?;
    Ok(())
}

#[then(
    "the archive and index refuse other codecs, changed headers and incomplete cuts before publication"
)]
fn require_webm(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let file = "source/cut-01.webm";
    let original = r.read(file)?;
    let mut cases = vec![
        (
            original[..original.len() - 1].to_vec(),
            "truncated WebM element",
        ),
        (vec![0; 188], "invalid WebM ID"),
    ];
    for (marker, reason) in [
        ("V_AV1", "expected AV1 video and Opus audio"),
        ("A_OPUS", "expected AV1 video and Opus audio"),
        ("OpusHead", "WebM initialization changed"),
    ] {
        let mut cut = original.clone();
        let pos = cut
            .windows(marker.len())
            .position(|s| s == marker.as_bytes())
            .context("missing track metadata")?;
        let changed = pos + if marker == "OpusHead" { 10 } else { 0 };
        cut[changed] ^= 1;
        cases.push((cut, reason));
    }
    for (bad, reason) in cases {
        fs::write(w.temp.0.join(file), bad)?;
        for args in [
            &["publish", "village", "source/film.m3u8", "Test", "edition"][..],
            &[
                "index",
                "village/wallets/mira.json",
                "source/film.m3u8",
                "Test",
                "staging",
                "edition",
            ],
        ] {
            let result = r.cmd(crate::kerux_bin(), args)?;
            let error = String::from_utf8_lossy(&result.stderr);
            ensure!(
                !result.status.success() && error.contains(reason),
                "expected {reason}, got {error}"
            );
            assert!(!w.temp.0.join("edition").exists());
            assert!(!w.temp.0.join("staging").exists());
        }
    }
    Ok(())
}
