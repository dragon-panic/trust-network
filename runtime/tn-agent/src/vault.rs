//! Single writer, one encrypted snapshot. No plaintext staging files.
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Wallet};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
use trust_network::agent::Key;
use zeroize::Zeroizing;

const LEGACY: &str = "tn/argon2id13-m64-t3-secretbox/1";
const BOUND: &str = "tn/argon2id13-m64-t3-secretbox/2";
const DATA: &str = "tn/argon2id13-m64-t3-secretbox/3";
const TRANSFER: &str = "tn/argon2id13-m64-t3-secretbox/4";
const FORMAT: &str = "tn/argon2id13-m64-t3-secretbox/5";

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub program: PathBuf,
    pub subjects: Vec<Id>,
    pub active: Option<Id>,
}
type Bindings = BTreeMap<String, Binding>;

// Program names pass check_label, so '@' cannot occur in an unscoped name.
pub(crate) fn binding_name(name: &str, network: Option<Credential>) -> String {
    match network {
        None => name.to_owned(),
        Some(issuer) => format!("{name}@{}", issuer.storage_key()),
    }
}
type Secret = Zeroizing<[u8; 32]>;
type Ring = BTreeMap<String, BTreeMap<String, Wallet>>;

#[link(name = "sodium")]
unsafe extern "C" {
    fn crypto_pwhash(
        out: *mut u8,
        len: u64,
        password: *const u8,
        size: u64,
        salt: *const u8,
        ops: u64,
        memory: usize,
        algorithm: i32,
    ) -> i32;
    fn crypto_pwhash_alg_argon2id13() -> i32;
}

pub fn derive(password: &[u8], salt: &[u8; 16]) -> Result<Secret> {
    crypto::sodium()?;
    let mut key = Secret::default();
    // SAFETY: the output, password and Argon2id salt have the specified lengths
    // and remain live for this synchronous call.
    let result = unsafe {
        crypto_pwhash(
            key.as_mut_ptr(),
            32,
            password.as_ptr(),
            password.len() as u64,
            salt.as_ptr(),
            3,
            64 * 1024 * 1024,
            crypto_pwhash_alg_argon2id13(),
        )
    };
    ensure!(result == 0, "passphrase derivation failed");
    Ok(key)
}

pub fn private(file: &File) -> Result<()> {
    let m = file.metadata()?;
    // SAFETY: geteuid has no arguments or preconditions.
    ensure!(
        m.is_file()
            && m.nlink() == 1
            && m.mode() & 0o077 == 0
            && m.uid() == unsafe { libc::geteuid() },
        "expected an owner-only regular file"
    );
    Ok(())
}

pub fn exclusive(home: &Path) -> Result<File> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(home)?;
    let m = home.symlink_metadata()?;
    // SAFETY: geteuid has no arguments or preconditions.
    ensure!(
        m.is_dir() && m.mode() & 0o077 == 0 && m.uid() == unsafe { libc::geteuid() },
        "expected a private agent directory (0700)"
    );
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(home.join("agent.lock"))?;
    private(&lock)?;
    lock.try_lock().context("another agent holds the vault")?;
    Ok(lock)
}

pub fn import(path: &Path) -> Result<Wallet> {
    ensure!(path.is_absolute(), "expected absolute wallet path");
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    ensure!(file.metadata()?.is_file(), "expected a regular wallet file");
    let mut bytes = Zeroizing::new(Vec::with_capacity(4097));
    file.take(4097).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= 4096, "wallet too large");
    Wallet::from_json(&bytes).map_err(|_| anyhow::anyhow!("invalid wallet"))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    format: String,
    salt: [u8; 16],
    sealed: Vec<u8>,
}

