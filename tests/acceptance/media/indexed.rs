use super::*;
use trust_tests::{
    crypto::{Id, Wallet},
    store::save,
};
use webm::indexed::{self, Local, Screening, Selection};

#[given("a forty-second indexed film in the publisher's private staging store")]
fn prepare(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.film(&INDEXED, "film")?;
    let owner = Wallet::new()?;
    save(&r.0.join("owner"), &owner.credential())?;
    save(&r.0.join("reader"), &Id::new()?)?;
    let publish = || {
        indexed::publish(
            &owner,
            &r.0.join("film/film.m3u8"),
            "Night screening",
            &r.0.join("staging"),
            &r.0.join("edition"),
        )
    };
    let first = publish()?;
    let edition = r.read("edition")?;
    fs::remove_file(w.temp.0.join("edition"))?;
    assert_eq!(publish()?, first);
    assert_eq!(r.read("edition")?, edition);
    assert!(first.body.logical_bytes > 16 * 1024 * 1024);
    assert_eq!(first.body.segments.len(), 20);
    Ok(())
}

fn playback(r: &Run<'_>, selection: &Selection, output: &mut Vec<u8>) -> Result<u64> {
    let session = r.0.join("session");
    let source = Local::new(&r.0.join("staging/blocks"), &session);
    let player = Screening {
        publisher: load(&r.0.join("owner"))?,
        member: load(&r.0.join("reader"))?,
        edition: &load(&r.0.join("edition"))?,
        child: &load(&r.0.join("staging/share.json"))?,
        session: &session,
    };
    let played = player.play(&source, selection, output)?;
    assert!(played.segments > 0 && played.media_bytes > 0);
    Ok(source.fetched.get())
}

#[when("the player seeks twice and finishes an interrupted indexed file")]
fn seek_resume(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let seek = Selection {
        start: 12,
        count: Some(1),
        ..Selection::default()
    };
    let mut bytes = vec![];
    let cold = playback(&r, &seek, &mut bytes)?;
    assert_eq!(bytes, r.read("film/cut-12.webm")?);
    assert!((2..=7).contains(&cold));
    fs::rename(w.temp.0.join("staging/blocks"), w.temp.0.join("offline"))?;
    let mut same = vec![];
    assert_eq!(playback(&r, &seek, &mut same)?, 0);
    assert_eq!(same, bytes);
    fs::rename(w.temp.0.join("offline"), w.temp.0.join("staging/blocks"))?;
    let mut file = Selection {
        output: Some(r.0.join("copy.webm")),
        count: Some(7),
        ..Selection::default()
    };
    let start = playback(&r, &file, &mut vec![])?;
    file.count = None;
    file.resume = true;
    let end = playback(&r, &file, &mut vec![])?;
    let fetched = cold + start + end;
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
    let mut copy = vec![];
    assert_eq!(playback(&r, &Selection::default(), &mut copy)?, 0);
    assert_eq!(copy, original);
    Ok(())
}

#[when("the player requests a range beyond the indexed film")]
fn invalid_range(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    let invalid = Selection {
        start: 19,
        count: Some(2),
        output: Some(r.0.join("invalid.webm")),
        resume: false,
    };
    let error = playback(&r, &invalid, &mut vec![]).unwrap_err();
    assert!(error.to_string().contains("invalid playback range"));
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
    let mut output = vec![];
    let error = playback(&r, &Selection::default(), &mut output).unwrap_err();
    assert!(output.is_empty());
    assert!(format!("{error:#}").contains("wrong stored address"));
    Ok(())
}

#[given("a local playlist of WebM cuts")]
fn webm_playlist(w: &mut World) -> Result<()> {
    let r = Run(&w.temp.0);
    r.film(&SHORT, "source")?;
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
        let playlist = r.0.join("source/film.m3u8");
        let archive = webm::playlist::load(&playlist).map(|_| ());
        let index = indexed::publish(
            &Wallet::new()?,
            &playlist,
            "Test",
            &r.0.join("staging"),
            &r.0.join("edition"),
        )
        .map(|_| ());
        for result in [archive, index] {
            let error = result.unwrap_err();
            ensure!(
                format!("{error:#}").contains(reason),
                "expected {reason}, got {error}"
            );
            assert!(!w.temp.0.join("edition").exists());
            assert!(!w.temp.0.join("staging").exists());
        }
    }
    Ok(())
}
