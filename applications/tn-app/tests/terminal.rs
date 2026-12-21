#![cfg(feature = "tui")]

use std::process::Command;

#[test]
fn keyboard_resize_and_restoration() {
    assert!(
        Command::new("python3")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/terminal.py"))
            .arg(env!("CARGO_BIN_EXE_tn-app"))
            .status()
            .unwrap()
            .success()
    );
}

#[cfg(feature = "component")]
#[test]
fn worker_failure_and_restart() {
    assert!(
        Command::new("python3")
            .arg("-B")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/failure.py"))
            .arg(env!("CARGO_BIN_EXE_tn-app"))
            .status()
            .unwrap()
            .success()
    );
}

#[cfg(feature = "desktop")]
#[test]
fn desktop_focus_prompt_and_recovery() {
    assert!(
        Command::new("python3")
            .arg("-B")
            .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/desktop.py"))
            .arg(env!("CARGO_BIN_EXE_tn-app"))
            .status()
            .unwrap()
            .success()
    );
}
