use crate::{
    policy::{self, Target},
    sign::{Session, check_label},
    vault::derive,
};
use anyhow::{Context, Result, ensure};
use crypto::{Id, Wallet};
use trust_network::agent::{
    Key, Reply,
    backup::{Operation, Outcome, Package},
};
use zeroize::Zeroizing;

const FORMAT: &str = "tn/ed25519-argon2id13-m64-t3-xchacha20poly1305/1";
fn metadata(p: &Package) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(&(
        &p.format,
        "software signing key",
        p.id,
        p.credential,
        p.salt,
    ))?)
}

/// Explicit imports may contain a later key without the initial key.
pub fn compatible(keys: &[Key], key: &Key) -> Result<()> {
    check_label(&key.identity)?;
    check_label(&key.name)?;
    for k in keys {
        ensure!(
            (key.identity == k.identity) == (key.credential.id == k.credential.id),
            "identity conflict"
        );
        ensure!(
            key.credential.key != k.credential.key
                && (k.identity != key.identity || k.name != key.name),
            "duplicate credential or name"
        );
    }
    Ok(())
}

impl Session<'_> {
    pub fn backup(&mut self, op: Operation) -> Result<Reply> {
        let permitted = |key: &Key| {
            self.app.manager
                && self.app.allows(
                    policy::Operation::Backup,
                    &key.identity,
                    &key.name,
                    &Target::default(),
                )
        };
        let outcome = match op {
            Operation::Seal { key, destination } => {
                ensure!(permitted(&key), "backup forbidden");
                let wallet = self.vault.wallet(&key).context("expected software key")?;
                let mut package = Package {
                    format: FORMAT.into(),
                    id: Id::new()?,
                    credential: key.credential,
                    salt: crypto::random()?,
                    sealed: Vec::new(),
                };
                self.console.approve(&format!("Back up only {}/{} subject {} credential {} to {destination:?}\nPackage {}. Retained until removed. Copies can sign anywhere this credential is recognized. Use an independent backup passphrase.",key.identity,key.name,key.credential.id,package.fingerprint()?,package.id),self.until)?;
                let password = self.console.new_password()?;
                ensure!(
                    !self.vault.same_password(&password)?,
                    "choose a separate backup passphrase"
                );
                let wrapping = derive(&password, &package.salt)?;
                let mut bytes = Zeroizing::new(Vec::with_capacity(1024));
                serde_json::to_writer(&mut *bytes, &(&key, wallet))?;
                package.sealed = crypto::aead::seal(&wrapping, &metadata(&package)?, &bytes)?;
                Outcome::Sealed(package)
            }
            Operation::Open {
                package,
                expected,
                install,
            } => {
                ensure!(
                    package.format == FORMAT
                        && package.fingerprint()? == expected
                        && package.sealed.len() <= 2048,
                    "unrecognized software key"
                );
                let purpose = if install { "Restore" } else { "Verify only" };
                self.console.approve(
                    &format!(
                        "{purpose} package {} for {} credential {expected}",
                        package.id, package.credential.id
                    ),
                    self.until,
                )?;
                let pass = self.console.password("Independent backup passphrase > ")?;
                let wrapping = derive(&pass, &package.salt)?;
                let bytes = Zeroizing::new(crypto::aead::open(
                    &wrapping,
                    &metadata(&package)?,
                    &package.sealed,
                )?);
                let (key, wallet): (Key, Wallet) = serde_json::from_slice(&bytes)?;
                ensure!(
                    key.credential == package.credential
                        && wallet.credential() == key.credential
                        && permitted(&key),
                    "mismatched or unauthorized key"
                );
                if install {
                    compatible(&self.keys(), &key)?;
                    self.console.approve(&format!("Install only {}/{} under local protection. Every network recognizing {} with credential {expected} accepts signatures from this copy. Check recognition before use.",key.identity,key.name,key.credential.id),self.until)?;
                    self.vault.install_copy(&key, wallet)?;
                }
                Outcome::Verified(key)
            }
        };
        Ok(Reply::Backup(Box::new(outcome)))
    }
}
