mod handoff;
use super::{World, binary};
use anyhow::{Result, ensure};
use cucumber::{then, when};
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn simulate(w: &mut World, commands: &str) -> Result<()> {
    let mut app = Command::new(binary("tn-app"))
        .args(["--demo", "--line"])
        .current_dir(&w.temp.0)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    app.stdin.take().unwrap().write_all(commands.as_bytes())?;
    let out = app.wait_with_output()?;
    ensure!(out.status.success());
    w.simulation = String::from_utf8(out.stdout)?;
    ensure!(w.simulation.starts_with("TN Simulation"));
    ensure!(!w.simulation.contains('\x1b'));
    ensure!(w.temp.0.read_dir()?.next().is_none());
    Ok(())
}

#[when("Jo selects the second recording row, redraws, approves a preview and returns")]
fn controls(w: &mut World) -> Result<()> {
    simulate(w, "enter\nenter\nnext\nredraw\nenter\nyes\nback\nquit\n")
}

#[then("the desktop keeps the recording selected and opens only one preview")]
fn selection(w: &mut World) {
    let (before, after) = w
        .simulation
        .split_once("Read Trio recording once?")
        .unwrap();
    assert_eq!(before.matches("> Trio recording").count(), 2);
    assert_eq!(after.matches("> Read-only preview").count(), 1);
    assert!(
        after
            .rsplit("TN Simulation")
            .next()
            .unwrap()
            .contains("> Trio recording")
    );
}

#[when("Jo declines a preview, answers again and selects the recording afresh")]
fn retry(w: &mut World) -> Result<()> {
    simulate(w, "enter\nenter\nnext\nenter\nno\nyes\nenter\nyes\nquit\n")
}

#[then("only the new request and approval open a preview")]
fn approval(w: &mut World) {
    let (before, after) = w
        .simulation
        .rsplit_once("Read Trio recording once?")
        .unwrap();
    assert!(before.contains("Denied") && before.contains("No matching control"));
    assert!(!before.contains("Read-only preview"));
    assert_eq!(after.matches("> Read-only preview").count(), 1);
}

#[when("Jo changes persona from a recording approval and tries the old answer")]
fn change(w: &mut World) -> Result<()> {
    simulate(
        w,
        "enter\nenter\nnext\nenter\nhost\nenter\nnext\nenter\nyes\nenter\nenter\nyes\nquit\n",
    )
}

#[then("the other persona starts without a selection and needs a fresh approval")]
fn cancellation(w: &mut World) {
    let (before, after) = w.simulation.split_once("Personal / Nightingale").unwrap();
    assert!(before.contains("Read Trio recording once?"));
    assert!(!after.contains("> Trio recording"));
    assert!(after.contains("No matching control"));
    let (pending, accepted) = after.split_once("Read Friday note once?").unwrap();
    assert!(!pending.contains("Read-only preview"));
    assert!(accepted.contains("Read-only preview"));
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
        .args(["--demo", "--home", "failed", "--line"])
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

#[then("Jo can resume the same recording but another persona or revision starts at zero")]
fn position(w: &mut World) -> Result<()> {
    use local_storage::Installation;
    use tn_app::position::Position;
    use trust_network::{
        Address, Id, Wallet,
        resources::{Collection, Content, Payload, Record},
    };
    let host = Installation::open(&w.temp.0.join("host"))?;
    let network = Wallet::new()?.credential();
    let other = Wallet::new()?.credential();
    let owner = Wallet::new()?;
    let jo = Id::new()?;
    let cut = Record {
        item: Collection::named(owner.id(), "recordings").item(Address::of(b"trio")),
        schema: "personal/sealed-webm/1".into(),
        revision: 1,
        content: Content::Data(Payload::of(b"the same bytes")),
    };
    let first = owner.sign(cut.clone())?;
    let next = owner.sign(Record { revision: 2, ..cut })?;
    let open = |network, persona, cut| Position::open(&host, network, persona, cut, 4);
    let mut current = open(network, jo, &first)?;
    current.remember(2)?;
    assert!(current.remember(4).is_err());
    drop(current);
    assert_eq!(open(network, owner.id(), &first)?.current(), 0);
    assert_eq!(open(other, jo, &first)?.current(), 0);
    assert_eq!(open(network, jo, &next)?.current(), 0);
    let mut replacement = open(network, jo, &first)?;
    assert_eq!(replacement.current(), 2);
    replacement.remember(0)?;
    assert_eq!(open(network, jo, &first)?.current(), 0);
    Ok(())
}

#[when("Jo opens Desktop budget during a preview, chooses Economical and restores Automatic")]
fn change_budget(w: &mut World) -> Result<()> {
    simulate(
        w,
        "enter\nenter\nnext\nenter\nhost\nprevious\nprevious\nenter\nnext\nenter\nprevious\nenter\nback\nback\nyes\nenter\nno\nquit\n",
    )
}

#[then("the old answer opens nothing and the same recording still needs approval")]
fn budget_confers_no_access(w: &mut World) {
    let (_, limits) = w
        .simulation
        .split_once("Desktop budget · all apps\n>")
        .unwrap();
    assert!(limits.contains("0/3 workers"));
    assert!(limits.contains("0/10 workers"));
    assert!(limits.contains("No matching control"));
    assert_eq!(w.simulation.matches("Read Trio recording once?").count(), 2);
    assert!(!w.simulation.contains("Read-only preview"));
}

#[when("Jo opens service usage and network connection separately from the host controls")]
fn managers_absent(w: &mut World) -> Result<()> {
    simulate(w, "system\nback\nusage\nback\nconnection\nquit\n")
}

#[when("Jo opens the inspector from a recording selection with no manager installed")]
fn inspector_without_manager(w: &mut World) -> Result<()> {
    simulate(
        w,
        "enter\nenter\nnext\ninspect\nnext\nenter\nback\nback\nquit\n",
    )
}

#[then("inspecting permissions keeps the recording selected without opening it")]
fn inspector_keeps_focus(w: &mut World) {
    assert!(w.simulation.contains("Inspect · Network"));
    assert!(w.simulation.contains("Inspect · Permissions"));
    assert!(!w.simulation.contains("Read Trio recording once?"));
    assert!(!w.simulation.contains("Read-only preview"));
    assert!(
        w.simulation
            .rsplit("TN Simulation")
            .next()
            .unwrap()
            .contains("> Trio recording")
    );
}

#[then("the desktop reports no workers or network and reveals no private work")]
fn empty_managers(w: &mut World) {
    assert!(w.simulation.contains("0 workers in this desktop"));
    assert!(w.simulation.contains("System Manager · Running"));
    let (_, usage) = w
        .simulation
        .split_once("System Manager · Service usage")
        .unwrap();
    let (usage, view) = usage.split_once("System Manager · Connection").unwrap();
    assert!(usage.contains("No matching provider activity observed."));
    assert!(!usage.contains("Switch network"));
    assert!(view.contains("Simulation only. No network selected."));
    assert!(view.contains("Network connection"));
    assert!(!view.contains("Pinned IRS"));
}
