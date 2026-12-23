//! The buyer chooses a broker and publisher outside the guest. A distribution
//! can be fully received and unpacked with no worker and no approval.
use super::sandbox;
use crate::release::read_limit as read;
use anyhow::{Context, Result, ensure};
use std::{
    ffi::OsString,
    fs,
    io::{self, Read, Write},
    path::Path,
};
use tn_app::kit;
use trust_network::{Address, Credential, Id, resources::Collection};

pub(super) fn run(command: &str, args: &[OsString]) -> Result<()> {
    let [pin, path, tail @ ..] = args else {
        anyhow::bail!("expected publisher and source")
    };
    let publisher: Credential = serde_json::from_slice(&read(Path::new(pin), 1024)?)?;
    match (command, tail) {
        ("fetch", [tracker, cache, out]) => receive(
            publisher,
            Path::new(path),
            tracker.to_str().context("tracker GUID")?.parse()?,
            Path::new(cache),
            Path::new(out),
        ),
        ("unpack", [out]) => {
            let data = read(Path::new(path), kit::MAX_PACKAGE)?;
            let checked = verify(&data, publisher)?;
            crate::storage::atomic(&std::path::absolute(out)?, checked.release, false)?;
            println!("{}", serde_json::to_string(&checked.signed.body)?);
            Ok(())
        }
        _ => anyhow::bail!("invalid release arguments"),
    }
}

fn verify(bytes: &[u8], publisher: Credential) -> Result<kit::Inspected<'_>> {
    let bundle = kit::unpack(bytes, publisher)?;
    let declared = sandbox::verify(bundle.release)?;
    let manifest = &bundle.signed.body;
    ensure!(
        declared.app == manifest.app && declared.release == manifest.version,
        "mismatched release"
    );
    Ok(bundle)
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
        item.collection == Collection::named(publisher.id, "applications"),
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
    let app = verify(&data, publisher)?.signed.body.app;
    ensure!(
        item.key == Address::of(app.to_ascii_lowercase().as_bytes()),
        "wrong application"
    );
    fs::File::create_new(output)?.write_all(&data)?;
    Ok(())
}
