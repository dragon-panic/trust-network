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
    pub fn private(
        &mut self,
        domain: Domain,
        access: Access,
        selected: Option<trust_network::agent::Key>,
    ) -> Result<Reply> {
        let collection = domain.collection;
        let target = Target {
            network: Some(domain.issuer.id),
            collection: Some(collection.collection),
            ..Default::default()
        };
        if let Some(key) = selected {
            let (op, schema) = match &access {
                Access::Initialize => (Operation::PrivateInit, None),
                Access::Seal { schema, .. } | Access::Read { schema, .. } => {
                    (Operation::PrivateValue, Some(schema.as_str()))
                }
                _ => anyhow::bail!("management operation"),
            };
            ensure!(
                key.credential.id == collection.subject
                    && self
                        .app
                        .allows(op, &key.identity, &key.name, &Target { schema, ..target }),
                "private value outside persona or scope"
            );
        } else {
            ensure!(
                self.app.manager && self.app.allows(Operation::Private, "", "", &target),
                "private access denied"
            );
        }
        if let Access::Copy { stored } = access {
            let record = &stored.record.body;
            let old = record.item.collection;
            ensure!(
                old.subject == collection.subject
                    && self.app.allows(
                        Operation::Private,
                        "",
                        "",
                        &Target {
                            collection: Some(old.collection),
                            ..target
                        }
                    ),
                "copy outside scope"
            );
            stored.verify(
                domain.issuer,
                stored.receipt.issuer,
                record.item,
                private::SCHEMA,
            )?;
            let confirmed = self.console.approve(
                &format!(
                    "Re-encrypt item {} from collection {} into {} for {} on network {}?",
                    record.item.key,
                    old.collection,
                    collection.collection,
                    collection.subject,
                    domain.issuer.id
                ),
                self.until,
            );
            *self.confirmation = Some(confirmed.is_ok());
            confirmed?;
            let keys = |collection| {
                self.vault
                    .collections
                    .iter()
                    .find(|k| {
                        k.domain
                            == Domain {
                                collection,
                                ..domain
                            }
                    })
                    .context("missing collection keys")
            };
            let source = &keys(old)?
                .versions
                .get(&private::version(record)?)
                .context("missing key")?
                .0;
            let dest = keys(collection)?;
            ensure!(dest.versions.len() == 1, "expected fresh collection");
            let value = private::copy_value(
                source,
                record,
                &dest.versions.get(&1).context("missing initial key")?.0,
                collection.item(record.item.key),
                None,
            )?;
            return Ok(Reply::Private(Output::Prepared(Box::new(value))));
        }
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
            Access::Copy { .. } => unreachable!(),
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
                "Release {schema:?} from item {} revision {} to the requesting application",
                stored.record.body.item.key, stored.record.body.revision
            ),
        };
        let confirmed = self.console.approve(
            &format!(
                "{:?} requests: {details}\nnetwork {} subject {} collection {}",
                self.app.program, domain.issuer.id, collection.subject, collection.collection
            ),
            self.until,
        );
        *self.confirmation = Some(confirmed.is_ok());
        confirmed?;
        let output = match access {
            Access::Copy { .. } => unreachable!(),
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
