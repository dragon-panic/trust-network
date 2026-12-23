//! Passwords never cross the agent socket. Only an approved controlling
//! terminal can display an entry. A vault lock drops the decrypted keys.
use crate::{
    policy::{Operation as Rule, Target},
    private::{Keys, Secret},
    sign::Session,
    vault::{Vault, derive},
};
use anyhow::{Context, Result, ensure};
use crypto::{Address, aead};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use trust_network::{
    agent::{
        Reply,
        private::Domain,
        secrets::{Operation, Outcome},
    },
    resources::{Content, Record, Stored, private},
};
use zeroize::Zeroizing;

const INNER: &str = "tn/password/1";
#[derive(Serialize, Deserialize)]
pub struct Safe {
    domain: Domain,
    version: u32,
    salt: [u8; 16],
    sealed: Vec<u8>,
}
pub struct Open {
    restoring: Option<(Address, Keys)>,
    keys: Keys,
    wrapping: Secret,
    idle: Duration,
    until: Instant,
}

impl Vault {
    pub fn expire(&mut self) {
        self.unlocked.retain(|v| v.until > Instant::now())
    }
    pub fn next_expiry(&self) -> Option<Instant> {
        self.unlocked.iter().map(|v| v.until).min()
    }
    fn close(&mut self, d: Domain) {
        self.unlocked.retain(|v| v.keys.domain != d)
    }
    fn active(&mut self, d: Domain) -> Result<&mut Open> {
        self.expire();
        self.unlocked
            .iter_mut()
            .find(|v| v.keys.domain == d)
            .context("locked password vault")
    }
}
fn wrap(keys: &Keys, salt: [u8; 16], wrapping: &[u8; 32]) -> Result<Safe> {
    let mut buf = Zeroizing::new(Vec::with_capacity(1024 + keys.versions.len() * 180));
    serde_json::to_writer(&mut *buf, keys)?;
    let domain = keys.domain;
    let version = *keys.versions.keys().last().context("empty keyring")?;
    let sealed = aead::seal(
        wrapping,
        &serde_json::to_vec(&("tn/secrets/1", domain, version))?,
        &buf,
    )?;
    Ok(Safe {
        domain,
        version,
        salt,
        sealed,
    })
}
fn unlock(safe: &Safe, password: &[u8], idle: u64) -> Result<Open> {
    ensure!((1..=3600).contains(&idle), "invalid timeout");
    let wrapping = Secret(*derive(password, &safe.salt)?);
    let bytes = Zeroizing::new(aead::open(
        &wrapping.0,
        &serde_json::to_vec(&("tn/secrets/1", safe.domain, safe.version))?,
        &safe.sealed,
    )?);
    let keys: Keys = serde_json::from_slice(&bytes)?;
    ensure!(
        keys.domain == safe.domain && keys.versions.keys().last() == Some(&safe.version),
        "wrong vault"
    );
    let idle = Duration::from_secs(idle);
    Ok(Open {
        restoring: None,
        keys,
        wrapping,
        idle,
        until: Instant::now() + idle,
    })
}
fn checked(stored: &Stored, domain: Domain, item: Address) -> Result<u64> {
    Ok(stored
        .verify(
            domain.issuer,
            stored.receipt.issuer,
            domain.collection.item(item),
            private::SCHEMA,
        )?
        .revision)
}

fn reveal(console: &mut crate::console::Console, keys: &Keys, stored: &Stored) -> Result<()> {
    let r = &stored.record.body;
    let secret = &keys
        .versions
        .get(&private::version(r)?)
        .context("missing key version")?
        .0;
    let message = Zeroizing::new(private::decrypt(secret, r, INNER)?);
    let fields: Vec<_> = message.split(|b| *b == 0).collect();
    let [title, url, user, password, notes, tags] = fields.as_slice() else {
        anyhow::bail!("invalid entry")
    };
    console.reveal(&[
        ("Title", title),
        ("URL", url),
        ("Username", user),
        ("Password", password),
        ("Notes", notes),
        ("Tags", tags),
    ])
}

fn entry(
    console: &mut crate::console::Console,
    generate: Option<u16>,
) -> Result<Zeroizing<Vec<u8>>> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut message = Zeroizing::new(Vec::with_capacity(6 * 1025));
    for (i, field) in ["Title", "URL", "Username", "Password", "Notes", "Tags"]
        .iter()
        .enumerate()
    {
        if i != 0 {
            message.push(0)
        }
        if i == 3
            && let Some(len) = generate
        {
            ensure!((16..=128).contains(&len), "invalid generated length");
            let bytes = Zeroizing::new(crypto::random::<128>()?);
            message.extend(
                bytes
                    .iter()
                    .take(len as usize)
                    .map(|b| ALPHABET[(b & 63) as usize]),
            );
            continue;
        }
        let value = console.private_field(&format!("{field} > "))?;
        ensure!(
            (!value.is_empty() || i != 3)
                && !std::str::from_utf8(&value)?.chars().any(char::is_control),
            "invalid field"
        );
        message.extend_from_slice(&value);
    }
    Ok(message)
}

