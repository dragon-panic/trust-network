//! The operator installs the worker. Only the approved component bytes and
//! selection fields travel over its private pipes.
use crate::worker::{Release, Worker};
use anyhow::{Context, Result, ensure};
use std::{
    ffi::OsString,
    fs,
    io::{self, Read, Write},
    path::Path,
    rc::Rc,
};
use tn_app::kit::{self, Approval, Project, Rectangle, Selection};
use trust_network::{
    Address, Credential, Id, Wallet, directory::TrackerHint, resources::Collection,
};

fn read(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let mut data = vec![];
    let file = fs::File::from(rustix::fs::open(
        path,
        rustix::fs::OFlags::RDONLY
            | rustix::fs::OFlags::NOFOLLOW
            | rustix::fs::OFlags::NONBLOCK
            | rustix::fs::OFlags::CLOEXEC
            | rustix::fs::OFlags::NOCTTY,
        rustix::fs::Mode::empty(),
    )?);
    ensure!(file.metadata()?.is_file(), "expected a file");
    file.take(limit as u64 + 1).read_to_end(&mut data)?;
    ensure!(data.len() <= limit, "input too large");
    Ok(data)
}

fn sample(dir: &Path) -> Result<()> {
    fs::create_dir(dir)?;
    let dev = Wallet::new()?;
    let project = Project::sample()?;
    let item = Collection::named(dev.id(), "applications").item(Address::of(b"crop"));
    // A local preview needs no tracker or network service.
    let tracker = TrackerHint {
        primary: Id::new()?,
        busy: None,
    };
    fs::write(
        dir.join("publisher.json"),
        serde_json::to_vec(&dev.credential())?,
    )?;
    let panels = item.collection.item(Address::of(b"panels"));
    let estimator = Project::estimator()?.build(&dev, panels, "1.0", None, tracker.clone())?;
    fs::write(dir.join("panels-1.0.tnp"), estimator.file)?;
    let square = item.collection.item(Address::of(b"square"));
    let release = Project::square()?.build(&dev, square, "1.0", None, tracker.clone())?;
    fs::write(dir.join("square-1.0.tnp"), release.file)?;
    let mut prior = None;
    for version in ["1.3", "1.4"] {
        let release = project.build(&dev, item, version, prior.as_ref(), tracker.clone())?;
        prior = Some(release.link.pin(dev.credential(), item)?);
        fs::write(dir.join(format!("crop-{version}.tnp")), release.file)?;
    }
    Ok(())
}

fn confirm(action: &str) -> Result<()> {
    print!("{action} this exact fixture with the listed permissions? [yes/no] ");
    io::stdout().flush()?;
    let mut text = String::new();
    io::stdin().read_line(&mut text)?;
    ensure!(text.trim() == "yes", "declined");
    Ok(())
}

// The local broker knows the selected supplier. The reader has no network
// credential and accepts only the requested, independently verified objects.
fn receive(
    publisher: Credential,
    path: &Path,
    tracker: Id,
    cache: &Path,
    output: &Path,
) -> Result<()> {
    let link: kit::PublicLink = serde_json::from_slice(&read(path, 32768)?)?;
    ensure!(
        link.tracker.primary == tracker && link.tracker.busy.is_none(),
        "unapproved tracker"
    );
    let item = link.record.body.item;
    ensure!(
        item.collection == Collection::named(publisher.id, "applications")
            && ["crop", "square", "panels"]
                .iter()
                .any(|name| item.key == Address::of(name.as_bytes())),
        "unexpected application"
    );
    link.pin(publisher, item)?;
    fs::create_dir_all(cache)?;
    let mut input = io::stdin().lock();
    let mut remaining = 1024;
    let data = link.recover(publisher, item, |hash| {
        ensure!(remaining > 0, "package graph too large");
        remaining -= 1;
        let file = cache.join(hash.to_string());
        if file.try_exists()? {
            let bytes = read(&file, 4096)?;
            ensure!(Address::of(&bytes) == hash, "invalid cached object");
            return Ok(bytes);
        }
        println!("{hash}");
        io::stdout().flush()?;
        let mut size = [0; 4];
        input.read_exact(&mut size)?;
        let size = u32::from_be_bytes(size) as usize;
        ensure!(size != 0, "delivery pending at {hash}");
        ensure!(size <= 4096, "oversized trial object");
        let mut bytes = vec![0; size];
        input.read_exact(&mut bytes)?;
        ensure!(Address::of(&bytes) == hash, "object mismatch");
        fs::File::create_new(file)?.write_all(&bytes)?;
        Ok(bytes)
    })?;
    let app = kit::inspect(&data, publisher)?.signed.body.app;
    ensure!(
        item.key == Address::of(app.to_ascii_lowercase().as_bytes()),
        "wrong application"
    );
    fs::File::create_new(output)?.write_all(&data)?;
    Ok(())
}

