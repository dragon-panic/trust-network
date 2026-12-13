//! Per-collection data keys live inside the encrypted agent snapshot.
use crate::{
    policy::{Operation, Target},
    sign::Session,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use trust_network::{
    agent::{
        Reply,
        private::{Access, Domain, Output},
    },
    resources::private,
};
use zeroize::Zeroize;

#[derive(Serialize, Deserialize)]
pub struct Secret(pub [u8; 32]);
impl Drop for Secret {
    fn drop(&mut self) {
        self.0.zeroize()
    }
}

#[derive(Serialize, Deserialize)]
pub struct Keys {
    pub domain: Domain,
    pub versions: std::collections::BTreeMap<u32, Secret>,
}

impl Session<'_> {
    pub fn private(&mut self, domain: Domain, access: Access) -> Result<Reply> {
        let collection = domain.collection;
        let target = Target {
            network: Some(domain.issuer.id),
            collection: Some(collection.collection),
            ..Default::default()
        };
        ensure!(
            self.app.manager && self.app.allows(Operation::Private, "", "", &target),
            "private access denied"
        );
        let keys = self
            .vault
            .collections
            .iter_mut()
            .find(|k| k.domain == domain);
        let last = keys
            .as_ref()
            .and_then(|k| k.versions.keys().last().copied())
            .unwrap_or_default();
        let details = match &access {
            Access::Initialize => "Create private collection key".into(),
            Access::Rotate { current } => {
                format!("Replace collection key version {current} for future writes")
            }
            Access::Seal {
                key,
                expected,
                schema,
                ..
            } => format!(
                "Encrypt {schema:?} for item {key} after revision {expected} with key {last}"
            ),
            Access::Read { stored, schema } => format!(
                "Release {schema:?} from item {} revision {} to the requesting manager",
                stored.record.body.item.key, stored.record.body.revision
            ),
        };
        self.console.approve(
            &format!(
                "{:?} requests: {details}\nnetwork {} subject {} collection {}",
                self.app.program, domain.issuer.id, collection.subject, collection.collection
            ),
            self.until,
        )?;
        let output = match access {
            Access::Initialize => {
                if last == 0 {
                    self.vault.collections.push(Keys {
                        domain,
                        versions: [(1, Secret(crypto::random()?))].into(),
                    });
                    self.vault.dirty = true;
                }
                Output::Version(last.max(1))
            }
            Access::Rotate { current } => {
                let keys = keys.context("collection key missing")?;
                let next = current.checked_add(1).context("version exhausted")?;
                ensure!(last == current || last == next, "stale version");
                if last == current {
                    keys.versions.insert(next, Secret(crypto::random()?));
                    self.vault.dirty = true;
                }
                Output::Version(next)
            }
            Access::Seal {
                key,
                expected,
                schema,
                value,
            } => {
                let keyset = keys.context("collection key missing")?;
                let secret = &keyset.versions.get(&last).context("missing key version")?.0;
                Output::Prepared(Box::new(private::encrypt(
                    secret,
                    last,
                    collection.item(key),
                    expected,
                    &schema,
                    &value,
                )?))
            }
            Access::Read { stored, schema } => {
                let record = &stored.record.body;
                stored.verify(
                    domain.issuer,
                    stored.receipt.issuer,
                    collection.item(record.item.key),
                    private::SCHEMA,
                )?;
                let secret = &keys
                    .context("collection key missing")?
                    .versions
                    .get(&private::version(record)?)
                    .context("missing key version")?
                    .0;
                Output::Opened(private::decrypt(secret, record, &schema)?)
            }
        };
        Ok(Reply::Private(output))
    }
}