impl Session<'_> {
    pub fn secrets(&mut self, domain: Domain, op: Operation) -> Result<Reply> {
        use Operation::*;
        let rule = match op {
            Reveal(_) => Rule::Reveal,
            Store { .. } | Remove(_) | List => Rule::Store,
            _ => Rule::Vault,
        };
        let c = domain.collection;
        ensure!(
            (rule != Rule::Vault || self.app.manager)
                && self.app.allows(
                    rule,
                    "",
                    "",
                    &Target {
                        network: Some(domain.issuer.id),
                        collection: Some(c.collection),
                        ..Default::default()
                    }
                ),
            "vault operation denied"
        );
        let ask = format!(
            "{:?} network {} subject {} password vault {}",
            self.app.program, domain.issuer.id, c.subject, c.collection
        );
        let index = self.vault.safes.iter().position(|v| v.domain == domain);
        let mut result = None;
        let touch = !matches!(op, Status);
        match op {
            Backup { checkpoint } => {
                result = Some(Outcome::Backup(Box::new(
                    self.backup_passwords(domain, &ask, checkpoint)?,
                )));
            }
            Restore {
                backup,
                fingerprint,
            } => {
                self.restore_passwords(domain, &ask, *backup, fingerprint)?;
            }
            Copy { stored, backup } => {
                result = Some(Outcome::Prepared(Box::new(
                    self.copy_password(domain, &ask, &stored, backup)?,
                )));
            }
            EndRestore => self.vault.active(domain)?.restoring = None,
            Create if index.is_none() => {
                self.console.approve(
                    &format!("{ask}\nCreate an independent password vault?"),
                    self.until,
                )?;
                let password = self.console.new_password()?;
                ensure!(
                    !self.vault.same_password(&password)?,
                    "choose a separate passphrase"
                );
                let keys = Keys {
                    domain,
                    versions: [(1, Secret(crypto::random()?))].into(),
                };
                let salt = crypto::random()?;
                let wrapping = derive(&password, &salt)?;
                self.vault.safes.push(wrap(&keys, salt, &wrapping)?);
                self.vault.dirty = true;
            }
            Create | Status => {}
            Lock => self.vault.close(domain),
            Unlock { idle } => {
                self.vault.close(domain);
                self.console.approve(
                    &format!("{ask}\nUnlock for {idle} idle seconds?"),
                    self.until,
                )?;
                let pass = self.console.password("Vault passphrase > ")?;
                let open = unlock(
                    &self.vault.safes[index.context("unknown vault")?],
                    &pass,
                    idle,
                )?;
                self.vault.unlocked.push(open);
            }
            Passwd => {
                self.vault.active(domain)?;
                self.console.approve(
                    &format!("{ask}\nChange vault passphrase and lock?"),
                    self.until,
                )?;
                let pass = self.console.new_password()?;
                ensure!(
                    !self.vault.same_password(&pass)?,
                    "choose a separate passphrase"
                );
                let salt = crypto::random()?;
                let wrapping = derive(&pass, &salt)?;
                let safe = wrap(&self.vault.active(domain)?.keys, salt, &wrapping)?;
                self.vault.safes[index.context("unknown vault")?] = safe;
                self.vault.close(domain);
                self.vault.dirty = true;
            }
            Rotate { expected } => {
                let index = index.context("unknown vault")?;
                let safe = &self.vault.safes[index];
                let next = expected.checked_add(1).context("version exhausted")?;
                let current = safe.version;
                let salt = safe.salt;
                let keys = &self.vault.active(domain)?.keys;
                ensure!(
                    keys.versions.contains_key(&expected)
                        && (current == expected || keys.versions.contains_key(&next)),
                    "vault version conflict"
                );
                let question = if current == expected {
                    format!("Protect future entries with version {next}?")
                } else {
                    format!("Confirm existing version {next}? Version {current} stays in use.")
                };
                self.console
                    .approve(&format!("{ask}\n{question}"), self.until)?;
                let open = self.vault.active(domain)?;
                if current == expected {
                    open.keys.versions.insert(next, Secret(crypto::random()?));
                    let safe = wrap(&open.keys, salt, &open.wrapping.0)?;
                    self.vault.safes[index] = safe;
                    self.vault.dirty = true;
                }
                result = Some(Outcome::Rotated { version: next });
            }
            List => {
                self.vault.active(domain)?;
            }
            Store {
                item,
                previous,
                generate,
            } => {
                self.vault.active(domain)?;
                let revision = previous
                    .as_ref()
                    .map(|s| checked(s, domain, item))
                    .transpose()?
                    .unwrap_or_default();
                self.console.approve(&format!("{ask}\nSave entry {item} after revision {revision}. Generated length {generate:?}. This changes only the saved copy."),self.until)?;
                let message = entry(self.console, generate)?;
                let keys = &self.vault.active(domain)?.keys;
                let (version, key) = keys.versions.last_key_value().context("missing key")?;
                let record =
                    private::encrypt(&key.0, *version, c.item(item), revision, INNER, &message)?;
                result = Some(Outcome::Prepared(Box::new(record)));
            }
            Remove(stored) => {
                let item = stored.record.body.item;
                let revision = checked(&stored, domain, item.key)?;
                self.vault.active(domain)?;
                self.console.approve(
                    &format!(
                        "{ask}\nRemove entry {} revision {revision}? History remains.",
                        item.key
                    ),
                    self.until,
                )?;
                self.vault.active(domain)?;
                result = Some(Outcome::Prepared(Box::new(Record {
                    item,
                    schema: private::SCHEMA.into(),
                    revision: revision.checked_add(1).context("revision exhausted")?,
                    content: Content::Removed,
                })));
            }
            Reveal(stored) => {
                self.vault.active(domain)?;
                let item = stored.record.body.item.key;
                let revision = checked(&stored, domain, item)?;
                self.console.approve(&format!("{ask}\nReveal only entry {item} revision {revision} on THIS trusted terminal?"),self.until)?;
                reveal(self.console, &self.vault.active(domain)?.keys, &stored)?;
                result = Some(Outcome::Revealed);
            }
        }
        let version = self
            .vault
            .safes
            .iter()
            .find(|v| v.domain == domain)
            .context("unknown vault")?
            .version;
        let active = self.vault.active(domain).ok();
        let locked = active.is_none();
        if touch && let Some(active) = active {
            active.until = Instant::now() + active.idle;
        }
        Ok(Reply::Secrets(Box::new(
            result.unwrap_or(Outcome::Status { locked, version }),
        )))
    }
}