pub fn run(args: impl Iterator<Item = OsString>) -> Result<()> {
    let args = args.collect::<Vec<_>>();
    let usage = "--package estimate PUBLISHER DIR | sample DIR | inspect PUBLISHER PACKAGE | preview PUBLISHER PACKAGE | receive PUBLISHER LINK TRACKER CACHE OUTPUT | install PUBLISHER PACKAGE NEW_DIR | open PUBLISHER DIR [private-fixture [PROJECT]]";
    if let [action, dir] = args.as_slice()
        && action == "sample"
    {
        return sample(Path::new(dir));
    }
    let [action, pin, path, tail @ ..] = args.as_slice() else {
        anyhow::bail!("{usage}")
    };
    let publisher: Credential = serde_json::from_slice(&read(Path::new(pin), 1024)?)?;
    if action == "receive"
        && let [tracker, cache, output] = tail
    {
        return receive(
            publisher,
            Path::new(path),
            tracker.to_str().context("tracker ID")?.parse()?,
            Path::new(cache),
            Path::new(output),
        );
    }
    let file = if action == "open" || action == "develop" || action == "estimate" {
        Path::new(path).join("package")
    } else {
        path.into()
    };
    let data = read(&file, kit::MAX_PACKAGE)?;
    let package = kit::inspect(&data, publisher)?;
    let m = &package.signed.body;
    println!(
        "{}",
        serde_json::json!({"publisher":publisher,"manifest":m,"package":package.digest})
    );
    let private = matches!(tail, [option] | [option, _] if option == "private-fixture");
    match (action.to_str(), tail) {
        (Some("inspect"), []) => return Ok(()),
        (Some("install"), [dir]) => {
            confirm("Install")?;
            let approval = package.approve(&m.capabilities)?;
            let dest = Path::new(dir);
            fs::create_dir(dest)?;
            fs::write(dest.join("package"), &data)?;
            fs::write(dest.join("approval"), serde_json::to_vec(&approval)?)?;
            return Ok(());
        }
        (Some("estimate"), []) if m.app == "Panels" => check_install(path, &package)?,
        _ if m.app == "Panels" => anyhow::bail!("use estimate with an installed estimator"),
        (Some("preview"), []) => confirm("Preview")?,
        (Some("open"), _) if private || tail.is_empty() => check_install(path, &package)?,
        (Some("develop"), []) => check_install(path, &package)?,
        _ => anyhow::bail!("{usage}"),
    }
    fn check_install(path: &OsString, package: &kit::Inspected) -> Result<()> {
        let approval: Approval =
            serde_json::from_slice(&read(&Path::new(path).join("approval"), 4096)?)?;
        ensure!(
            package.authorized(&approval),
            "approval for another release"
        );
        Ok(())
    }
    let mut worker = Worker::spawn(Some(Rc::new(Release {
        name: m.app.clone(),
        bytes: package.component.to_vec(),
    })))?;
    if action == "estimate" {
        use tn_app::estimate::{Fields, View};
        let mut buf = Vec::new();
        io::stdin().take(65537).read_to_end(&mut buf)?;
        ensure!(buf.len() <= 65536, "estimate input too large");
        let batch: Vec<Fields> = serde_json::from_slice(&buf)?;
        ensure!((1..=256).contains(&batch.len()), "invalid field count");
        let mut results = Vec::new();
        for fields in batch {
            let expected = fields.expected()?;
            let view = worker
                .call::<Option<View>>(&fields)?
                .context("invalid fields")?;
            ensure!(view == expected, "unexpected component response");
            results.push(view);
        }
        println!("{}", serde_json::to_string(&results)?);
        return Ok(());
    }
    let manual_allowed = m.capabilities.iter().any(|c| c == "manual-rectangle");
    if action == "develop" {
        let mut input = Vec::new();
        io::stdin().take(1025).read_to_end(&mut input)?;
        ensure!(input.len() <= 1024, "selection too large");
        let selection: Selection = serde_json::from_slice(&input)?;
        ensure!(
            selection.width > 0
                && selection.height > 0
                && (selection.manual.is_none() || manual_allowed),
            "invalid selection"
        );
        if let Some(prior) = selection.prior {
            prior.check(selection.width, selection.height)?;
        }
        let crop = worker
            .call::<Option<Rectangle>>(&selection)?
            .context("rectangle declined")?;
        crop.check(selection.width, selection.height)?;
        println!("{}", serde_json::to_string(&crop)?);
        return Ok(());
    }
    let mut line = String::new();
    let height = if private { 96 } else { 128 };
    if !manual_allowed {
        print!("Press Enter for the centered square > ");
    } else {
        print!("Left top width height on the 128 x {height} example > ");
    }
    io::stdout().flush()?;
    io::stdin().read_line(&mut line)?;
    let fields = line
        .split_whitespace()
        .map(str::parse::<u32>)
        .collect::<Result<Vec<_>, _>>()?;
    let prior = if let [_, project] = tail {
        let (digest, crop): (Address, Rectangle) =
            serde_json::from_slice(&read(Path::new(project), 1024)?)?;
        ensure!(
            digest == Address::of(&kit::private_fixture()),
            "project refers to a different original"
        );
        crop.check(128, height)?;
        Some(crop)
    } else {
        None
    };
    let manual = match fields.as_slice() {
        [left, top, width, h] if manual_allowed => Some(Rectangle {
            left: *left,
            top: *top,
            width: *width,
            height: *h,
        }),
        [] if prior.is_some() || !manual_allowed => None,
        _ if !manual_allowed => anyhow::bail!("editor takes no manual selection"),
        _ => anyhow::bail!("expected four integers"),
    };
    let selection = Selection {
        width: 128,
        height,
        prior,
        manual,
    };
    let crop = worker
        .call::<Option<Rectangle>>(&selection)?
        .context("rectangle declined")?;
    crop.check(128, height)?;
    if private {
        // Only a deterministic local fixture is available. Pixels never
        // cross the worker boundary.
        let photo = kit::private_fixture();
        println!("{} x {}", crop.width, crop.height);
        print!("{}", kit::preview(&photo, 128, 96, crop)?);
    }
    println!("{}", serde_json::to_string(&crop)?);
    Ok(())
}
