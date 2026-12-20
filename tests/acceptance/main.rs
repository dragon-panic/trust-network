use anyhow::{Context, Result};
use cucumber::World as _;
use std::{fmt, fs, path::PathBuf};
use trust_tests::{crypto::Id, lab::Lab};

mod accounts;
mod archive;
#[path = "../../experiments/storage/archive_distribution.rs"]
mod archive_distribution;
mod archive_groups;
mod archive_resources;
mod archive_trackers;
mod archive_trade;
mod authorization;
mod block_market;
mod cas_swarm;
mod collection_cost;
mod collection_exit;
mod collection_resolution;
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
#[path = "../../experiments/storage/merkle_load.rs"]
mod merkle_load;
mod network;
mod orders;
mod passwords;
mod personal_network;
mod personas;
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
    record_directory: Option<Box<record_directory::Trial>>,
    simulation: String,
    measurements: Vec<collection_cost::Trial>,
    handoff: Box<collection_exit::Case>,
    calendars: Box<collection_resolution::Case>,
    operators: Option<resource_operators::Operators>,
    second_network: Option<resource_operators::Operators>,
    agent: Option<tn::Agent>,
    personal: personal_network::Case,
    family: Option<(personal_network::Node, tn::Agent)>,
    passwords: passwords::Case,
    devices: devices::Case,
    transit: Option<Box<transit::Trial>>,
    private: private_collections::Case,
    transfers: selective_transfer::Case,
    temp: Sandbox,
    authorization: authorization::Case,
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
// The binaries belong to different packages. Cargo only sets CARGO_BIN_EXE
// for targets in the package owning a test. Build them once for this run.
fn binary(name: &str) -> String {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(name)
        .into_os_string()
        .into_string()
        .unwrap()
}
fn kerux_bin() -> &'static str {
    static BIN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    BIN.get_or_init(|| binary("kerux"))
}
fn share_bin() -> &'static str {
    static BIN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    BIN.get_or_init(|| binary("trust-share"))
}
fn main() {
    std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap();
    let mut build = std::process::Command::new(env!("CARGO"));
    build.args([
        "build",
        "--offline",
        "--locked",
        "--bin",
        "kerux",
        "--bin",
        "trust-share",
        "--bin",
        "tn",
        "--bin",
        "tn-app",
        "--features",
        "tn-app/files",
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
    futures::executor::block_on(
        World::cucumber()
            .max_concurrent_scenarios(4)
            .fail_on_skipped()
            .run_and_exit("features"),
    );
}