impl Session<'_> {
    fn vault_permission(&self, domain: Domain) -> Result<()> {
        ensure!(
            self.app.manager
                && self.app.allows(
                    Rule::Vault,
                    "",
                    "",
                    &Target {
                        network: Some(domain.issuer.id),
                        collection: Some(domain.collection.collection),
                        ..Default::default()
                    }
                ),
            "vault management denied"
        );
        Ok(())
    }
    pub fn password_keys(&mut self, domain: Domain) -> Result<&Keys> {
        self.vault_permission(domain)?;
        Ok(&self.vault.active(domain)?.keys)
    }
    pub fn receive_password_key(
        &mut self,
        domain: Domain,
        version: u32,
        key: Secret,
        confirm: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        self.vault_permission(domain)?;
        if let Some(index) = self.vault.safes.iter().position(|v| v.domain == domain) {
            confirm()?;
            let salt = self.vault.safes[index].salt;
            let open = self.vault.active(domain)?;
            ensure!(
                !open.keys.versions.contains_key(&version),
                "key version conflict"
            );
            open.keys.versions.insert(version, key);
            self.vault.safes[index] = wrap(&open.keys, salt, &open.wrapping.0)?;
        } else {
            let pass = self.console.new_password()?;
            ensure!(
                !self.vault.same_password(&pass)?,
                "choose a separate passphrase"
            );
            let salt = crypto::random()?;
            confirm()?;
            let keys = Keys {
                domain,
                versions: [(version, key)].into(),
            };
            self.vault
                .safes
                .push(wrap(&keys, salt, &*derive(&pass, &salt)?)?);
        }
        self.vault.dirty = true;
        Ok(())
    }
}

