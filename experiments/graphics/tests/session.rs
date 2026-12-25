use std::path::PathBuf;
use tn_graphics::{
    package::*,
    session::{Focus, Mixer, Session},
};

fn package(name: &str) -> Vec<u8> {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    std::fs::read(base.join(format!("fixtures/{name}.pkg"))).unwrap()
}

#[test]
fn required_before_launch_and_text_without_wasm() {
    let mut pkg = package("valley");
    assert!(install(&pkg, &[], 1).err().unwrap().contains("drawing/1"));
    assert!(
        install(&pkg, &["drawing/1"], 1)
            .err()
            .unwrap()
            .contains("ticks/1")
    );
    *pkg.last_mut().unwrap() ^= 1;
    assert_eq!(install(&pkg, DISPLAY, 1).err().unwrap(), "signature");
    let Admission::Text(labels) = install(&package("chart"), &[], 1).unwrap() else {
        panic!()
    };
    assert_eq!(labels[6], "Saturday, 25 crates");
}

#[test]
fn selection_queue_pause_and_interrupted_touch() -> Result<(), String> {
    let pkg = package("valley");
    let mut host = Session::new(&pkg, 1, "Mira", "home")?;
    let t = host.activate()?;
    host.initialize(500, 42)?;
    host.key(t, Some(32))?;
    host.pointer(t, [870, 580], [1600, 900])?;
    let state = host.state().to_owned();
    assert_eq!(state[12], 2);
    host.choice(t, 0)?;
    host.choice(t, 1)?;
    assert_eq!(host.state(), state);
    host.gamepad(t, 0, &[1, 0])?;
    assert_eq!(host.state(), state);
    host.key(t, None)?;
    assert!(host.held.is_none());
    assert_eq!(host.drops, 5);
    assert!(host.present().is_some() && host.present().is_none());
    host.pause(t)?;
    assert!(!host.scheduled());
    let n = host.draws;
    host.elapsed(60_000)?;
    assert_eq!(host.draws, n);
    host.pause(t)?;
    host.reduced_motion = true;
    host.elapsed(1000)?;
    assert_eq!(host.draws, n + 1);
    host.reduced_motion = false;
    host.key(t, Some(-32))?;
    host.mixer.volume(100);
    assert!(host.mixer.play(&[80, 80]));
    let before = host.state().to_vec();
    host.suspend(Focus::Background);
    host.elapsed(3_600_000)?;
    assert!(host.held.is_none() && host.touch.is_none());
    assert!(host.present().is_none());
    assert_eq!(host.mixer.next_sample(), 0);
    assert!(host.recreate(&package("chart")).is_err());
    host.recreate(&pkg)?;
    let next = host.activate()?;
    assert!(host.choice(t, 1).is_err());
    assert_eq!(host.state(), before);
    assert!(host.pointer(next, [5, 5], [450, 800]).is_err());
    host.pointer(next, [105, 340], [450, 800])?;
    assert_eq!(host.state()[12], 1);
    host.elapsed(17)?;
    assert_eq!(host.state()[4], 1);
    Ok(())
}

#[test]
fn review_refusal_and_worker_loss() -> Result<(), String> {
    let pkg = package("valley");
    let mut host = Session::new(&pkg, 1, "Mira", "home")?;
    let mut slot = None;
    let t = host.activate()?;
    let trace: serde_json::Value =
        serde_json::from_str(include_str!("../results/valley-trace.json")).unwrap();
    host.initialize(100, 42)?;
    host.elapsed(50)?;
    host.key(t, Some(32))?;
    host.pointer(t, [435, 290], [800, 450])?;
    let saved = host.state().to_vec();
    assert_eq!(serde_json::json!(saved), trace[3]["state"]);
    host.suspend(Focus::Review);
    assert!(host.decide(t, true, &mut slot).is_err());
    assert!(host.choice(t, 0).is_err());
    assert!(host.key(host.ticket(), Some(80)).is_err());
    assert!(host.activate().is_err());
    let approval = host.ticket();
    host.decide(approval, true, &mut slot)?;
    let t = host.activate()?;
    host.pause(t)?;
    host.elapsed(67)?;
    host.pause(t)?;
    host.elapsed(34)?;
    host.choice(t, 0)?;
    assert_eq!(serde_json::json!(host.state()), trace[8]["state"]);
    host.suspend(Focus::Review);
    assert!(host.decide(approval, true, &mut slot).is_err());
    host.decide(host.ticket(), false, &mut slot)?;
    host.suspend(Focus::Lost);
    assert!(host.activate().is_err());
    drop(host);
    let confirmed = slot.unwrap();
    for (persona, context) in [("Jo", "home"), ("Mira", "other")] {
        assert!(
            Session::new(&pkg, 2, persona, context)?
                .restore(&confirmed)
                .is_err()
        );
    }
    let mut replacement = Session::new(&pkg, 2, "Mira", "home")?;
    replacement.restore(&confirmed)?;
    replacement.activate()?;
    assert!(replacement.key(t, Some(1)).is_err());
    assert_eq!(replacement.state(), saved);
    Ok(())
}

#[test]
fn no_static_timer() -> Result<(), String> {
    let mut chart = Session::new(&package("chart"), 2, "Jo", "home")?;
    let t = chart.activate()?;
    chart.initialize(0, 0)?;
    assert!(!chart.scheduled());
    chart.elapsed(1_000_000)?;
    assert_eq!(chart.draws, 1);
    for i in 0..7 {
        chart.pointer(t, [100 + 100 * i, 320], [800, 450])?;
        let state = chart.state().to_vec();
        chart.choice(t, i as usize)?;
        assert_eq!(chart.state(), state);
        assert_eq!(state, [1, i as u8 + 1]);
    }
    Ok(())
}

#[test]
fn audio_is_bounded_and_does_not_repeat() {
    let mut m = Mixer::default();
    m.volume(50);
    assert!(!m.play(&[1; 801]));
    for _ in 0..4 {
        assert!(m.play(&[100, 20]));
    }
    assert!(!m.play(&[1]));
    assert_eq!(m.next_sample(), 200);
    m.muted = true;
    assert_eq!(m.next_sample(), 0);
    m.muted = false;
    assert_eq!(m.next_sample(), 0);
    assert!(m.play(&[1; 800]));
    m.stop();
    assert_eq!(m.next_sample(), 0);
}
