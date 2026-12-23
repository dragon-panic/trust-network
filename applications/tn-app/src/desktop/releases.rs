//! Local installation operations. No guest has access to these commands.
use super::sandbox;
use app_runtime::admission::{Approval, Inventory, Kind, digest};
use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, ErrorKind, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

pub const USAGE: &str = "tn-app releases list | fetch PUBLISHER LINK TRACKER CACHE NEW_BUNDLE | unpack PUBLISHER BUNDLE NEW_FILE | inspect FILE [PREVIOUS_REPORT] | receive FILE SHA256 NEW_FILE | approve FILE SHA256 ROLE | preview FILE | preview-snapshot FILE [NETWORK SUBJECT REPORT] | install FILE | remove APP";

fn replace(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap();
    let tmp = dir.join(format!(".release-{}", std::process::id()));
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o444)
        .open(&tmp)?;
    let result = file
        .write_all(data)
        .and_then(|_| file.sync_all())
        .and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result?;
    File::open(dir)?.sync_all()
}

fn save(dir: &Path, records: &[Approval]) -> io::Result<()> {
    let bytes = serde_json::to_vec_pretty(records)?;
    Inventory::parse(&bytes)?;
    replace(&dir.join("admissions.json"), &bytes)
}

pub fn run(args: impl Iterator<Item = OsString>) -> io::Result<()> {
    let args: Vec<_> = args.collect();
    let usage = || io::Error::other(USAGE);
    let cmd = args.first().and_then(|s| s.to_str()).ok_or_else(usage)?;
    if matches!(cmd, "fetch" | "unpack") {
        return super::distribution::run(cmd, &args[1..]).map_err(io::Error::other);
    }
    let exe = std::env::current_exe()?;
    let dir = exe.parent().unwrap();
    let packages = dir.join("packages");
    if cmd == "list" && args.len() == 1 {
        let mut out = io::stdout().lock();
        for app in sandbox::discover(&packages) {
            writeln!(out, "{}", serde_json::to_string(&app.declaration)?)?;
        }
        return Ok(());
    }
    let input = args.get(1).ok_or_else(usage)?;
    let input_package = if cmd != "remove" {
        let bytes = crate::release::read(Path::new(input))?;
        let declaration = sandbox::verify(&bytes)?;
        match (cmd, &args[2..]) {
            ("inspect", [] | [_]) => {
                let requests = super::permissions::review(&declaration);
                let broad: Vec<_> = declaration
                    .features
                    .iter()
                    .chain(&declaration.optional)
                    .filter(|f| !matches!(f.as_str(), "text" | "library"))
                    .collect();
                let mut report = serde_json::json!({
                    "sha256": digest(&bytes),
                    "declaration": declaration,
                    "text_adapter": requests,
                    "broad_features": broad,
                    "control_examples": super::inspect::examples(),
                });
                if let Some(previous) = args.get(2) {
                    // An old report is a comparison aid only. It cannot authorize the package.
                    let old: serde_json::Value =
                        serde_json::from_slice(&crate::release::read(Path::new(previous))?)?;
                    let same_app = old["declaration"]["app"] == declaration.app
                        && old["declaration"]["publisher"] == report["declaration"]["publisher"];
                    let previous = old["text_adapter"]
                        .as_array()
                        .filter(|_| same_app)
                        .ok_or(ErrorKind::InvalidData)?;
                    report["added_or_changed"] = serde_json::json!(
                        requests
                            .iter()
                            .filter(|row| !previous.contains(row))
                            .collect::<Vec<_>>()
                    );
                }
                writeln!(io::stdout().lock(), "{report}")?;
                return Ok(());
            }
            ("receive", [expected, output]) if expected.to_str() == Some(&digest(&bytes)) => {
                let mut file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(output)?;
                file.write_all(&bytes)?;
                return file.sync_all();
            }
            ("approve", [expected, _]) if expected.to_str() == Some(&digest(&bytes)) => (),
            ("install" | "preview", []) | ("preview-snapshot", [] | [_, _, _]) => (),
            _ => return Err(usage()),
        }
        Some((declaration.app, bytes))
    } else if args.len() == 2 {
        None
    } else {
        return Err(usage());
    };
    // Serialize operator changes. Readers always see a complete file and
    // refuse mismatched package and approval revisions during replacement.
    let lock = File::open(dir)?;
    lock.try_lock()?;
    let mut inventory = Inventory::installed()?.0;
    let Some((app, bytes)) = input_package else {
        let name = input.to_str().ok_or_else(usage)?;
        let index = inventory
            .iter()
            .position(|r| r.app == name)
            .ok_or(ErrorKind::NotFound)?;
        inventory.remove(index);
        save(dir, &inventory)?;
        let path = packages.join(format!("{}.tnapp", name.to_ascii_lowercase()));
        if path.try_exists()? {
            fs::remove_file(path)?;
            File::open(packages)?.sync_all()?;
        }
        return Ok(());
    };
    let hash = digest(&bytes);
    if cmd == "approve" {
        let kind = match args[3].to_str() {
            Some("home") => Kind::Home,
            Some("application") => Kind::Application,
            Some("resources") => Kind::Resources,
            Some("publications") => Kind::Publications,
            _ => return Err(usage()),
        };
        let record = Approval {
            app,
            kind,
            sha256: hash,
        };
        sandbox::checked(bytes, &record)?;
        if let Some(existing) = inventory.iter_mut().find(|r| r.app == record.app) {
            if existing.kind != kind {
                return Err(ErrorKind::PermissionDenied.into());
            }
            *existing = record;
        } else {
            inventory.push(record);
        }
        return save(dir, &inventory);
    }
    let approved = inventory
        .iter()
        .find(|r| r.app == app)
        .ok_or(ErrorKind::PermissionDenied)?;
    let checked = sandbox::checked(bytes.clone(), approved)?;
    if cmd == "preview-snapshot" {
        return writeln!(
            io::stdout().lock(),
            "{}",
            checked.preview_snapshot(&args[2..])?
        );
    }
    if cmd == "preview" {
        let guest = checked.open(
            vec![],
            vec![],
            None,
            &[
                "navigation",
                "text",
                "library",
                "intents",
                "presentation",
                "editions",
                "images",
                "recipes",
                "orders",
                "prices",
                "reading",
                "recordings",
                "jobs",
                "files",
                "organize",
            ],
        )?;
        for control in guest.controls() {
            writeln!(io::stdout().lock(), "{:?}", sandbox::display(control))?;
        }
        Ok(())
    } else {
        replace(
            &packages.join(format!("{}.tnapp", app.to_ascii_lowercase())),
            &bytes,
        )
    }
}