use trust_network::agent::secrets::Backup;
const BACKUP: &str = "tn/vault-keys/1";
fn binding(backup: &Backup) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(&(
        &backup.format,
        backup.domain,
        backup.checkpoint,
        backup.salt,
    ))?)
}
impl Session<'_> {
    fn backup_passwords(
        &mut self,
        domain: Domain,
        ask: &str,
        checkpoint: Option<Address>,
    ) -> Result<Backup> {
        self.vault.active(domain)?;
        let mode = checkpoint
            .map(|p| format!("including history at checkpoint {p}"))
            .unwrap_or_else(|| "KEYS ONLY, no entries".into());
        self.console.approve(&format!("{ask}\nBack up all versions for this vault, {mode}? Use an independent backup passphrase."),self.until)?;
        let pass = self.console.new_password()?;
        let safe = self
            .vault
            .safes
            .iter()
            .find(|v| v.domain == domain)
            .context("unknown vault")?;
        ensure!(
            !self.vault.same_password(&pass)? && unlock(safe, &pass, 1).is_err(),
            "choose a separate backup passphrase"
        );
        let mut backup = Backup {
            format: BACKUP.into(),
            domain,
            checkpoint,
            salt: crypto::random()?,
            sealed: vec![],
        };
        let wrapping = derive(&pass, &backup.salt)?;
        let keys = &self.vault.active(domain)?.keys;
        let mut clear = Zeroizing::new(Vec::with_capacity(1024 + keys.versions.len() * 180));
        serde_json::to_writer(&mut *clear, keys)?;
        backup.sealed = aead::seal(&wrapping, &binding(&backup)?, &clear)?;
        self.console.approve(
            &format!(
                "Release encrypted backup {}? Keep this fingerprint separately.",
                backup.fingerprint()?
            ),
            self.until,
        )?;
        self.vault.active(domain)?;
        Ok(backup)
    }
    fn restore_passwords(
        &mut self,
        domain: Domain,
        ask: &str,
        backup: Backup,
        fingerprint: Address,
    ) -> Result<()> {
        ensure!(
            backup.format == BACKUP && backup.fingerprint()? == fingerprint,
            "wrong backup"
        );
        let bulk = backup.checkpoint.is_some();
        if bulk {
            self.vault.active(domain)?;
            ensure!(
                domain.collection != backup.domain.collection,
                "use an empty replacement vault"
            );
        } else {
            ensure!(
                backup.domain == domain && !self.vault.safes.iter().any(|v| v.domain == domain),
                "existing or different vault"
            );
        }
        let mode = if bulk {
            "copy entries"
        } else {
            "install keys only"
        };
        self.console.approve(
            &format!(
                "{ask}\nRestore {fingerprint} from network {} owner {} vault {} to {mode}?",
                backup.domain.issuer.id,
                backup.domain.collection.subject,
                backup.domain.collection.collection
            ),
            self.until,
        )?;
        let pass = self.console.password("Backup passphrase > ")?;
        let wrapping = derive(&pass, &backup.salt)?;
        let clear = Zeroizing::new(aead::open(&wrapping, &binding(&backup)?, &backup.sealed)?);
        let keys: Keys = serde_json::from_slice(&clear)?;
        ensure!(
            keys.domain == backup.domain
                && !keys.versions.is_empty()
                && !keys.versions.contains_key(&0),
            "invalid vault keys"
        );
        if bulk {
            self.vault.active(domain)?.restoring = Some((fingerprint, keys));
        } else {
            let new = self.console.new_password()?;
            ensure!(
                *pass != *new && !self.vault.same_password(&new)?,
                "choose a new vault passphrase"
            );
            let salt = crypto::random()?;
            self.vault
                .safes
                .push(wrap(&keys, salt, &*derive(&new, &salt)?)?);
            self.vault.dirty = true;
        }
        Ok(())
    }
    fn copy_password(
        &mut self,
        domain: Domain,
        ask: &str,
        stored: &Stored,
        backup: Option<Address>,
    ) -> Result<Record> {
        let r = &stored.record.body;
        let old = r.item.collection;
        let item = domain.collection.item(r.item.key);
        self.vault.active(domain)?;
        self.console.approve(
            &format!(
                "{ask}\nCopy encrypted entry {} revision {} from collection {}?",
                item.key, r.revision, old.collection
            ),
            self.until,
        )?;
        let source = if let Some(id) = backup {
            let (expected, keys) = self
                .vault
                .active(domain)?
                .restoring
                .as_ref()
                .context("restore expired")?;
            ensure!(id == *expected, "different backup");
            keys
        } else {
            ensure!(old.subject == domain.collection.subject, "wrong subject");
            self.password_keys(Domain {
                collection: old,
                ..domain
            })?
        };
        checked(stored, source.domain, item.key)?;
        let secret = Secret(
            source
                .versions
                .get(&private::version(r)?)
                .context("missing source key")?
                .0,
        );
        let target = &self.vault.active(domain)?.keys;
        ensure!(target.versions.len() == 1, "expected a fresh vault");
        private::copy_value(
            &secret.0,
            r,
            &target.versions.get(&1).context("missing key")?.0,
            item,
            Some(INNER),
        )
    }
}

impl Safe {
    pub fn domain(&self) -> Domain {
        self.domain
    }
    pub fn export(&self, pass: &[u8]) -> Result<Keys> {
        Ok(unlock(self, pass, 1)?.keys)
    }
    pub fn reseal(keys: &Keys, pass: &[u8]) -> Result<Self> {
        let salt = crypto::random()?;
        wrap(keys, salt, &*derive(pass, &salt)?)
    }
}
