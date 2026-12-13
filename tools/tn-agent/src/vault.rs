//! Single writer, one encrypted snapshot. No plaintext staging files.
use anyhow::{Context, Result, ensure};
use crypto::{Id, Wallet};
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

const FORMAT: &str = "tn/argon2id13-m64-t3-secretbox/1";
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

fn derive(password: &[u8], salt: &[u8; 16]) -> Result<Secret> {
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

#[derive(Debug)]
pub struct SaveFailed;
impl std::fmt::Display for SaveFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("vault update failed, restart and check installed keys")
    }
}

pub struct Vault {
    path: PathBuf,
    salt: [u8; 16],
    key: Secret,
    ring: Ring,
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
        }
        .save()
    }

    pub fn unlock(path: PathBuf, password: &[u8]) -> Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)
            .context("open vault, run tn-agent init for a new installation")?;
        private(&file)?;
        let envelope: Envelope = serde_json::from_reader(file).context("invalid vault")?;
        ensure!(envelope.format == FORMAT, "unsupported vault format");
        let salt = envelope.salt;
        let key = derive(password, &salt)?;
        let bytes = Zeroizing::new(
            crypto::open(&key, &envelope.sealed).context("wrong passphrase or damaged vault")?,
        );
        let ring = serde_json::from_slice(&bytes)
            .map_err(|_| anyhow::anyhow!("invalid vault contents"))?;
        Ok(Self {
            path,
            salt,
            key,
            ring,
        })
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

    pub fn insert(&mut self, key: &Key, wallet: Wallet) -> Result<()> {
        let wallets = self.ring.entry(key.identity.clone()).or_default();
        ensure!(!wallets.contains_key(&key.name), "duplicate key");
        wallets.insert(key.name.clone(), wallet);
        // A failed directory sync leaves the outcome uncertain. The server
        // must stop before another update can replace that snapshot.
        self.save().context(SaveFailed)
    }

    fn save(&self) -> Result<()> {
        // Bound the two 80-byte labels and the 48 decimal octets per wallet
        // so Vec never reallocates and leaves an old plaintext buffer behind.
        let entries: usize = self.ring.values().map(BTreeMap::len).sum();
        let mut bytes = Zeroizing::new(Vec::with_capacity(2 + entries * 512));
        serde_json::to_writer(&mut *bytes, &self.ring)?;
        let envelope = Envelope {
            format: FORMAT.into(),
            salt: self.salt,
            sealed: crypto::seal(&self.key, &bytes)?,
        };
        let dir = self.path.parent().context("missing vault directory")?;
        let tmp = dir.join(format!(".vault-{}", Id::new()?));
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        let result = (|| -> Result<()> {
            file.write_all(&serde_json::to_vec(&envelope)?)?;
            file.sync_all()?;
            fs::rename(&tmp, &self.path)?;
            File::open(dir)?.sync_all()?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}
