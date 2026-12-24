//! Recipient authorization and one-time transaction state. Only the agent sees the selected key material.
use crate::{
    policy::{self, Target},
    private::{Keys, Secret},
    sign::Session,
};
mod selection;
use anyhow::{Context, Result, ensure};
use crypto::{Address, EphemeralKey, Id};
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use trust_network::agent::{
    Reply,
    transfer::{Operation, Outcome, Package, Recipient, Shared, fingerprint},
};
use zeroize::Zeroizing;
const FORMAT: &str = "tn/recipient/1";

#[derive(Default, Serialize, Deserialize)]
pub struct Ledger {
    #[serde(default)]
    installed: std::collections::BTreeMap<String, Vec<trust_network::agent::transfer::Persona>>,
    pending: Vec<(Recipient, Secret)>,
    accepted: Vec<(Address, Shared)>,
}

#[derive(Serialize, Deserialize)]
enum Payload {
    Selection(selection::Bundle),
    Reader { info: Shared, key: Secret },
}
fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
fn valid(recipient: &Recipient) -> Result<()> {
    let t = now()?;
    ensure!(
        recipient.format == FORMAT && recipient.expires > t && recipient.expires <= t + 900,
        "unknown or expired recipient"
    );
    Ok(())
}

fn seal(recipient: Recipient, payload: Payload) -> Result<Package> {
    valid(&recipient)?;
    let key = Zeroizing::new(crypto::random()?);
    let wrapped = crypto::deliver_key(&recipient.public, &key)?;
    let data = Zeroizing::new(serde_json::to_vec(&payload)?);
    let sealed = crypto::aead::seal(&key, &serde_json::to_vec(&recipient)?, &data)?;
    Ok(Package {
        recipient,
        wrapped,
        sealed,
    })
}
fn open(ledger: &Ledger, package: &Package) -> Result<Payload> {
    let request = &package.recipient;
    valid(request)?;
    let (_, seed) = ledger
        .pending
        .iter()
        .find(|(r, _)| r == request)
        .context("unrecognized request")?;
    let receiver = EphemeralKey::from_seed(&seed.0)?;
    let key = Zeroizing::new(receiver.receive(&package.wrapped)?);
    let bytes = Zeroizing::new(crypto::aead::open(
        &key,
        &serde_json::to_vec(request)?,
        &package.sealed,
    )?);
    Ok(serde_json::from_slice(&bytes)?)
}

