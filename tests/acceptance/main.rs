use anyhow::{Context, Result};
use cucumber::World as _;
use std::{fmt, fs, path::PathBuf};
use trust_internet::{crypto::Id, lab::Lab};

mod accounts;
mod archive;
mod cas_swarm;
mod cooperation;
mod file_sharing;
mod history;
mod interop;
mod media;
mod network;
mod orders;
mod screening;

struct Sandbox(PathBuf);
impl Default for Sandbox {
    fn default() -> Self {
        let path = std::env::temp_dir().join(format!("trust-spec-{}", Id::new().unwrap()));
        fs::create_dir(&path).unwrap();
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
    temp: Sandbox,
    screening: screening::Case,
    interop: interop::Case,
    net: network::Case,
    archive: archive::Case,
    orders: orders::Case,
    accounts: accounts::Case,
    optional: cooperation::Case,
    app: file_sharing::Case,
    history_fund: Option<trust_internet::crypto::Signed<trust_internet::payment::Funding>>,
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
fn main() {
    futures::executor::block_on(
        World::cucumber()
            .max_concurrent_scenarios(4)
            .fail_on_skipped()
            .run_and_exit("features"),
    );
}
