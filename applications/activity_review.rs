//! Shared terminal entry point. This command runs before either application
//! opens a home, selects a persona or launches an application.
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeSet,
    ffi::OsString,
    fs,
    io::{Read, Write},
    os::unix::fs::MetadataExt,
    path::Path,
};
use trust_network::{
    Address, Id,
    activity::{
        Scope, Snapshot,
        offline::{Filter, ReviewCopy, Summary},
    },
};

pub const USAGE: &str = "review NETWORK SUBJECT REPORT... [--app NAME] [--operation NAME] [--decision STATE] [--provider GUID] [--resource DIGEST|GUID] [--from SECONDS] [--until SECONDS] [--trace]";

pub(crate) fn input(path: &Path, budget: &mut u64) -> Result<Vec<u8>> {
    let before = fs::symlink_metadata(path)?;
    ensure!(before.is_file(), "expected a regular activity report");
    let file = fs::File::open(path)?;
    let meta = file.metadata()?;
    ensure!(
        meta.is_file()
            && meta.ino() == before.ino()
            && meta.dev() == before.dev()
            && meta.uid() == fs::metadata("/proc/self")?.uid()
            && meta.mode() & 0o077 == 0,
        "expected a private activity report"
    );
    let mut bytes = Vec::new();
    file.take(*budget + 1).read_to_end(&mut bytes)?;
    *budget = budget
        .checked_sub(bytes.len() as u64)
        .context("activity reports exceed 16 MiB")?;
    Ok(bytes)
}

pub fn read(args: &[OsString]) -> Result<Summary> {
    let [network, subject, rest @ ..] = args else {
        anyhow::bail!(USAGE)
    };
    let mut filter = Filter::new(
        network.to_str().context(USAGE)?.parse()?,
        subject.to_str().context(USAGE)?.parse()?,
    );
    let mut paths = Vec::new();
    let mut args = rest.iter();
    let mut seen = BTreeSet::new();
    while let Some(arg) = args.next() {
        let Some(flag) = arg.to_str().filter(|s| s.starts_with("--")) else {
            paths.push(Path::new(arg));
            continue;
        };
        ensure!(seen.insert(flag), "duplicate option");
        if flag == "--trace" {
            filter.trace = true;
            continue;
        }
        let value = args.next().and_then(|a| a.to_str()).context(USAGE)?;
        match flag {
            "--app" => {
                let name = serde_json::Value::from(value);
                if let Ok(source) = serde_json::from_value(name.clone()) {
                    filter.source = Some(source);
                } else {
                    filter.guest = Some(serde_json::from_value(name)?);
                }
            }
            "--operation" => filter.operation = Some(serde_json::from_value(value.into())?),
            "--decision" => filter.decision = Some(serde_json::from_value(value.into())?),
            "--provider" => filter.provider = Some(value.parse()?),
            "--resource" => {
                filter.resource = Some(match value.parse::<Id>() {
                    Ok(collection) => Scope::Collection(collection),
                    Err(_) => Scope::Item(value.parse()?),
                })
            }
            "--from" => filter.from = Some(value.parse()?),
            "--until" => filter.until = Some(value.parse()?),
            _ => anyhow::bail!(USAGE),
        }
    }
    ensure!(!paths.is_empty(), USAGE);
    let mut merged = Snapshot::default();
    let mut reports = BTreeSet::new();
    let mut budget = 16 << 20;
    let mut missing = Vec::new();
    for (index, path) in paths.iter().enumerate() {
        let bytes = match input(path, &mut budget) {
            Err(err) if err.downcast_ref::<std::io::Error>().is_some() => {
                missing.push(index + 1);
                continue;
            }
            result => result?,
        };
        if !reports.insert(Address::of(&bytes)) {
            continue;
        }
        if let Ok(mut snapshot) = Snapshot::decode(&bytes) {
            merged.gaps = merged.gaps.saturating_add(snapshot.gaps);
            merged.truncated = merged.truncated.saturating_add(snapshot.truncated);
            merged.events.append(&mut snapshot.events);
        } else if let Ok(copy) = ReviewCopy::decode(&bytes) {
            ensure!(paths.len() == 1, "review a synchronized copy separately");
            return filter.summarize_copy(&copy);
        } else {
            missing.push(index + 1);
        }
    }
    merged.gaps = merged.gaps.saturating_add(missing.len() as u64);
    let mut summary = filter.summarize(&merged)?;
    summary.coverage.unavailable_reports = missing;
    Ok(summary)
}

pub fn run(args: &[OsString]) -> Result<()> {
    let summary = read(args)?;
    let mut out = std::io::stdout().lock();
    serde_json::to_writer(&mut out, &summary)?;
    writeln!(out)?;
    Ok(())
}