impl Session<'_> {
    pub fn transfer(&mut self, op: Operation) -> Result<Reply> {
        ensure!(
            self.app.manager
                && self
                    .app
                    .allows(policy::Operation::Transfer, "", "", &Target::default()),
            "transfer denied"
        );
        let result = match op {
            Operation::Select {
                recipient,
                expected,
                choices,
            } => self.select_personas(recipient, expected, choices)?,
            Operation::Install {
                package,
                expected,
                pins,
                existing,
            } => self.import_personas(package, expected, pins, existing)?,
            Operation::Receive { seconds } => {
                ensure!((1..=900).contains(&seconds), "invalid lifetime");
                let seed = Secret(crypto::random()?);
                let request = Recipient {
                    format: FORMAT.into(),
                    transaction: Id::new()?,
                    public: EphemeralKey::from_seed(&seed.0)?.public,
                    expires: now()? + seconds,
                };
                self.console.approve(&format!("Create one recipient. Compare this request fingerprint at the sending terminal\n{}\nExpires {}",fingerprint(&request)?,request.expires),self.until)?;
                let t = now()?;
                let pending = &mut self.vault.transfers.pending;
                pending.retain(|(r, _)| r.expires > t);
                ensure!(pending.len() < 32, "too many outstanding requests");
                pending.push((request.clone(), seed));
                self.vault.dirty = true;
                Outcome::Request(request)
            }
            Operation::Cancel { transaction } => {
                let pending = &mut self.vault.transfers.pending;
                let i = pending
                    .iter()
                    .position(|(r, _)| r.transaction == transaction)
                    .context("no such request")?;
                self.console.approve(
                    &format!("Cancel recipient request {transaction}"),
                    self.until,
                )?;
                pending.remove(i);
                self.vault.dirty = true;
                Outcome::Cancelled
            }
            Operation::Share {
                passwords,
                recipient,
                expected,
                domain,
                version,
                grant,
            } => {
                valid(&recipient)?;
                ensure!(fingerprint(&recipient)? == expected, "recipient changed");
                grant.verify(grant.issuer)?;
                let c = domain.collection;
                let target = trust_network::resources::Target::Collection(c);
                ensure!(
                    grant.body.network == domain.issuer
                        && grant.issuer.id == c.subject
                        && grant.body.profile == "ids/2"
                        && grant.body.scope == target.scope()?
                        && grant.body.covers(
                            grant.body.subject.identity()?,
                            &target.read(),
                            now()?
                        ),
                    "invalid reader grant"
                );
                let info = Shared {
                    passwords,
                    domain,
                    version,
                    reader: grant.body.subject.identity()?,
                };
                let kind = if passwords {
                    "password vault"
                } else {
                    "private collection"
                };
                self.console.approve(&format!("Compare request {expected} expires {}\nSend reader {} the {kind} key for ALL records under network {} subject {} collection {} version {version}. No signing keys. Copies remain after withdrawal.",recipient.expires,info.reader,domain.issuer.id,c.subject,c.collection),self.until)?;
                let keys = if passwords {
                    self.password_keys(domain)?
                } else {
                    self.vault
                        .collections
                        .iter()
                        .find(|k| k.domain == domain)
                        .context("missing collection")?
                };
                let secret = keys.versions.get(&version).context("missing key")?;
                let package = seal(
                    recipient,
                    Payload::Reader {
                        info,
                        key: Secret(secret.0),
                    },
                )?;
                self.console.approve(
                    &format!(
                        "Release package {}. Verify this fingerprint on the receiving console.",
                        fingerprint(&package)?
                    ),
                    self.until,
                )?;
                valid(&package.recipient)?;
                if passwords {
                    self.password_keys(domain)?;
                }
                Outcome::Sent(package)
            }
            Operation::Accept {
                passwords,
                package,
                expected,
                reader,
                issuer,
            } => {
                ensure!(fingerprint(&package)? == expected, "package changed");
                ensure!(
                    self.keys().iter().any(|k| k.credential == reader),
                    "reader unavailable"
                );
                if let Some((_, prior)) = self
                    .vault
                    .transfers
                    .accepted
                    .iter()
                    .find(|(id, _)| *id == expected)
                {
                    ensure!(
                        prior.passwords == passwords
                            && prior.reader == reader.id
                            && prior.domain.issuer == issuer,
                        "different context"
                    );
                    Outcome::Shared(prior.clone())
                } else {
                    let Payload::Reader { info, key } = open(&self.vault.transfers, &package)?
                    else {
                        anyhow::bail!("expected reader package")
                    };
                    let domain = info.domain;
                    ensure!(
                        info.passwords == passwords
                            && info.reader == reader.id
                            && domain.issuer == issuer
                            && info.version > 0
                            && domain.collection.subject != reader.id,
                        "wrong destination"
                    );
                    let kind = if passwords {
                        "password vault"
                    } else {
                        "private collection"
                    };
                    self.console.approve(&format!("Verify {kind} package {expected} with the source console\nRequest {}\nReader {} network {} owner {} collection {} key version {}. No signing keys.",fingerprint(&package.recipient)?,reader.id,issuer.id,domain.collection.subject,domain.collection.collection,info.version),self.until)?;
                    valid(&package.recipient)?;
                    if passwords {
                        self.receive_password_key(domain, info.version, key, || {
                            valid(&package.recipient)
                        })?;
                    } else if let Some(keys) = self
                        .vault
                        .collections
                        .iter_mut()
                        .find(|k| k.domain == domain)
                    {
                        ensure!(
                            !keys.versions.contains_key(&info.version),
                            "key version conflict"
                        );
                        keys.versions.insert(info.version, key);
                    } else {
                        self.vault.collections.push(Keys {
                            domain,
                            versions: [(info.version, key)].into(),
                        });
                    }
                    self.vault
                        .transfers
                        .pending
                        .retain(|(r, _)| *r != package.recipient);
                    self.vault.transfers.accepted.push((expected, info.clone()));
                    self.vault.dirty = true;
                    Outcome::Shared(info)
                }
            }
        };
        Ok(Reply::Transfer(Box::new(result)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trust_network::{Wallet, agent::private::Domain, resources::Collection};
    fn request() -> Result<(Recipient, Secret)> {
        let secret = Secret(crypto::random()?);
        Ok((
            Recipient {
                format: FORMAT.into(),
                transaction: Id::new()?,
                public: EphemeralKey::from_seed(&secret.0)?.public,
                expires: now()? + 120,
            },
            secret,
        ))
    }

    #[test]
    fn sibling_recipient_tampering_expiry_and_cancel_fail() -> Result<()> {
        let mut ledger = Ledger::default();
        let (first, secret) = request()?;
        let (other, sibling) = request()?;
        let domain = Domain {
            issuer: Wallet::new()?.credential(),
            collection: Collection {
                subject: Id::new()?,
                collection: Id::new()?,
            },
        };
        let info = Shared {
            passwords: false,
            domain,
            version: 1,
            reader: Id::new()?,
        };
        let mut package = seal(
            first.clone(),
            Payload::Reader {
                info,
                key: Secret(crypto::random()?),
            },
        )?;
        ledger.pending.push((other.clone(), sibling));
        assert!(open(&ledger, &package).is_err());
        package.recipient = other;
        assert!(open(&ledger, &package).is_err());
        package.recipient = first.clone();
        ledger.pending.push((first, secret));
        open(&ledger, &package)?;
        package.sealed[27] ^= 1;
        assert!(open(&ledger, &package).is_err());
        package.sealed[27] ^= 1;
        ledger.pending.clear();
        assert!(open(&ledger, &package).is_err());
        package.recipient.expires = now()?;
        assert!(valid(&package.recipient).is_err());
        Ok(())
    }
}
