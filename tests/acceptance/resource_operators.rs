//! A network operator and two independent storage processes. Only the
//! provisioning harness can open all three homes.
use super::service_fixture;
use anyhow::{Context, Result, ensure};
use circuit::Ncs;
use directory::{ChangeProof, Directory, KeyChange, Locator, Registration};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use trust_network::{
    Authority, Id, Wallet,
    resources::{Collection, Definition},
};

pub const FIRST: &str = "cooperative";
pub const SECOND: &str = "studio";
const NETWORK: &str = "network";

#[derive(Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdsEvidence {
    pub caller: Id,
    pub limited: bool,
    pub operation: String,
    pub collection: Id,
    pub ok: bool,
}

pub struct Operators {
    pub root: PathBuf,
    running: BTreeMap<&'static str, Child>,
    pub network: Wallet,
    pub authority: Authority,
    pub directory: Directory,
    pub mira: Wallet,
    pub jo: Wallet,
    hosts: BTreeMap<&'static str, Wallet>,
    observe_first: bool,
}

impl Drop for Operators {
    fn drop(&mut self) {
        for child in self.running.values_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Operators {
    pub fn new(root: &Path) -> Result<Self> {
        let network = Wallet::new()?;
        let authority = Authority::local(network.credential(), &root.join("network-pipe"))?;
        let providers = root.join(NETWORK).join("providers");
        let directory = Directory::attach(&providers, network.credential());
        let ncs = Ncs::at(&providers, network.credential());
        let mut ops = Self {
            root: root.into(),
            running: BTreeMap::new(),
            network,
            authority,
            directory,
            mira: Wallet::new()?,
            jo: Wallet::new()?,
            hosts: BTreeMap::from([(FIRST, Wallet::new()?), (SECOND, Wallet::new()?)]),
            observe_first: false,
        };
        let admin = &ops.network;
        for actor in [admin, &ops.mira, &ops.jo]
            .into_iter()
            .chain(ops.hosts.values())
        {
            let proof = actor.sign(Registration {
                network: admin.id(),
                recovery: admin.credential(),
            })?;
            ops.directory.register(admin, proof, ops.locator(FIRST))?;
            ncs.permit(
                admin,
                trust_network::Id::new()?,
                actor.id(),
                admin.id(),
                true,
            )?;
            for host in ops.hosts.values() {
                ncs.permit(
                    admin,
                    trust_network::Id::new()?,
                    actor.id(),
                    host.id(),
                    true,
                )?;
            }
        }
        for name in [NETWORK, FIRST, SECOND] {
            let home = root.join(name);
            fs::create_dir_all(&home)?;
            let wallet = if name == NETWORK {
                admin
            } else {
                &ops.hosts[name]
            };
            let pins = serde_json::json!({
                "profile":"tn/operators/1","collection":admin.id(),
                "roles":{"network":admin.credential(),"ids":wallet.credential()},
                "networks":{"village":ops.authority},
            });
            fs::write(home.join("attachment.json"), serde_json::to_vec(&pins)?)?;
            fs::write(home.join("wallet.json"), serde_json::to_vec(wallet)?)?;
        }
        for name in [NETWORK, FIRST, SECOND] {
            ops.start(name)?;
        }
        Ok(ops)
    }

    fn endpoint(&self, name: &str) -> PathBuf {
        self.root.join(format!("{name}-pipe"))
    }
    pub fn enable_evidence(&mut self) -> Result<()> {
        self.stop(FIRST)?;
        self.observe_first = true;
        self.start(FIRST)
    }
    pub fn evidence(&self) -> Result<Vec<IdsEvidence>> {
        let log = fs::read_to_string(self.root.join(FIRST).join("ids-evidence.jsonl"))?;
        Ok(log
            .lines()
            .map(serde_json::from_str)
            .collect::<serde_json::Result<_>>()?)
    }
    pub fn start(&mut self, name: &'static str) -> Result<()> {
        ensure!(!self.running.contains_key(name), "operator already running");
        let path = self.endpoint(name);
        let role = if name == NETWORK { NETWORK } else { "ids" };
        let mut command = Command::new(service_fixture());
        command.env_remove("TN_TEST_IDS_EVIDENCE");
        if self.observe_first && name == FIRST {
            command.env("TN_TEST_IDS_EVIDENCE", "1");
        }
        let child = command
            .env("TN_COUNTERS", self.root.join("traffic"))
            .args(["operator", "serve"])
            .arg(self.root.join(name))
            .arg(role)
            .arg(&path)
            .stdin(Stdio::null())
            .spawn()?;
        self.running.insert(name, child);
        let start = Instant::now();
        loop {
            ensure!(
                self.running.get_mut(name).unwrap().try_wait()?.is_none(),
                "{name} exited"
            );
            if let Ok(file) = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(path.join("listen"))
                && file.try_lock().is_err()
            {
                return Ok(());
            }
            ensure!(
                start.elapsed() < Duration::from_secs(10),
                "waiting for {name}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    pub fn stop(&mut self, name: &str) -> Result<()> {
        let mut child = self
            .running
            .remove(name)
            .context("operator already offline")?;
        child.kill()?;
        child.wait()?;
        Ok(())
    }
    pub fn rotate_mira(&mut self) -> Result<Wallet> {
        let previous = self.authority.resolve(self.mira.id())?;
        assert_eq!(previous.credential, self.mira.credential());
        let next = Wallet::for_id(self.mira.id())?;
        let change = KeyChange {
            network: self.network.id(),
            previous: previous.credential,
            next: next.credential(),
            expected_revision: previous.credential_revision,
        };
        self.directory.change(
            &self.network,
            ChangeProof {
                approval: self.mira.sign(change.clone())?,
                possession: next.sign(change)?,
            },
        )?;
        assert_eq!(
            self.authority.resolve(next.id())?.credential,
            next.credential()
        );
        Ok(std::mem::replace(&mut self.mira, next))
    }

    pub fn locator(&self, name: &str) -> Locator {
        Locator {
            ids: self.hosts[name].credential(),
            access_point: self.endpoint(name).to_string_lossy().into_owned(),
        }
    }
    pub fn define(
        &self,
        owner: &Wallet,
        collection: Collection,
        schemas: Vec<String>,
        name: &str,
    ) -> Result<()> {
        self.directory.assign(
            &self.network,
            owner.id(),
            collection.collection,
            0,
            self.locator(name),
        )?;
        let mut route = self.authority.open_collection(owner, collection)?;
        route.client().define(Definition {
            metadata: Default::default(),
            collection,
            schemas,
        })
    }
}

impl Operators {
    pub fn command(&self, args: &[&str]) -> Result<Vec<u8>> {
        let output = Command::new(service_fixture())
            .arg("operator")
            .args(args)
            .current_dir(&self.root)
            .output()?;
        ensure!(
            output.status.success(),
            "operator {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(output.stdout)
    }

    pub fn export(
        &self,
        name: &str,
        destination: Option<&str>,
    ) -> Result<trust_network::resources::transfer::Package> {
        let actor = self.root.join("mira");
        fs::create_dir_all(&actor)?;
        fs::copy(
            self.root.join("network/attachment.json"),
            actor.join("attachment.json"),
        )?;
        store::install_or_compare(&actor.join("wallet.json"), &serde_json::to_vec(&self.mira)?)?;
        store::install_or_compare(
            &actor.join("subject"),
            &serde_json::to_vec(&self.mira.credential())?,
        )?;
        let file = if destination.is_some() {
            "final.json"
        } else {
            "backup.json"
        };
        let mut args = vec!["export-collection", "mira", "mira/wallet.json", name, file];
        if let Some(host) = destination {
            fs::write(
                self.root.join("destination"),
                serde_json::to_vec(&self.locator(host))?,
            )?;
            args.extend(["--destination", "destination"]);
        }
        let digest = self.command(&args)?;
        let package: trust_network::resources::transfer::Package =
            store::load(&self.root.join(file))?;
        assert_eq!(
            String::from_utf8(digest)?.trim(),
            package.checkpoint.reference()?.to_string()
        );
        Ok(package)
    }

    pub fn stage(
        &self,
        name: &str,
        host: &str,
        package: &trust_network::resources::transfer::Package,
    ) -> Result<trust_network::resources::transfer::Handoff> {
        let locator = self.locator(host);
        fs::write(
            self.root.join("recipient"),
            serde_json::to_vec(&locator.ids)?,
        )?;
        self.command(&[
            "permit-lookup",
            "--operation",
            &trust_network::Id::new()?.to_string(),
            "network",
            "mira/subject",
            name,
            "recipient",
        ])?;
        fs::write(self.root.join("package.json"), serde_json::to_vec(package)?)?;
        let result = self.command(&["import-collection", host, "package.json"]);
        self.command(&[
            "permit-lookup",
            "--operation",
            &trust_network::Id::new()?.to_string(),
            "network",
            "mira/subject",
            name,
            "recipient",
            "--withdraw",
        ])?;
        let evidence: trust_network::resources::transfer::Handoff =
            serde_json::from_slice(&result?)?;
        evidence.import.verify(locator.ids)?;
        assert_eq!(evidence.checkpoint, package.checkpoint);
        assert_eq!(
            evidence.import.body.checkpoint,
            package.checkpoint.reference()?
        );
        Ok(evidence)
    }

    pub fn switch(&self, handoff: &trust_network::resources::transfer::Handoff) -> Result<()> {
        fs::write(self.root.join("handoff.json"), serde_json::to_vec(handoff)?)?;
        let record: trust_network::Signed<directory::Recognition> =
            serde_json::from_slice(&self.command(&["switch", "network", "handoff.json"])?)?;
        record.verify(self.network.credential())?;
        Ok(())
    }
}
