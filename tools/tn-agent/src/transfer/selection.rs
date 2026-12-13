use super::*;
use crate::{backup::compatible, sign::check_label};
use crypto::{Credential, Wallet};
use std::collections::BTreeSet;
use trust_network::{
    agent::transfer::{AccessKey, Persona},
    resources::{Collection, address::ResourceAddress},
};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Bundle {
    selected: Vec<Persona>,
    signing: Vec<Wallet>,
    access: Vec<Secret>,
}

fn description(selected: &[Persona]) -> Result<String> {
    let mut lines = vec![];
    for p in selected {
        lines.push(format!(
            "Persona {:?} {}. Selected software keys: {}",
            p.name,
            p.subject,
            p.keys.len()
        ));
        for k in &p.keys {
            lines.push(format!("  {:?} fingerprint {}. A copy can sign on EVERY network recognizing this credential. Rotate everywhere to revoke.",k.name,Address::of(&k.credential.key)));
        }
        for c in &p.contexts {
            lines.push(format!(
                "  Context {:?} issuer {} fingerprint {} preferences {}",
                c.name,
                c.issuer.id,
                Address::of(&c.issuer.key),
                c.preferences
            ));
            for k in &c.access {
                lines.push(format!("  ALL records in {:?} {} version {}. Withhold this key if any record must stay private.",k.name,k.domain.collection.collection,k.version));
            }
        }
    }
    Ok(lines.join("\n"))
}

fn filter(fields: &mut serde_json::Value, excluded: &BTreeSet<Id>) -> Result<()> {
    let collection = |v: &serde_json::Value| {
        serde_json::from_value::<Collection>(v.clone())
            .is_ok_and(|c| !excluded.contains(&c.subject))
    };
    if let Some(defaults) = fields
        .get_mut("collections")
        .and_then(serde_json::Value::as_object_mut)
    {
        defaults.retain(|_, c| collection(c));
    }
    if let Some(groups) = fields
        .get_mut("groups")
        .and_then(serde_json::Value::as_object_mut)
    {
        groups.retain(|_, v| {
            if let Some(group) = v.as_array_mut() {
                group.retain(|e| collection(e));
                !group.is_empty()
            } else {
                false
            }
        });
    }
    if let Some(bookmarks) = fields
        .get_mut("bookmarks")
        .and_then(serde_json::Value::as_object_mut)
    {
        bookmarks.retain(|_, v| {
            v.as_str()
                .and_then(|s| s.parse::<ResourceAddress>().ok())
                .is_some_and(|a| !excluded.contains(&a.link.item().collection.subject))
        });
    }
    Ok(())
}

