//! The private client directory contains no provider state.
use anyhow::{Context, Result, ensure};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    env, fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
use trust_network::{
    Address, Authority, Credential, Id, Signer,
    activity::Trace,
    agent::{Agent, AgentSigner},
    resolution::KeyChange,
};

pub struct Home {
    root: PathBuf,
    pub trace: Trace,
}

#[derive(Serialize, serde::Deserialize)]
pub struct Installed {
    #[serde(flatten)]
    pub pin: Authority,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direct: Option<trust_network::direct::Attached>,
}

#[derive(Serialize, serde::Deserialize, Clone, PartialEq, Eq)]
pub struct Pin {
    pub identity: String,
    pub network: String,
    pub subject: Id,
    pub issuer: Credential,
}

impl Pin {
    pub fn label(&self) -> String {
        format!("{}@{}", self.identity, self.network)
    }
    pub fn directory(&self, home: &Home) -> Result<PathBuf> {
        let hash = Address::of(&serde_json::to_vec(&(self.subject, self.issuer))?);
        Ok(home.path("contexts").join(hash.to_string()))
    }
}

pub fn load<T: DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_slice(&fs::read(path).with_context(|| format!("reading {}", path.display()))?)
        .with_context(|| format!("invalid {}", path.display()))
}

pub fn label(s: &str) -> Result<&str> {
    ensure!(
        (1..=80).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)),
        "use 1–80 letters, digits, hyphens or underscores for a local name"
    );
    Ok(s)
}

pub fn private_dir(path: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)?;
    let meta = fs::symlink_metadata(path)?;
    ensure!(
        meta.is_dir() && meta.mode() & 0o077 == 0,
        "expected a private directory (0700) at {}",
        path.display()
    );
    Ok(())
}

// Publish complete files. An interrupted write must never replace a pin.
pub fn save(path: &Path, data: &impl Serialize, replace: bool) -> Result<()> {
    let dir = path.parent().context("missing parent")?;
    private_dir(dir)?;
    let tmp = dir.join(format!(".{}", Id::new()?));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = (|| -> Result<()> {
        file.write_all(&serde_json::to_vec(data)?)?;
        file.sync_all()?;
        if replace {
            fs::rename(&tmp, path)?;
        } else {
            fs::hard_link(&tmp, path).with_context(|| {
                format!("cannot install {} without overwriting", path.display())
            })?;
        }
        fs::File::open(dir)?.sync_all()?;
        Ok(())
    })();
    let _ = fs::remove_file(tmp);
    result
}

pub fn names(dir: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    if dir.try_exists()? {
        for entry in fs::read_dir(dir)? {
            let name = entry?
                .file_name()
                .into_string()
                .map_err(|_| anyhow::anyhow!("invalid local name"))?;
            if !name.starts_with('.') {
                out.push(label(&name)?.to_owned());
            }
        }
    }
    out.sort();
    Ok(out)
}

