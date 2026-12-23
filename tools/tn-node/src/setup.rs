use anyhow::{Context, Result, ensure};
use client::Authority;
use crypto::{Credential, Id, Signed, Wallet};
use directory::{Locator, Registration, Resolution, ServiceRegistration};
use protocol::resolution::ServiceMethod;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use service_host::{
    Network,
    directory_host::{self, Enrollment},
};
use std::{
    fs::{self, File},
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::{Path, PathBuf},
};

/// Each node service has its own key. Automatic startup can publish its
/// first route only. A missing route after that needs an explicit change.
pub fn initial_route(
    network: Id,
    wallet: &Wallet,
    current: &Resolution,
    profile: &str,
    method: client::ConnectionMethod,
) -> Result<Option<Signed<ServiceRegistration>>> {
    ensure!(
        current.credential == wallet.credential(),
        "service key mismatch"
    );
    if let Some(old) = current.services.iter().find(|s| s.body.profile == profile) {
        ensure!(
            old.body.methods.len() == 1
                && old.body.methods[0].method == method.method
                && old.body.methods[0].endpoint == method.endpoint,
            "conflicting service endpoint"
        );
        return Ok(None);
    }
    ensure!(
        current.service_revision == 0,
        "missing service route requires explicit registration"
    );
    Ok(Some(wallet.sign(ServiceRegistration {
        network,
        subject: wallet.id(),
        credential_revision: current.credential_revision,
        profile: profile.into(),
        methods: vec![ServiceMethod {
            method: method.method,
            endpoint: method.endpoint,
        }],
        revision: 1,
    })?))
}

/// Restrict the installation to this effective user, including after a restore.
pub fn private(path: &Path, directory: bool) -> Result<()> {
    let meta = fs::symlink_metadata(path)?;
    ensure!(
        meta.uid() == rustix::process::geteuid().as_raw()
            && meta.mode() & 0o077 == 0
            && if directory {
                meta.is_dir()
            } else {
                meta.is_file() && meta.nlink() == 1
            },
        "expected private owner-only storage at {}",
        path.display()
    );
    Ok(())
}

pub fn create(path: &Path) -> Result<()> {
    if !path.try_exists()? {
        fs::DirBuilder::new().mode(0o700).create(path)?;
        File::open(path.parent().context("missing parent")?)?.sync_all()?;
    }
    private(path, true)
}

#[derive(Serialize, Deserialize)]
pub struct Pins {
    pub alias: String,
    pub network: Authority,
    pub ids: Credential,
}

impl Pins {
    pub fn provider(&self) -> Result<Authority> {
        client::installed_provider(
            &self.network,
            self.ids,
            &self.network.endpoint.local_path()?.with_file_name("data"),
        )
    }
    pub fn locator(&self) -> Result<Locator> {
        Ok(Locator {
            ids: self.ids,
            access_point: self.provider()?.endpoint.locator()?,
        })
    }
    pub fn attachment(&self) -> Value {
        json!({"profile":client::PROFILE,"collection":self.network.issuer.id,
            "roles":{"network":self.network.issuer,"ids":self.ids},
            "networks":{&self.alias:self.network}})
    }
    pub fn open(home: &Path) -> Result<Self> {
        private(home, true)?;
        let pins: Self = store::load(&home.join("pins"))?;
        ensure!(
            pins.network.endpoint.local_path()? == home.join("directory")
                && pins.network.issuer.id != pins.ids.id,
            "conflicting operator home"
        );
        Ok(pins)
    }
    pub fn service(&self, home: &Path, role: &str) -> Result<(Network, Wallet)> {
        let dir = home.join(role);
        private(&dir, true)?;
        private(&dir.join("wallet.json"), false)?;
        ensure!(
            store::load::<Value>(&dir.join("attachment.json"))? == self.attachment(),
            "changed service attachment"
        );
        let lab = Network::open(&dir)?;
        let wallet = lab.wallet(role)?;
        Ok((lab, wallet))
    }
    pub fn validate(&self, home: &Path, alias: &str) -> Result<()> {
        ensure!(
            self.alias == alias,
            "operator already initialized with another alias"
        );
        let (lab, _) = self.service(home, "network")?;
        self.service(home, "ids")?;
        let dir = lab.directory()?;
        for credential in [self.network.issuer, self.ids] {
            ensure!(
                dir.credential(credential.id)? == credential
                    && dir.placement(credential.id, credential.id)?.locator == self.locator()?,
                "operator credentials differ from directory"
            );
        }
        Ok(())
    }
}

pub fn lock(home: &Path) -> Result<File> {
    let parent = home.parent().context("operator needs a parent directory")?;
    private(parent, true)?;
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(parent.join(".node.lock"))?;
    lock.try_lock()
        .context("node already running or initializing")?;
    Ok(lock)
}

