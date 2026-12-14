use super::{World, binary};
use anyhow::{Result, ensure};
use cucumber::{then, when};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn simulate(w: &mut World, commands: &str) -> Result<()> {
    let mut app = Command::new(binary("tn-app"))
        .arg("--line")
        .current_dir(&w.temp.0)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    app.stdin.take().unwrap().write_all(commands.as_bytes())?;
    let out = app.wait_with_output()?;
    ensure!(out.status.success());
    w.simulation = String::from_utf8(out.stdout)?;
    ensure!(w.simulation.starts_with("TN  Simulation"));
    ensure!(!w.simulation.contains('\x1b'));
    ensure!(w.temp.0.read_dir()?.next().is_none());
    Ok(())
}

fn states(w: &World) -> Vec<&str> {
    w.simulation
        .lines()
        .filter_map(|s| s.strip_prefix("Host  |  "))
        .collect()
}

#[when("Jo selects the second local item, redraws, approves Play, pauses, resumes and stops")]
fn controls(w: &mut World) -> Result<()> {
    simulate(
        w,
        "select 2\nredraw\nplay\nyes\ntick 12\npause\ntick 5\nresume\nstop\nquit\n",
    )
}

#[then("the simulated clock holds during pause and the second row keeps focus after one start")]
fn selection(w: &mut World) {
    assert_eq!(
        states(w),
        [
            "Ready    Starts 0",
            "Ready    Starts 0",
            "Ready    Starts 0",
            "Awaiting approval    Starts 0",
            "Playing 00:00 / 04:00    Starts 1",
            "Playing 00:12 / 04:00    Starts 1",
            "Paused 00:12 / 04:00    Starts 1",
            "Paused 00:12 / 04:00    Starts 1",
            "Playing 00:12 / 04:00    Starts 1",
            "Stopped    Starts 1",
        ]
    );
    assert!(
        w.simulation
            .rsplit("TN  Simulation")
            .next()
            .unwrap()
            .contains("> 2  The ferry")
    );
}

#[when("Jo declines Play, tries an unavailable presenter and restores it")]
fn retry(w: &mut World) -> Result<()> {
    simulate(
        w,
        "play\nno\nyes\navailability\nplay\navailability\nyes\nselect 2\nplay\nyes\n",
    )
}

#[then("only a new Play and approval start the simulated item")]
fn approval(w: &mut World) {
    let states = states(w);
    assert_eq!(states[2], "Denied    Starts 0");
    assert_eq!(states[5], "Unavailable    Starts 0");
    assert!(states[..9].iter().all(|s| s.ends_with("Starts 0")));
    assert_eq!(states[9], "Awaiting approval    Starts 0");
    assert_eq!(states[10], "Playing 00:00 / 04:00    Starts 1");
    assert!(w.simulation.ends_with("Simulation closed    Starts 1\n"));
}

#[when("Jo refreshes during approval and switches local fixtures during playback")]
fn change(w: &mut World) -> Result<()> {
    simulate(
        w,
        "play\nrefresh\nyes\nplay\nyes\nswitch\nyes\nselect 3\nplay\nyes\nquit\n",
    )
}

#[then("the old approvals have no effect and the other list opens idle")]
fn cancellation(w: &mut World) {
    let states = states(w);
    assert_eq!(states[3], "Choose Play first    Starts 0");
    assert_eq!(states[5], "Playing 00:00 / 00:40    Starts 1");
    assert_eq!(states[6], "Ready    Starts 1");
    assert_eq!(states[7], "Choose Play first    Starts 1");
    assert!(w.simulation.contains("Bird calls\n  > 1  Song sparrow"));
    assert_eq!(states[10], "Playing 00:00 / 00:15    Starts 2");
}
