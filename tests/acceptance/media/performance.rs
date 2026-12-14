use super::{
    Command, Context, Lab, Path, PathBuf, Result, Run, Value, World, ensure, fs, given, load, then,
};

fn screening_run(w: &World) -> Result<PathBuf> {
    Ok(PathBuf::from(fs::read_to_string(
        w.temp.0.join("measurement-path"),
    )?))
}

#[given("a paced Kerux screening run with an 80 millisecond added round trip")]
fn paced_measurement(w: &mut World) -> Result<()> {
    let work = if let Some(existing) = std::env::var_os("KERUX_SCREENING_RUN") {
        PathBuf::from(existing).canonicalize()?
    } else {
        let work = w.temp.0.join("programme");
        let script = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
            .join("experiments/kerux/kerux-screening.py");
        let run = Command::new("python3").arg(script).arg(&work).output()?;
        ensure!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        work
    };
    let report: Value = load(&work.join("measurements.json"))?;
    assert_eq!(report["paced"], true);
    assert_eq!(report["added_rtt_ms"].as_f64(), Some(80.0));
    fs::write(
        w.temp.0.join("measurement-path"),
        work.to_str().context("experiment path")?,
    )?;
    Ok(())
}

#[then("the full ten minutes decode and every concurrent seek yields the selected ten seconds")]
fn programme_decoded(w: &mut World) -> Result<()> {
    let run = screening_run(w)?;
    let report: Value = load(&run.join("measurements.json"))?;
    let main = &report["programme"];
    assert_eq!(main["segments"], 60);
    assert_eq!(main["duration_us"], 600_000_000);
    assert_eq!(main["decoded_frames"], 3000);
    ensure!(
        main["elapsed_s"]
            .as_f64()
            .context("missing playback clock")?
            >= 599.0
    );
    let seeks = report["seeks"].as_array().context("missing seeks")?;
    assert_eq!(seeks.len(), 4);
    for (seek, expected) in seeks.iter().zip([40, 12, 40, 40]) {
        assert_eq!(seek["segment"], expected);
        let segment = run.join(format!("source/cut-{expected:02}.webm"));
        assert_eq!(seek["media_bytes"], fs::metadata(segment)?.len());
        assert_eq!(seek["duration_us"], 10_000_000);
        assert_eq!(seek["decoded_frames"], 50);
        assert_eq!(seek["segments"], 1);
    }
    Ok(())
}

#[then("the two signed archive balances account for the measured ciphertext separately")]
fn separate_spending(w: &mut World) -> Result<()> {
    let path = screening_run(w)?;
    let r = Run(&path);
    let report: Value = load(&path.join("measurements.json"))?;
    let main = report["programme"]["ciphertext_bytes"]
        .as_u64()
        .context("missing main traffic")?;
    let seeks = report["seeks"]
        .as_array()
        .context("missing seeks")?
        .iter()
        .map(|seek| {
            seek["ciphertext_bytes"]
                .as_u64()
                .context("missing seek traffic")
        })
        .sum::<Result<u64>>()?;
    let lab = Lab::open(&path.join("village"))?;
    for (viewer, bytes) in [("reader", main), ("observer", seeks)] {
        let result = r.ok(
            crate::kerux_bin(),
            &[
                "status",
                viewer,
                &format!("{viewer}-receipts"),
                "village/attachment.json",
                &format!("village/wallets/{viewer}.json"),
                "--",
                crate::share_bin(),
                "serve",
                "village",
            ],
        )?;
        let status: trust_tests::media::meter::Status = serde_json::from_slice(&result.stdout)?;
        status.archive.verify(lab.attachment.role("archive")?)?;
        assert_eq!(status.archive.body.viewer, lab.attachment.role(viewer)?.id);
        assert_eq!(status.archive.body.dispatched_bytes, bytes);
        assert_eq!(status.locally_acknowledged_bytes, bytes);
        assert_eq!(status.archive.body.spendable_bytes, 16_000_000 - bytes);
    }
    Ok(())
}

#[then("startup, stalls, and the same manifest decision at different history lengths are recorded")]
fn recorded_delays(w: &mut World) -> Result<()> {
    let report: Value = load(&screening_run(w)?.join("measurements.json"))?;
    let main = &report["programme"];
    ensure!(
        main["first_frame_s"]
            .as_f64()
            .context("missing startup latency")?
            > 0.
    );
    let stalls = main["stall_count"]
        .as_u64()
        .context("missing stall count")?;
    let seconds = main["stall_s"].as_f64().context("missing stall duration")?;
    ensure!(if stalls == 0 {
        seconds == 0.
    } else {
        seconds > 0.35 * stalls as f64
    });
    let mut history = 0;
    let manifest = &main["decisions"][0];
    for seek in report["seeks"].as_array().context("missing seeks")? {
        ensure!(
            seek["first_frame_s"]
                .as_f64()
                .context("missing seek latency")?
                > 0.
        );
        let row = &seek["decisions"][0];
        assert_eq!(row["blocks"], 1);
        assert_eq!(row["bytes"], manifest["bytes"]);
        assert!(
            row["decision_us"]
                .as_u64()
                .context("missing decision latency")?
                > 0
        );
        let revision = row["history_events"]
            .as_u64()
            .context("missing history length")?;
        ensure!(revision > history, "expected increasing event history");
        history = revision;
    }
    Ok(())
}
