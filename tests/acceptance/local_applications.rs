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

#[then("a reviewed tree leaves only a private Files draft when Mira declines the save")]
fn choose_folder(w: &mut World) -> Result<()> {
    use local_storage::{Installation, picker::Review};
    use std::fs;
    use trust_network::{Address, Authority, Id, archive::Cache};
    let tree = w.temp.0.join("garden");
    let private = tree.join("host");
    let network: Authority = store::load(&w.temp.0.join("client/networks/home"))?;
    let host = Installation::open(&private)?;
    let mira = Id::new()?;
    let mut files = host.scope(network.issuer, mira, "Files")?;
    let mut viewer = host.scope(network.issuer, mira, "Viewer")?;
    let paper = tree.join("letter");
    fs::write(&paper, b"An unpublished letter")?;
    std::os::unix::fs::symlink(&private, tree.join("shortcut"))?;
    let selection = Review::choose(&[tree], true, &[])?;
    assert_eq!(selection.files.len(), 1);
    assert_eq!(selection.skipped.len(), 2);
    let snapshots = selection.capture(&Default::default())?;
    let draft = files.draft(&snapshots[0].bytes)?;
    let token = files.bind(draft)?;
    fs::write(paper, b"Edited later")?;
    assert_eq!(files.read(token)?, b"An unpublished letter");
    assert!(viewer.bind(draft).is_err() && viewer.read(token).is_err());
    assert!(
        host.cache(4096)?
            .get(Address::of(&snapshots[0].bytes))?
            .is_none()
    );
    files.invalidate();
    assert!(files.read(token).is_err());
    Ok(())
}

#[then("two isolated applications open one signed resource and retain it independently")]
fn two_holders(w: &mut World) -> Result<()> {
    use super::resource_operators::FIRST;
    use local_storage::{Installation, cache::Saved};
    use trust_network::{
        Address, Id,
        resources::{Collection, Content, Payload, Record},
    };
    let ops = w.operators.as_ref().unwrap();
    let network = &ops.authority;
    let owner = &ops.mira;
    let c = Collection::named(owner.id(), "recordings");
    let schema = "personal/sealed-webm/1";
    ops.define(owner, c, vec![schema.into()], FIRST)?;
    let host = Installation::open(&ops.root.join("app-host"))?;
    let files = host.scope(network.issuer, owner.id(), "Files")?;
    let viewer = host.scope(network.issuer, owner.id(), "Viewer")?;
    let cache = host.cache(1024)?;
    let key = Id::new()?;
    let bytes = b"opaque ciphertext";
    let payload = Payload::of(bytes);
    let item = c.item(Address::of(b"test recording"));
    let signed = owner.sign(Record {
        item,
        schema: schema.into(),
        revision: 1,
        content: Content::Data(payload),
    })?;
    let mut route = network.open_collection(owner, c)?;
    let assignment = route.revision();
    let pin = route
        .client()
        .submit_data(assignment, signed.clone(), &bytes[..])?;
    drop(route);
    for holder in [&files, &viewer] {
        assert!(cache.open::<()>(holder, key).is_err());
        let mut connection = network.open_collection(owner, c)?;
        let mut client = connection.client();
        let mut reader = client.open_item(item, schema)?;
        assert_eq!(reader.pin(), &pin);
        assert_eq!(reader.metadata().record, signed);
        let mut data = vec![];
        reader.copy(&(), &mut data)?;
        assert!(reader.verified() && data == bytes);
        cache.pin(
            holder,
            key,
            &Saved {
                revision: pin.clone(),
                payload,
                details: (),
            },
            &data,
        )?;
    }
    assert!(
        network
            .open_collection(&ops.jo, c)
            .and_then(|mut r| r.client().inspect(item, None))
            .is_err()
    );
    cache.release(&files, key)?;
    assert!(cache.open::<()>(&files, key).is_err());
    let (saved, copy) = cache.open::<()>(&viewer, key)?;
    assert_eq!(saved.revision, pin);
    assert_eq!(copy, bytes);
    Ok(())
}

#[when("Jo stops a failed Home and chooses Shortcuts in the simulated desktop")]
fn recover_desktop(w: &mut World) -> Result<()> {
    let mut app = Command::new(binary("tn-app"))
        .args(["--desktop", "--home", "failed", "--line"])
        .current_dir(&w.temp.0)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    app.stdin.take().unwrap().write_all(
        b"host\nnext\nnext\nnext\nenter\nhost\nnext\nnext\nnext\nnext\nenter\nnext\nenter\n\
          previous\nenter\nno\nnext\nenter\nenter\nhost\nprevious\nenter\n",
    )?;
    let out = app.wait_with_output()?;
    ensure!(out.status.success());
    w.simulation = String::from_utf8(out.stdout)?;
    ensure!(!w.simulation.contains('\x1b'));
    ensure!(w.temp.0.read_dir()?.next().is_none());
    Ok(())
}

#[then("Jo can deny the overview, open Resources and exit from host settings")]
fn desktop_refusal(w: &mut World) {
    let mut frames = w.simulation.as_str();
    for marker in [
        "Home failed",
        "Host settings",
        "No Home. F10",
        "Choose Home",
        "Shortcuts / Dragon",
        "Read library overview once?",
        "Denied",
        "> Friday note",
        "Host settings",
        "> Exit",
    ] {
        frames = frames
            .split_once(marker)
            .unwrap_or_else(|| panic!("Missing {marker}"))
            .1;
    }
}
