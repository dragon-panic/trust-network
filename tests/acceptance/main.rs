use anyhow::{Context, Result};
use cucumber::World as _;
use std::{cell::Cell, fmt, fs, io::Write, path::PathBuf, process::Command, rc::Rc, time::Instant};
use trust_tests::{crypto::Id, lab::Lab};

mod accounts;
#[path = "../fixtures/application_bundles.rs"]
mod application_bundles;
mod archive;
mod archive_distribution;
mod archive_groups;
mod archive_resources;
mod archive_trackers;
mod archive_trade;
mod authorization;
mod block_market;
mod cas_swarm;
mod channels;
mod collection_cost;
mod collection_exit;
mod collection_resolution;
mod contributions;
mod cooperation;
mod devices;
mod estimator;
mod exits;
mod federation;
mod file_sharing;
mod history;
mod identity_resources;
mod interop;
mod key_recognition;
mod local_applications;
mod media;
mod merkle_load;
mod network;
mod orders;
mod passwords;
mod personal_network;
mod personas;
mod portable;
mod private_collections;
mod publications;
mod record_directory;
mod recovery;
mod recovery_app;
mod resource_access;
mod resource_actions;
mod resource_contracts;
mod resource_operators;
mod screening;
mod selective_transfer;
mod service_registration;
mod tn;
mod transit;
mod voluntary_support;

// Wait for the first invalid Unix second. Never sleep indefinitely if a
// provider returns a bogus timestamp or the host clock moves backwards.
fn wait_until(second: u64) -> Result<()> {
    use std::time::{Duration, UNIX_EPOCH};
    let remaining = Duration::from_secs(second).saturating_sub(UNIX_EPOCH.elapsed()?);
    anyhow::ensure!(
        remaining <= Duration::from_secs(10),
        "unexpected expiry {second}"
    );
    std::thread::sleep(remaining);
    Ok(())
}

struct Sandbox(PathBuf);
impl Default for Sandbox {
    fn default() -> Self {
        let path = std::env::temp_dir().join(format!("trust-spec-{}", Id::new().unwrap()));
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
}
impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(cucumber::World, Default)]
struct World {
    started: Option<Instant>,
    edits: Option<Box<tn::notes::edits::Trial>>,
    friday: Option<(
        trust_network::activity::Capture,
        trust_network::activity::Trace,
    )>,
    record_directory: Option<Box<record_directory::Trial>>,
    simulation: String,
    measurements: Vec<collection_cost::Trial>,
    handoff: Box<collection_exit::Case>,
    calendars: Box<collection_resolution::Case>,
    operators: Option<resource_operators::Operators>,
    contributions: Option<Box<contributions::Trial>>,
    second_network: Option<resource_operators::Operators>,
    agent: Option<tn::Agent>,
    personal: personal_network::Case,
    family: Option<(personal_network::Node, tn::Agent)>,
    passwords: passwords::Case,
    transit: Option<Box<transit::Trial>>,
    private: private_collections::Case,
    transfers: selective_transfer::Case,
    temp: Sandbox,
    authorization: authorization::Case,
    workshop: Option<Box<channels::Workshop>>,
    contracts: Box<resource_contracts::Case>,
    resources: identity_resources::Case,
    access: Box<resource_access::Case>,
    actions: resource_actions::Case,
    screening: screening::Case,
    interop: interop::Case,
    recovery: Option<Box<recovery::Case>>,
    loss: recovery_app::Loss,
    keys: key_recognition::Case,
    net: network::Case,
    archive: Box<archive::Case>,
    orders: orders::Case,
    accounts: accounts::Case,
    optional: cooperation::Case,
    app: file_sharing::Case,
    history_fund: Option<trust_tests::crypto::Signed<trust_tests::payment::Funding>>,
    lab: Option<Lab>,
}
impl fmt::Debug for World {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scenario")
            .field("workspace", &self.temp.0)
            .finish()
    }
}
impl World {
    fn init(&mut self, application: bool) -> Result<()> {
        self.lab = Some(Lab::initialize(&self.temp.0.join("village"), application)?);
        Ok(())
    }
    fn lab(&self) -> Result<&Lab> {
        self.lab.as_ref().context("network not initialized")
    }
}
// The offline launcher injects a directory of finished programs. Direct
// Cargo runs use the profile directory containing the test executable.
fn programs() -> PathBuf {
    std::env::var_os("TN_TEST_BIN")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap()
                .parent()
                .unwrap()
                .to_owned()
        })
}

fn root() -> PathBuf {
    std::env::current_dir().expect("test workspace")
}