impl Home {
    pub fn open(path: Option<PathBuf>, trace: Trace) -> Result<Self> {
        let root = path
            .or_else(|| env::var_os("TN_HOME").map(PathBuf::from))
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".tn")))
            .context("set TN_HOME or supply --home")?;
        private_dir(&root)?;
        Ok(Self { root, trace })
    }
    pub fn path(&self, key: &str) -> PathBuf {
        self.root.join(key)
    }
    /// Save the exact operator instruction before IPC. Retries can come
    /// from a fresh process and must still match the original network pin.
    pub fn permission(
        &self,
        network: Credential,
        operation: Option<Id>,
        instruction: impl Serialize,
    ) -> Result<Id> {
        let operation = match operation {
            Some(id) => id,
            None => Id::new()?,
        };
        let path = self.path("permissions").join(operation.to_string());
        let intended = serde_json::to_value((network, operation, instruction))?;
        if path.try_exists()? {
            ensure!(
                load::<serde_json::Value>(&path)? == intended,
                "permission instruction conflict"
            );
        } else {
            save(&path, &intended, false)?;
        }
        Ok(operation)
    }
    pub fn agent(&self) -> Agent {
        Agent::new(
            env::var_os("TN_AGENT_SOCKET")
                .map(PathBuf::from)
                .unwrap_or_else(|| self.path("agent.sock")),
        )
        .observed(&self.trace)
    }
    pub fn identities(&self) -> Result<std::collections::BTreeSet<String>> {
        Ok(self
            .agent()
            .keys()?
            .into_iter()
            .map(|k| k.identity)
            .chain(names(&self.path("received"))?)
            .collect())
    }
    pub fn signer(&self, name: &str, key: &str) -> Result<AgentSigner> {
        self.agent().select(label(name)?, label(key)?)
    }
    pub fn recognized(&self, name: &str, current: Credential) -> Result<(String, AgentSigner)> {
        let agent = self.agent();
        let key = agent
            .keys()?
            .into_iter()
            .find(|k| k.identity == name && k.credential == current)
            .context("no agent key matches the credential recognized by this network")?;
        Ok((key.name.clone(), agent.signer(key)))
    }
    pub fn network(&self, name: &str) -> Result<PathBuf> {
        Ok(self.path("networks").join(label(name)?))
    }
    pub fn installation(&self, net: &str) -> Result<trust_network::direct::Installation> {
        let path = self.path("links").join(label(net)?);
        let meta = fs::symlink_metadata(&path).context("run tn network prepare first")?;
        ensure!(
            meta.is_file() && meta.mode() & 0o077 == 0,
            "expected private reader link"
        );
        load(&path)
    }
    fn installed(&self, net: &str) -> Result<Installed> {
        let installed: Installed = load(&self.network(net)?)?;
        let authority = &installed.pin;
        let conflict = self
            .path("pin-conflicts")
            .join(authority.issuer.id.to_string());
        if conflict.try_exists()? {
            let proposed: Authority = load(&conflict)?;
            anyhow::bail!(
                "network suspended pending independent verification. Installed key {} proposed key {}",
                Address::of(&authority.issuer.key),
                Address::of(&proposed.issuer.key)
            )
        }
        Ok(installed)
    }
    pub fn authority(&self, net: &str) -> Result<Authority> {
        let installed = self.installed(net)?;
        if let Some(direct) = installed.direct {
            return self
                .installation(net)?
                .connect(&installed.pin, &direct)
                .context("attached, delivery pending");
        }
        Ok(installed.pin)
    }
    pub fn subject(&self, name: &str) -> Result<Id> {
        let path = self.path("received").join(label(name)?);
        let local = self
            .agent()
            .keys()?
            .into_iter()
            .find(|k| k.identity == name)
            .map(|k| k.credential.id);
        if path.try_exists()? {
            let subject = load(&path)?;
            ensure!(local.is_none_or(|id| id == subject), "conflicting persona");
            Ok(subject)
        } else {
            local.context("unknown persona")
        }
    }
    pub fn pin(&self, value: &str) -> Result<Pin> {
        let (name, net) = value.split_once('@').context("expected IDENTITY@NETWORK")?;
        Ok(Pin {
            identity: name.into(),
            network: net.into(),
            subject: self.subject(name)?,
            issuer: self.installed(net)?.pin.issuer,
        })
    }
    pub fn current_pin(&self) -> Result<Pin> {
        load(&self.path("context")).context("select a context with tn context use IDENTITY@NETWORK")
    }
    pub fn context(&self, selected: Option<&Pin>) -> Result<(Pin, Authority)> {
        let pin = match selected {
            Some(pin) => pin.clone(),
            None => self.current_pin()?,
        };
        let authority = self
            .authority(&pin.network)
            .context("missing network pin, select with --network")?;
        ensure!(
            authority.issuer == pin.issuer && self.subject(&pin.identity)? == pin.subject,
            "identity or network pin changed, select explicitly with --network"
        );
        Ok((pin, authority))
    }
    pub fn select(&self, name: &str, network: Option<&str>) -> Result<String> {
        let last = self.path("selections").join(label(name)?);
        let pin = match network {
            Some(net) => self.pin(&format!("{name}@{net}"))?,
            None => {
                let saved: Pin = load(&last).context("select a network with --network")?;
                ensure!(saved.identity == name, "select a network with --network");
                self.context(Some(&saved))?.0
            }
        };
        save(&last, &pin, true)?;
        save(&self.path("context"), &pin, true)?;
        Ok(pin.label())
    }
    pub fn rotate(&self, pin: &Pin, network: &Authority, to: &str) -> Result<Credential> {
        let name = pin.identity.as_str();
        let current = network.resolve(pin.subject)?;
        let (_, old) = self.recognized(name, current.credential)?;
        let agent = self.agent();
        let next = match agent
            .keys()?
            .into_iter()
            .find(|k| k.identity == name && k.name == to)
        {
            Some(key) => agent.signer(key),
            None => agent.create(name, label(to)?)?,
        };
        if current.credential == next.credential() {
            return Ok(current.credential);
        }
        // A delayed retry must never turn an old replacement into a fresh rotation.
        let change = KeyChange {
            network: network.issuer.id,
            previous: current.credential,
            next: next.credential(),
            expected_revision: current.credential_revision,
        };
        let id = Address::of(&serde_json::to_vec(&(network.issuer, change.next))?);
        let intent = self.path("rotations").join(id.to_string());
        if intent.try_exists()? {
            ensure!(
                load::<KeyChange>(&intent)? == change,
                "stale rotation, select a fresh key name"
            );
        } else {
            save(&intent, &change, false)?;
        }
        match network.rotate_at(&old, &next, change.expected_revision) {
            Ok(credential) => Ok(credential),
            Err(err) => {
                if network
                    .resolve(old.id())
                    .is_ok_and(|r| r.credential == next.credential())
                {
                    return Ok(next.credential());
                }
                Err(err.context(format!(
                    "rotation unconfirmed, keep both keys and retry with --to {to}"
                )))
            }
        }
    }
}
