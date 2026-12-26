use super::{Cpu, Desktop, HISTORY, INTERVAL, bytes};
use crate::desktop::{Home, sandbox, work::Work};
use app_runtime::admission::{Approval, Kind, digest};
use std::{fs, os::unix::fs::MetadataExt, time::Duration};
use trust_network::{Address, Id};

#[test]
fn release_percent_uses_measured_time_and_expires_bad_intervals() {
    let mut cpu = Cpu::new(Duration::ZERO);
    // Two turns charged by the same release account.
    cpu.record(300_000);
    cpu.sample(Duration::from_millis(240));
    assert!(cpu.history.borrow().recent.is_empty());
    cpu.record(500_000);
    cpu.sample(Duration::from_millis(1600));
    cpu.sample(Duration::from_millis(1600));
    let latest = || cpu.history.borrow().recent.back().unwrap().1;
    assert_eq!(latest(), Some(500));
    assert_eq!(cpu.history.borrow().recent.len(), 1);
    cpu.missing();
    cpu.record(1000);
    cpu.sample(3 * INTERVAL);
    assert_eq!(cpu.history.borrow().recent.back().unwrap().1, None);
    cpu.sample(4 * INTERVAL);
    assert_eq!(cpu.history.borrow().recent.back().unwrap().1, Some(0));
    cpu.record(1_000_000);
    cpu.sample(5 * INTERVAL);
    assert_eq!(cpu.history.borrow().recent.back().unwrap().1, Some(1000));
    for i in 6..=100 {
        cpu.sample(i * INTERVAL);
    }
    assert_eq!(cpu.history.borrow().recent.len(), HISTORY);
    assert_eq!(bytes(None), "—");
    assert_eq!(bytes(Some(0)), "0 B");
}

#[test]
fn closed_starter_keeps_its_package_and_drafts_across_restart() -> anyhow::Result<()> {
    let root = std::env::temp_dir().join(format!("tn-storage-{}", Id::new()?));
    let mut desk = Desktop::new(Home::None);
    let work = Work::open(&root, &root, None, false, Default::default())?;
    let data = include_bytes!("../../../../../applications/fixtures/notes.tnapp");
    let app = sandbox::checked(
        data.to_vec(),
        &Approval {
            app: "Notes".into(),
            sha256: digest(data),
            kind: Kind::Application,
        },
    )?;
    let pin = app.pin.clone();
    let release = pin.release_digest();
    let bundle = root.join("notes.tnapp");
    fs::write(&bundle, data)?;
    let package = bundle.metadata()?.blocks() * 512;
    desk.packages = Some(root.clone());
    desk.library.work = Some(work);
    desk.remember_starters(std::slice::from_ref(&app));
    desk.reconcile_storage();
    let usage = desk.measurements(release);
    assert_eq!(usage.disk, Some(package));
    assert_eq!(usage.memory, None);
    assert_eq!(usage.cpu, None);
    assert!(!usage.partial);
    let work = desk.library.work.as_ref().unwrap();
    work.save(&pin, None, b"small")?;
    let slot = fs::read_dir(root.join("work/private"))?
        .filter_map(Result::ok)
        .map(|dir| dir.path().join(Address::of(b"new").to_string()))
        .find(|path| path.is_file())
        .unwrap();
    let check = || -> anyhow::Result<u64> {
        let total = package + slot.metadata()?.blocks() * 512;
        assert_eq!(desk.measurements(release).disk, Some(total));
        Ok(total)
    };
    let small = check()?;
    work.save(&pin, None, &[247; 16_384])?;
    let large = check()?;
    assert!(large > small);
    desk.reconcile_storage();
    check()?;
    desk.library.work = Some(Work::open(&root, &root, None, false, Default::default())?);
    desk.remember_starters(&[app]);
    // Reconciliation mustn't read any draft. Even an unreadable
    // ciphertext still occupies its reported file blocks.
    fs::write(&slot, b"unreadable")?;
    desk.reconcile_storage();
    assert!(
        desk.library
            .work
            .as_ref()
            .unwrap()
            .usage
            .totals()
            .is_empty()
    );
    assert_eq!(
        desk.measurements(release).disk,
        Some(package + slot.metadata()?.blocks() * 512)
    );
    fs::remove_file(&slot)?;
    desk.reconcile_storage();
    assert_eq!(desk.measurements(release).disk, Some(package));
    fs::remove_file(&bundle)?;
    desk.reconcile_storage();
    assert!(desk.measurements(release).partial);
    assert!(
        desk.measurements(release)
            .storage()
            .join(" ")
            .contains("Installed package · —")
    );
    fs::remove_dir_all(root)?;
    Ok(())
}