fn binary(name: &str) -> String {
    programs()
        .join(name)
        .into_os_string()
        .into_string()
        .unwrap()
}
fn service_fixture() -> &'static str {
    static BIN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    BIN.get_or_init(|| binary("service-fixture"))
}
fn share_bin() -> &'static str {
    static BIN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    BIN.get_or_init(|| binary("trust-share"))
}
// Cargo exports metadata for this test package. Do not present it as
// user configuration to the nested builds. In particular, ring tracks
// CARGO_MANIFEST_DIR and the package version as build script inputs.
fn cargo() -> Command {
    let mut cmd = Command::new(env!("CARGO"));
    for (key, _) in std::env::vars_os() {
        let name = key.as_encoded_bytes();
        if name.starts_with(b"CARGO_MANIFEST_") || name.starts_with(b"CARGO_PKG_") {
            cmd.env_remove(key);
        }
    }
    cmd
}

// A standalone `cargo test` has no preparation step. Cargo only exposes
// CARGO_BIN_EXE for binaries belonging to the package that owns the test.
fn prepare_for_cargo_test() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap();
    let mut build = cargo();
    build.args([
        "build",
        "--offline",
        "--locked",
        "--bin",
        "service-fixture",
        "--bin",
        "trust-share",
        "--bin",
        "tn",
        "--bin",
        "tn-app",
        "--features",
        "tn-app/desktop,trust-tests/service-fixtures",
        "--bin",
        "tn-agent",
        "--bin",
        "tn-node",
        "--bin",
        "tn-recovery",
    ]);
    if !cfg!(debug_assertions) {
        build.arg("--release");
    }
    assert!(
        build.status().unwrap().success(),
        "building test executables"
    );
    let mut reader = cargo();
    reader.args([
        "build",
        "--offline",
        "--locked",
        "-p",
        "trust-tests",
        "--example",
        "note-reader",
    ]);
    if !cfg!(debug_assertions) {
        reader.arg("--release");
    }
    assert!(
        reader.status().unwrap().success(),
        "building the note reader"
    );
    let mut client = cargo();
    client
        .args([
            "build",
            "--locked",
            "--offline",
            "--manifest-path",
            "tests/architecture/consumer/Cargo.toml",
            "--target-dir",
        ])
        .arg(programs().parent().unwrap());
    if !cfg!(debug_assertions) {
        client.arg("--release");
    }
    assert!(
        client.status().unwrap().success(),
        "building outside client"
    );
}

fn main() {
    let timed = std::env::var_os("TN_TEST_TIMINGS").is_some();
    if std::env::var_os("TN_TEST_BIN").is_none() {
        let start = Instant::now();
        prepare_for_cargo_test();
        if timed {
            record(serde_json::json!({
                "phase": "executables", "ms": start.elapsed().as_millis(), "passed": true,
            }));
        }
    }
    // Synchronous steps share the executor. Overlapping hooks would bill
    // each scenario for its neighbors' work in a timing run.
    let serial = timed || std::env::var_os("TN_TEST_WORKER").is_some();
    let runner = World::cucumber().max_concurrent_scenarios(if serial { 1 } else { 4 });
    if !timed {
        return futures::executor::block_on(runner.fail_on_skipped().run_and_exit("features"));
    }
    let count = Rc::new(Cell::new(0usize));
    let completed = count.clone();
    let start = Instant::now();
    futures::executor::block_on(
        runner
            .before(|_, _, _, world| {
                world.started = Some(Instant::now());
                Box::pin(async {})
            })
            .after(move |feature, _, scenario, outcome, world| {
                completed.set(completed.get() + 1);
                if let Some(started) = world.and_then(|w| w.started.take()) {
                    let path = feature.path.as_deref().and_then(|p| {
                        if p.is_relative() {
                            Some(p.strip_prefix(".").unwrap_or(p))
                        } else {
                            p.strip_prefix(std::env::current_dir().ok()?).ok()
                        }
                    });
                    record(serde_json::json!({
                        "phase": "scenario",
                        "feature": path.and_then(|p| p.to_str()).unwrap_or(&feature.name),
                        "line": scenario.position.line,
                        "name": scenario.name,
                        "passed": matches!(outcome, cucumber::event::ScenarioFinished::StepPassed),
                        "ms": started.elapsed().as_millis(),
                    }));
                }
                Box::pin(async {})
            })
            .fail_on_skipped()
            .run_and_exit("features"),
    );
    record(serde_json::json!({
        "phase": "acceptance", "ms": start.elapsed().as_millis(), "scenarios": count.get(),
    }));
}

fn record(data: serde_json::Value) {
    // Keep each record in one write even when stdout and stderr share a pipe.
    std::io::stderr()
        .write_all(format!("tn-time {data}\n").as_bytes())
        .expect("writing timing record");
}