pub fn key(stage: &Path, role: &str) -> Result<Wallet> {
    let path = stage.join(role);
    create(&path)?;
    let wallet = path.join("wallet.json");
    if !wallet.try_exists()? {
        ensure!(
            !stage.join("pins").try_exists()? && !path.join("attachment.json").try_exists()?,
            "missing staged wallet"
        );
        store::save(&wallet, &Wallet::new()?)?;
    }
    // The event store publishes a synced file by hard link. A crash can
    // leave the temporary name linked after publication. Only remove a
    // staging link to this exact wallet, never a different file.
    let meta = fs::symlink_metadata(&wallet)?;
    if meta.is_file() && meta.nlink() > 1 {
        for entry in fs::read_dir(&path)? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') && name.ends_with(".pending") {
                let other = entry.metadata()?;
                if (other.dev(), other.ino()) == (meta.dev(), meta.ino()) {
                    fs::remove_file(entry.path())?;
                }
            }
        }
    }
    private(&wallet, false)?;
    store::load(&wallet)
}

pub fn init(home: &Path, alias: &str, routed: bool) -> Result<Pins> {
    create_operator(home, home, alias, routed)
}
pub fn fresh(home: &Path, alias: &str) -> Result<Pins> {
    ensure!(
        home.ends_with(".installing/operator") && !home.exists(),
        "expected new staging directory"
    );
    let goal = home
        .parent()
        .unwrap()
        .parent()
        .context("invalid staging area")?
        .join("operator");
    ensure!(!goal.exists(), "conflicting operator");
    create_operator(home, &goal, alias, false)
}
fn create_operator(home: &Path, destination: &Path, alias: &str, routed: bool) -> Result<Pins> {
    let _lock = lock(home)?;
    if home.try_exists()? {
        let pins = Pins::open(home)?;
        pins.validate(home, alias)?;
        ensure!(
            !routed || pins.provider()?.endpoint.destination().is_ok(),
            "routed placement requires a fresh installation"
        );
        return Ok(pins);
    }
    let stage = home.with_file_name(".operator-init");
    create(&stage)?;
    store::save(&stage.join("alias"), &alias)?;
    let network = key(&stage, "network")?;
    let ids = key(&stage, "ids")?;
    let mut authority = Authority::local(network.credential(), &destination.join("directory"))?;
    if routed {
        let path = stage.join("ids/destination");
        if !path.exists() {
            store::save(&path, &crypto::Id::new()?)?;
        }
        client::install_local(
            &mut authority,
            client::routes::LocalRoute {
                target: client::routes::Target {
                    service: ids.credential(),
                    profile: protocol::profiles::IDS.into(),
                    destination: store::load(&path)?,
                },
                contact: client::ConnectionMethod::from_path(&destination.join("data"))?,
            },
        )?;
    }
    let pins = Pins {
        alias: alias.into(),
        network: authority,
        ids: ids.credential(),
    };
    store::save(&stage.join("pins"), &pins)?;
    for role in ["network", "ids"] {
        store::save(
            &stage.join(role).join("attachment.json"),
            &pins.attachment(),
        )?;
    }
    let path = stage.join("network");
    let dir = Network::open(&path)?.directory()?;
    let mut participants = Vec::new();
    for signer in [&network, &ids] {
        if dir.local_record(signer.id(), None).is_err() {
            participants.push(signer.sign(Registration {
                network: network.id(),
                recovery: network.credential(),
            })?);
        }
    }
    directory_host::enroll(
        &path,
        Enrollment {
            participants,
            identity: Some(pins.provider()?),
            permissions: vec![(ids.id(), network.id())],
        },
    )?;
    pins.validate(&stage, alias)?;
    sync_tree(&stage)?;
    fs::rename(stage, home)?;
    File::open(home.parent().unwrap())?.sync_all()?;
    Ok(pins)
}

fn sync_tree(root: &Path) -> Result<()> {
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            sync_tree(&entry.path())?;
        }
    }
    File::open(root)?.sync_all()?;
    Ok(())
}

pub fn absolute(path: PathBuf) -> Result<PathBuf> {
    let path = std::path::absolute(path)?;
    let parent = path
        .parent()
        .context("expected a path under the participant home")?
        .canonicalize()?;
    Ok(parent.join(path.file_name().context("missing operator home")?))
}

#[test]
fn automatic_registration_reuses_revision_one_and_respects_withdrawal() -> Result<()> {
    let admin = Wallet::new()?;
    let host = Wallet::new()?;
    let root = std::env::temp_dir().join(format!("tn-route-{}", Id::new()?));
    let dir = directory::Directory::attach(&root, admin.credential());
    dir.register(
        &admin,
        host.sign(Registration {
            network: admin.id(),
            recovery: admin.credential(),
        })?,
        None,
    )?;
    let prepare = || {
        let current = dir.answer(&admin, &directory::Lookup::new(host.id(), None)?)?;
        initial_route(
            admin.id(),
            &host,
            &current.body,
            protocol::profiles::IDS,
            client::ConnectionMethod::from_path(&root.join("data"))?,
        )
    };
    let signed = prepare()?.unwrap();
    assert_eq!(prepare()?, Some(signed.clone()));
    dir.register_service(&admin, signed.clone())?;
    assert!(prepare()?.is_none());
    let mut change = signed.body;
    change.revision = 2;
    change.methods.clear();
    dir.register_service(&admin, host.sign(change)?)?;
    assert!(prepare().is_err());
    fs::remove_dir_all(root)?;
    Ok(())
}