fn snapshot(path: &Path) -> Result<Vec<u8>> {
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .context("open vault, run tn-agent init for a new installation")?;
    private(&file)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub struct Vault {
    path: PathBuf,
    salt: [u8; 16],
    key: Secret,
    ring: Ring,
    bindings: Bindings,
    pub safes: Vec<crate::secrets::Safe>,
    pub unlocked: Vec<crate::secrets::Open>,
    pub transfers: crate::transfer::Ledger,
    pub collections: Vec<crate::private::Keys>,
    previous: Option<Address>,
    pub dirty: bool,
}

impl Vault {
    pub fn init(path: PathBuf, password: &[u8]) -> Result<()> {
        ensure!(!path.try_exists()?, "vault already exists");
        let salt = crypto::random()?;
        Self {
            path,
            salt,
            key: derive(password, &salt)?,
            ring: Ring::new(),
            bindings: Bindings::new(),
            collections: Vec::new(),
            transfers: Default::default(),
            safes: vec![],
            unlocked: vec![],
            previous: None,
            dirty: true,
        }
        .save()
    }

    pub fn unlock(path: PathBuf, password: &[u8]) -> Result<Self> {
        let encrypted = snapshot(&path)?;
        let envelope: Envelope = serde_json::from_slice(&encrypted).context("invalid vault")?;
        ensure!(
            matches!(
                envelope.format.as_str(),
                LEGACY | BOUND | DATA | TRANSFER | FORMAT
            ),
            "unsupported vault format"
        );
        let salt = envelope.salt;
        let key = derive(password, &salt)?;
        let bytes = Zeroizing::new(
            crypto::open(&key, &envelope.sealed).context("wrong passphrase or damaged vault")?,
        );
        let (ring, bindings, collections, transfers, safes) = if envelope.format == LEGACY {
            serde_json::from_slice::<Ring>(&bytes).map(|ring| {
                (
                    ring,
                    Bindings::new(),
                    Vec::new(),
                    Default::default(),
                    vec![],
                )
            })
        } else if envelope.format == BOUND {
            serde_json::from_slice::<(Ring, Bindings)>(&bytes)
                .map(|(r, b)| (r, b, Vec::new(), Default::default(), vec![]))
        } else if envelope.format == DATA {
            serde_json::from_slice::<(Ring, Bindings, Vec<crate::private::Keys>)>(&bytes)
                .map(|(r, b, c)| (r, b, c, Default::default(), vec![]))
        } else if envelope.format == TRANSFER {
            serde_json::from_slice::<(
                Ring,
                Bindings,
                Vec<crate::private::Keys>,
                crate::transfer::Ledger,
            )>(&bytes)
            .map(|(r, b, c, t)| (r, b, c, t, vec![]))
        } else {
            serde_json::from_slice(&bytes)
        }
        .map_err(|_| anyhow::anyhow!("invalid vault contents"))?;
        Ok(Self {
            path,
            salt,
            key,
            ring,
            bindings,
            collections,
            transfers,
            safes,
            unlocked: vec![],
            previous: Some(Address::of(&encrypted)),
            dirty: false,
        })
    }

    pub fn binding(
        &self,
        app: &crate::policy::Application,
        network: Option<Credential>,
    ) -> Binding {
        self.bindings
            .get(&binding_name(&app.name, network))
            .filter(|b| b.program == app.program)
            .cloned()
            .unwrap_or_else(|| Binding {
                program: app.program.clone(),
                ..Default::default()
            })
    }

    pub fn remember(&mut self, name: &str, network: Option<Credential>, binding: Binding) {
        self.bindings.insert(binding_name(name, network), binding);
        self.dirty = true;
    }

    pub fn same_password(&self, password: &[u8]) -> Result<bool> {
        Ok(derive(password, &self.salt)? == self.key)
    }

    pub fn rekey(mut self, password: &[u8]) -> Result<()> {
        self.salt = crypto::random()?;
        self.key = derive(password, &self.salt)?;
        self.save()
    }

    pub fn keys(&self) -> Vec<Key> {
        self.ring
            .iter()
            .flat_map(|(identity, wallets)| {
                wallets.iter().map(|(name, w)| Key {
                    identity: identity.clone(),
                    name: name.clone(),
                    credential: w.credential(),
                })
            })
            .collect()
    }
    pub fn wallet(&self, key: &Key) -> Option<&Wallet> {
        self.ring
            .get(&key.identity)?
            .get(&key.name)
            .filter(|w| w.credential() == key.credential)
    }

    /// Installing a copy must never expand a program's prior approval.
    pub fn install_copy(&mut self, key: &Key, wallet: Wallet) -> Result<()> {
        self.insert(key, wallet)?;
        for binding in self.bindings.values_mut() {
            binding.subjects.retain(|s| *s != key.credential.id);
            if binding.active == Some(key.credential.id) {
                binding.active = None;
            }
        }
        Ok(())
    }

    pub fn insert(&mut self, key: &Key, wallet: Wallet) -> Result<()> {
        let wallets = self.ring.entry(key.identity.clone()).or_default();
        ensure!(!wallets.contains_key(&key.name), "duplicate key");
        wallets.insert(key.name.clone(), wallet);
        self.dirty = true;
        Ok(())
    }

    // Persist all mutations from one approved request in a single snapshot.
    // Check for damage or replacement while unlocked. Stop on any save error.
    pub fn save(&mut self) -> Result<()> {
        if let Some(previous) = self.previous {
            ensure!(
                Address::of(&snapshot(&self.path)?) == previous,
                "vault changed while unlocked"
            );
        }
        // Count first so serialization never reallocates a plaintext snapshot.
        struct Count(usize);
        impl Write for Count {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.0 += buf.len();
                Ok(buf.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let contents = (
            &self.ring,
            &self.bindings,
            &self.collections,
            &self.transfers,
            &self.safes,
        );
        let mut length = Count(0);
        serde_json::to_writer(&mut length, &contents)?;
        let mut bytes = Zeroizing::new(Vec::with_capacity(length.0));
        serde_json::to_writer(&mut *bytes, &contents)?;
        let envelope = Envelope {
            format: FORMAT.into(),
            salt: self.salt,
            sealed: crypto::seal(&self.key, &bytes)?,
        };
        let encrypted = serde_json::to_vec(&envelope)?;
        let dir = self.path.parent().context("missing vault directory")?;
        let tmp = dir.join(format!(".vault-{}", Id::new()?));
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = (|| -> Result<()> {
            file.write_all(&encrypted)?;
            file.sync_all()?;
            fs::rename(&tmp, &self.path)?;
            File::open(dir)?.sync_all()?;
            self.previous = Some(Address::of(&encrypted));
            self.dirty = false;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_keys_only_and_preserves_them_with_bindings() -> Result<()> {
        let path = std::env::temp_dir().join(format!("tn-vault-{}", Id::new()?));
        let salt = crypto::random()?;
        let key = derive(b"test", &salt)?;
        let wallet = Wallet::new()?;
        let credential = wallet.credential();
        let ring = Ring::from([("mira".into(), BTreeMap::from([("initial".into(), wallet)]))]);
        let envelope = Envelope {
            format: LEGACY.into(),
            salt,
            sealed: crypto::seal(&key, &Zeroizing::new(serde_json::to_vec(&ring)?))?,
        };
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&path)?;
        serde_json::to_writer(&mut file, &envelope)?;
        let mut vault = Vault::unlock(path.clone(), b"test")?;
        assert!(vault.bindings.is_empty());
        assert_eq!(vault.keys()[0].credential, credential);
        vault.remember(
            "calendar",
            None,
            Binding {
                program: "/opt/calendar".into(),
                subjects: vec![credential.id],
                active: Some(credential.id),
            },
        );
        vault.save()?;
        let mut restored = Vault::unlock(path.clone(), b"test")?;
        assert_eq!(restored.keys(), vault.keys());
        assert_eq!(restored.bindings["calendar"].active, Some(credential.id));
        fs::write(&path, b"damaged")?;
        assert!(restored.save().is_err());
        assert_eq!(fs::read(&path)?, b"damaged");
        fs::remove_file(path)?;
        Ok(())
    }
}