impl Session<'_> {
    fn pick(&mut self, title: &str, choices: Vec<String>) -> Result<Vec<String>> {
        let line = self.console.decision(
            &format!("{title} {choices:?}\nChoose comma-separated names. Enter selects none > "),
            self.until,
        )?;
        if line.trim().is_empty() {
            return Ok(vec![]);
        }
        let mut selected = vec![];
        for value in line.split(',').map(str::trim) {
            ensure!(
                choices.iter().any(|v| v == value) && !selected.iter().any(|v| v == value),
                "unknown or repeated choice"
            );
            selected.push(value.to_owned());
        }
        Ok(selected)
    }

    pub(super) fn select_personas(
        &mut self,
        recipient: Recipient,
        expected: Address,
        choices: Vec<Persona>,
    ) -> Result<Outcome> {
        valid(&recipient)?;
        ensure!(fingerprint(&recipient)? == expected, "recipient changed");
        let names = self.pick(
            &format!(
                "Compare request {expected} expires {}. Personas",
                recipient.expires
            ),
            choices.iter().map(|p| p.name.clone()).collect(),
        )?;
        ensure!(!names.is_empty(), "empty selection");
        let excluded = self
            .keys()
            .into_iter()
            .filter(|k| !names.contains(&k.identity))
            .map(|k| k.credential.id)
            .collect();
        let mut selected = vec![];
        let mut signing = vec![];
        let mut access = vec![];
        for name in names {
            let mut p = choices
                .iter()
                .find(|p| p.name == name)
                .context("unknown persona")?
                .clone();
            check_label(&p.name)?;
            let contexts: Vec<_> = p.contexts.iter().map(|c| c.name.clone()).collect();
            p.keys = self
                .vault
                .keys()
                .into_iter()
                .filter(|k| k.identity == name && k.credential.id == p.subject)
                .collect();
            let keys=self.pick(&format!("{name} software keys. Copies work wherever recognized. Check all attached networks {contexts:?}"),p.keys.iter().map(|k|k.name.clone()).collect())?;
            p.keys.retain(|k| keys.contains(&k.name));
            for key in &p.keys {
                let wallet = self.vault.wallet(key).context("not a software key")?;
                let mut buf = Zeroizing::new(Vec::with_capacity(256));
                serde_json::to_writer(&mut *buf, wallet)?;
                signing.push(Wallet::from_json(&buf)?);
            }
            let networks = self.pick(&format!("{name} contexts"), contexts)?;
            p.contexts.retain(|c| networks.contains(&c.name));
            for c in &mut p.contexts {
                let label = format!("{name}@{}", c.name);
                let preferences=self.pick(&format!("{label} preference categories. Excluded local subjects are removed from references."),["services","apps","collections","groups","bookmarks"].map(str::to_owned).into())?;
                let fields = c
                    .preferences
                    .as_object_mut()
                    .context("invalid context preferences")?;
                fields.retain(|n, _| {
                    preferences.iter().any(|v| {
                        v == match n.as_str() {
                            "service_defaults" => "services",
                            "app_defaults" => "apps",
                            _ => n,
                        }
                    })
                });
                filter(&mut c.preferences, &excluded)?;
                let title = |key: &AccessKey| format!("{}/{}", key.name, key.version);
                let albums = self.pick(
                    &format!(
                        "{label} collection keys. Each unlocks every record under that version."
                    ),
                    c.access.iter().map(title).collect(),
                )?;
                c.access.retain(|k| albums.contains(&title(k)));
                for k in &c.access {
                    ensure!(
                        k.domain.issuer == c.issuer && k.domain.collection.subject == p.subject,
                        "wrong collection domain"
                    );
                    let source = self
                        .vault
                        .collections
                        .iter()
                        .find(|key| key.domain == k.domain)
                        .context("missing keyring")?;
                    access.push(Secret(
                        source
                            .versions
                            .get(&k.version)
                            .context("missing version")?
                            .0,
                    ));
                }
            }
            selected.push(p);
        }
        self.console.approve(
            &format!(
                "Release only these selections to request {expected}?\n{}",
                description(&selected)?
            ),
            self.until,
        )?;
        let package = seal(
            recipient,
            Payload::Selection(Bundle {
                selected,
                signing,
                access,
            }),
        )?;
        self.console.approve(
            &format!(
                "Release package {}. Compare the fingerprint at the receiving terminal.",
                fingerprint(&package)?
            ),
            self.until,
        )?;
        Ok(Outcome::Sent(package))
    }

    pub(super) fn import_personas(
        &mut self,
        package: Package,
        expected: Address,
        pins: Vec<Credential>,
        existing: Vec<(String, Id)>,
    ) -> Result<Outcome> {
        ensure!(fingerprint(&package)? == expected, "package changed");
        if let Some(previous) = self.vault.transfers.installed.get(&expected.to_string()) {
            return Ok(Outcome::Installed(previous.clone()));
        }
        let Payload::Selection(bundle) = open(&self.vault.transfers, &package)? else {
            anyhow::bail!("not a participant selection")
        };
        let Bundle {
            selected,
            signing,
            access,
        } = bundle;
        let mut inventory = self.keys();
        let mut checks = signing.iter();
        let mut count = 0;
        let mut names = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for person in &selected {
            check_label(&person.name)?;
            ensure!(
                names.insert(&person.name) && ids.insert(person.subject),
                "duplicate persona"
            );
            ensure!(
                existing
                    .iter()
                    .all(|(name, id)| (name == &person.name) == (*id == person.subject)),
                "conflicting local identity"
            );
            for key in &person.keys {
                ensure!(
                    key.identity == person.name
                        && key.credential.id == person.subject
                        && checks
                            .next()
                            .is_some_and(|w| w.credential() == key.credential),
                    "credential mismatch"
                );
                compatible(&inventory, key)?;
                inventory.push(key.clone());
            }
            for ctx in &person.contexts {
                check_label(&ctx.name)?;
                ensure!(
                    pins.contains(&ctx.issuer),
                    "attach and verify the network first"
                );
                for k in &ctx.access {
                    check_label(&k.name)?;
                    ensure!(
                        k.domain.issuer == ctx.issuer
                            && k.domain.collection.subject == person.subject
                            && k.version > 0,
                        "collection outside selection"
                    );
                    ensure!(
                        !self
                            .vault
                            .collections
                            .iter()
                            .any(|keys| keys.domain == k.domain
                                && keys.versions.contains_key(&k.version)),
                        "conflicting collection key"
                    );
                    count += 1;
                }
            }
        }
        ensure!(
            checks.next().is_none() && count == access.len(),
            "extra keys"
        );
        self.console.approve(&format!("Compare package {expected} from the source. Request {}\nInstall selected material under local protection?\n{}",fingerprint(&package.recipient)?,description(&selected)?),self.until)?;
        valid(&package.recipient)?;
        for (key, wallet) in selected.iter().flat_map(|p| &p.keys).zip(signing) {
            self.vault.install_copy(key, wallet)?;
        }
        for (k, key) in selected
            .iter()
            .flat_map(|p| &p.contexts)
            .flat_map(|c| &c.access)
            .zip(access)
        {
            if let Some(set) = self
                .vault
                .collections
                .iter_mut()
                .find(|v| v.domain == k.domain)
            {
                ensure!(
                    set.versions.insert(k.version, key).is_none(),
                    "repeated version"
                );
            } else {
                self.vault.collections.push(Keys {
                    domain: k.domain,
                    versions: [(k.version, key)].into(),
                });
            }
        }
        self.vault
            .transfers
            .pending
            .retain(|(r, _)| *r != package.recipient);
        self.vault
            .transfers
            .installed
            .insert(expected.to_string(), selected.clone());
        self.vault.dirty = true;
        Ok(Outcome::Installed(selected))
    }
}
