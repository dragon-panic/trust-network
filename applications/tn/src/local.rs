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
    agent::{Agent, AgentSigner},
    resolution::KeyChange,
};

pub struct Home(PathBuf);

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

fn private_dir(path: &Path) -> Result<()> {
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
    pub fn open(path: Option<PathBuf>) -> Result<Self> {
        let root = path
            .or_else(|| env::var_os("TN_HOME").map(PathBuf::from))
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".tn")))
            .context("set TN_HOME or supply --home")?;
        private_dir(&root)?;
        Ok(Self(root))
    }
    pub fn path(&self, key: &str) -> PathBuf {
        self.0.join(key)
    }
    pub fn agent(&self) -> Agent {
        Agent::new(
            env::var_os("TN_AGENT_SOCKET")
                .map(PathBuf::from)
                .unwrap_or_else(|| self.path("agent.sock")),
        )
    }
    pub fn identities(&self) -> Result<std::collections::BTreeSet<String>> {
        Ok(self
            .agent()
            .keys()?
            .into_iter()
            .map(|k| k.identity)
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
    pub fn authority(&self, net: &str) -> Result<Authority> {
        load(&self.network(net)?)
    }
    pub fn context(&self, selected: Option<&str>) -> Result<(String, String)> {
        let value = match selected {
            Some(name) => name.to_owned(),
            None => load(&self.path("context"))
                .context("select a context with tn context use IDENTITY@NETWORK")?,
        };
        let (name, net) = value.split_once('@').context("expected IDENTITY@NETWORK")?;
        self.signer(name, "initial")?;
        self.authority(net)?;
        Ok((name.into(), net.into()))
    }
    pub fn rotate(&self, name: &str, network: &Authority, to: &str) -> Result<Credential> {
        let current = network.resolve(self.signer(name, "initial")?.id())?;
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
