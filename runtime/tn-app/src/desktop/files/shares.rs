//! Item authorization and key disclosure are separate. An owner-only header
//! travels with the publication so another installation can administer it.
use super::library::*;
use crate::storage::Space;
use anyhow::{Context, Result, ensure};
use crypto::aead;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    time::{SystemTime, UNIX_EPOCH},
};
use trust_network::{
    Authority, Credential, Id, Signed, Signer, Wallet,
    agent::reader::{Access as ReaderAccess, Reader},
    authorization::{Grant, Revoke},
    community::{self, Issue, Key, Policy},
    local_operator::{self, Request},
    resolution::Registration,
    resources::{address::ResourceAddress, *},
};

pub fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Description {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub community: Option<Policy>,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub members: Vec<Entry>,
    pub readers: Vec<Id>,
    pub transferable: bool,
    pub through: u64,
}
impl Description {
    pub fn validate(&self, network: &Authority) -> Result<()> {
        ensure!(
            safe_name(&self.title)
                && self.description.len() <= 1024
                && !self.description.chars().any(char::is_control)
                && self.tags.len() <= 16
                && self.tags.iter().all(|s| safe_name(s)),
            "invalid share description"
        );
        ensure!(
            (1..=16).contains(&self.members.len())
                && (1..=8).contains(&self.readers.len())
                && (!self.transferable || self.readers.len() == 1),
            "invalid audience or member count"
        );
        if let Some(policy) = &self.community {
            ensure!(
                policy.club.network == network.issuer
                    && policy.through == self.through
                    && !self.transferable
                    && self.readers == [policy.club.desk.id],
                "invalid community audience"
            );
        }
        let mut ids = BTreeSet::new();
        for m in &self.members {
            m.verify(network)?;
            ensure!(
                ids.insert(m.id) && m.stream.root.is_some(),
                "each member needs a distinct ID and retained root"
            );
        }
        Ok(())
    }
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Administration {
    key: [u8; 32],
    grants: Vec<(Reader, Signed<Grant>)>,
    bearer: Option<Vec<u8>>,
}
impl Drop for Administration {
    fn drop(&mut self) {
        crypto::wipe(&mut self.key);
        if let Some(bytes) = &mut self.bearer {
            crypto::wipe(bytes)
        }
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Published {
    pub pin: Exact,
    pub doc: Description,
    pub admin: Administration,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ticket {
    pub(super) address: String,
    key: [u8; 32],
    bearer: Option<Vec<u8>>,
}
impl Drop for Ticket {
    fn drop(&mut self) {
        crypto::wipe(&mut self.key);
        if let Some(bytes) = &mut self.bearer {
            crypto::wipe(bytes)
        }
    }
}

fn split(value: &[u8]) -> Result<(&[u8], &[u8])> {
    let value = community::payload(value)?;
    let n = u32::from_be_bytes(value.get(..4).context("missing header")?.try_into()?) as usize;
    ensure!(n <= value.len() - 4, "invalid header length");
    Ok(value[4..].split_at(n))
}
fn context(pin: &Exact) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec(&(SHARE, pin.item, pin.revision))?)
}
fn decrypt(pin: &Exact, bytes: &[u8], key: &[u8; 32]) -> Result<Description> {
    Ok(serde_json::from_slice(&aead::open(
        key,
        &context(pin)?,
        split(bytes)?.1,
    )?)?)
}
impl Published {
    pub fn publish_to_club(&self, account: &Account) -> Result<()> {
        let policy = self.doc.community.clone().context("choose a community")?;
        let client = community::Client {
            network: &account.network,
            signer: &account.signer,
            desk: policy.club.desk,
        };
        client.publish(
            &Issue {
                pin: self.pin.clone(),
                policy,
            },
            Key(self.admin.key),
        )
    }

    pub fn address(&self, network: Id, exact: bool) -> String {
        let link = if exact {
            Link::Revision(self.pin.clone())
        } else {
            Link::Address {
                item: self.pin.item,
                schema: SHARE.into(),
            }
        };
        ResourceAddress {
            network: Some(network),
            link,
        }
        .to_string()
    }

    pub fn link(&self, network: Id, exact: bool) -> Result<Ticket> {
        ensure!(
            self.doc.community.is_none(),
            "a club program has no personal ticket"
        );
        Ok(Ticket {
            address: self.address(network, exact),
            key: self.admin.key,
            bearer: self.admin.bearer.clone(),
        })
    }
    pub fn active(&self) -> Result<bool> {
        Ok(now()? <= self.doc.through)
    }
}
pub enum AccessLink {
    Personal(Ticket),
    Community(Box<Issue>),
}
impl AccessLink {
    pub fn read(&self, network: &Authority, reader: &impl Signer) -> Result<(Exact, Description)> {
        match self {
            Self::Personal(t) => t.read(network, reader),
            Self::Community(issue) => read_community(network, reader, issue),
        }
    }
}

pub fn read_community(
    network: &Authority,
    reader: &impl Signer,
    issue: &Issue,
) -> Result<(Exact, Description)> {
    let client = community::Client {
        network,
        signer: reader,
        desk: issue.policy.club.desk,
    };
    let (stored, key) = client.open(issue)?;
    let doc = decrypt(
        &issue.pin,
        stored
            .record
            .body
            .content
            .inline()
            .context("invalid program")?,
        &key.0,
    )?;
    ensure!(
        doc.community.as_ref() == Some(&issue.policy) && doc.through >= now()?,
        "invalid or expired policy"
    );
    doc.validate(network)?;
    Ok((issue.pin.clone(), doc))
}

pub fn terms(policy: &Policy) -> String {
    let history = match policy.history {
        community::History::SinceJoining => {
            "readers must have been members at release and still be members"
        }
        community::History::IncludeEarlier => "new readers can open earlier issues",
    };
    format!(
        "Club {} key {} · desk {} key {} · active reader at each open through {} · {history} · IDS {} assignment {}",
        policy.club.authority.id,
        trust_network::Address::of(&policy.club.authority.key),
        policy.club.desk.id,
        trust_network::Address::of(&policy.club.desk.key),
        policy.through,
        policy.provider.id,
        policy.assignment
    )
}

impl Ticket {
    pub fn bearer(&self) -> Result<Option<Wallet>> {
        self.bearer.as_deref().map(Wallet::from_json).transpose()
    }
    pub fn read(&self, network: &Authority, reader: &impl Signer) -> Result<(Exact, Description)> {
        let address: ResourceAddress = self.address.parse()?;
        ensure!(
            address.network == Some(network.issuer.id) && address.link.schema() == SHARE,
            "wrong network or share schema"
        );
        let item = address.link.item();
        let mut route = network.open_collection(reader, item.collection)?;
        let mut client = route.client();
        let mut open = client.open_item(item, SHARE)?;
        ensure!(
            address.link.matches(open.pin()),
            "exact revision unavailable"
        );
        let mut raw = vec![];
        open.copy(&(), &mut raw)?;
        let doc = decrypt(open.pin(), &raw, &self.key)?;
        ensure!(
            doc.community.is_none()
                && doc.readers.contains(&reader.id())
                && doc.transferable == self.bearer.is_some(),
            "not an authorized reader"
        );
        ensure!(doc.through >= now()?, "share expired");
        doc.validate(network)?;
        Ok((open.pin().clone(), doc))
    }
}

#[derive(Serialize, Deserialize)]
pub struct Pending {
    pub(super) record: Signed<Record>,
    #[serde(default)]
    community_assignment: Option<u64>,
    provider: Credential,
    revoke: Vec<Signed<Revoke>>,
    grant: Vec<Signed<Grant>>,
    bearer: Option<Vec<u8>>,
}
impl Account {
    pub fn shares(&self, secret: &Secret) -> Result<Vec<Published>> {
        self.snapshot(self.collection(SHARES))?
            .into_iter()
            .map(|stored| {
                let pin = exact(&stored)?;
                ensure!(pin.schema == SHARE, "unknown publication format");
                let bytes = stored
                    .record
                    .body
                    .content
                    .inline()
                    .context("expected inline share")?;
                let admin: Administration = serde_json::from_slice(&aead::open(
                    &secret.0,
                    &context(&pin)?,
                    split(bytes)?.0,
                )?)?;
                let doc = decrypt(&pin, bytes, &admin.key)?;
                doc.validate(&self.network)?;
                if let Some(policy) = &doc.community {
                    Issue {
                        pin: pin.clone(),
                        policy: policy.clone(),
                    }
                    .verify(&stored, &Key(admin.key))?;
                }
                ensure!(
                    doc.readers
                        .iter()
                        .copied()
                        .eq(admin.grants.iter().map(|(g, _)| g.reader))
                        && doc.transferable == admin.bearer.is_some(),
                    "inconsistent audience"
                );
                Ok(Published { pin, doc, admin })
            })
            .collect()
    }
    fn provider(&self, c: Collection) -> Result<Credential> {
        Ok(self
            .network
            .open_collection(&self.signer, c)?
            .resolution()
            .body
            .assignment
            .as_ref()
            .context("missing assignment")?
            .locator
            .ids)
    }
    pub fn check_provider(&self, p: &Published) -> Result<()> {
        let current = self.provider(p.pin.item.collection)?;
        ensure!(
            p.admin
                .grants
                .iter()
                .all(|(reader, _)| reader.provider == current),
            "IDS changed, rotate the share key and approve readers here first"
        );
        Ok(())
    }
    pub fn publish(
        &self,
        secret: &Secret,
        prior: Option<&Published>,
        mut doc: Option<Description>,
        change_access: bool,
    ) -> Result<Pending> {
        let c = self.collection(SHARES);
        let provider = self.provider(c)?;
        let community_assignment = match doc.as_ref().and_then(|d| d.community.as_ref()) {
            Some(policy) => {
                ensure!(provider == policy.provider, "community provider changed");
                Some(policy.assignment)
            }
            None => None,
        };
        let change_access = change_access || doc.as_ref().is_some_and(|d| d.community.is_some());
        let item = prior.map_or(c.item(address()?), |p| p.pin.item);
        let revision = prior.map_or(1, |p| p.pin.revision + 1);
        if let Some(p) = prior {
            let current = self
                .network
                .open_collection(&self.signer, c)?
                .client()
                .read(item, SHARE)?;
            ensure!(
                exact(&current)? == p.pin,
                "competing edit, refresh before changing this share"
            );
        }
        let mut revoke = vec![];
        let mut grant = vec![];
        let mut bearer = None;
        if let Some(old) = prior
            && (change_access || doc.is_none())
        {
            for (reader, issue) in &old.admin.grants {
                // Reader grants never move with an IDS collection.
                if reader.provider == provider {
                    revoke.push(
                        self.signer
                            .persona()?
                            .withdraw_reader(reader.clone(), issue.clone())?,
                    );
                }
            }
        }
        let content = if let Some(doc) = doc.as_mut() {
            let admin = if let Some(p) = prior.filter(|_| !change_access) {
                self.check_provider(p)?;
                ensure!(
                    p.doc.readers == doc.readers
                        && p.doc.through == doc.through
                        && p.doc.transferable == doc.transferable,
                    "unexpected audience change"
                );
                p.admin.clone()
            } else {
                if doc.transferable {
                    let guest = Wallet::new()?;
                    doc.readers = vec![guest.id()];
                    bearer = Some(serde_json::to_vec(&guest)?);
                }
                let mut grants = vec![];
                ensure!(doc.through >= now()?, "deadline passed");
                for &reader in &doc.readers {
                    if !doc.transferable {
                        self.network.resolve(reader)?;
                    }
                    let details = Reader {
                        network: self.network.issuer,
                        collection: c,
                        access: ReaderAccess::Item(item.key),
                        provider,
                        reader,
                        through: doc.through,
                        issuance: Id::new()?,
                    };
                    let signed = self.signer.persona()?.grant_reader(details.clone())?;
                    grant.push(signed.clone());
                    grants.push((details, signed));
                }
                Administration {
                    key: crypto::random()?,
                    grants,
                    bearer: bearer.clone(),
                }
            };
            doc.validate(&self.network)?;
            let ad = serde_json::to_vec(&(SHARE, item, revision))?;
            let header = aead::seal(&secret.0, &ad, &serde_json::to_vec(&admin)?)?;
            let mut bytes = (header.len() as u32).to_be_bytes().to_vec();
            bytes.extend(header);
            bytes.extend(aead::seal(&admin.key, &ad, &serde_json::to_vec(&doc)?)?);
            if let Some(policy) = &doc.community {
                bytes = community::envelope(policy, &admin.key, &bytes)?;
            }
            ensure!(
                bytes.len() <= MAX_VALUE_BYTES,
                "encoded share exceeds 32 KiB, select fewer members or readers"
            );
            Content::Value(bytes)
        } else {
            Content::Removed
        };
        let record = self.signer.sign(Record {
            item,
            schema: SHARE.into(),
            revision,
            content,
        })?;
        Ok(Pending {
            record,
            community_assignment,
            provider,
            revoke,
            grant,
            bearer,
        })
    }
    pub fn dispatch(&self, space: &Space, job: &Pending) -> Result<Exact> {
        let c = self.collection(SHARES);
        let body = &job.record.body;
        ensure!(body.item.collection == c, "wrong publication owner");
        let mut route = self
            .network
            .open_collection_at(&self.signer, c, Some(job.provider))?;
        let revision = route.revision();
        ensure!(
            job.community_assignment
                .is_none_or(|approved| approved == revision),
            "community assignment changed, review the publication again"
        );
        let mut client = route.client();
        if let Some(bytes) = &job.bearer {
            let guest = Wallet::from_json(bytes)?;
            local_operator::apply(
                &self.network,
                Request::EnrollService(guest.sign(Registration {
                    network: self.network.issuer.id,
                    recovery: self.network.issuer,
                })?),
            )?;
        }
        for r in &job.revoke {
            client.withdraw(c, r.clone())?;
        }
        let pin = client.submit(revision, job.record.clone())?;
        for signed in &job.grant {
            ensure!(
                signed.body.network == self.network.issuer,
                "wrong reader network"
            );
            let reader = signed.body.subject.identity()?;
            let reference = signed.reference()?;
            for service in [self.network.issuer.id, job.provider.id]
                .into_iter()
                // The desk reads the encrypted description at the IDS.
                // Each reader arranges their own Archive access.
                .chain(
                    self.suppliers
                        .iter()
                        .copied()
                        .filter(|_| job.community_assignment.is_none()),
                )
            {
                let operation = Id::for_obligation(crypto::Address::of(
                    format!("files/admit/1/{reference}/{service}").as_bytes(),
                ));
                local_operator::permit(&self.network, operation, reader, service, true)?;
            }
            local_operator::apply(
                &self.network,
                Request::Lookup {
                    operation: Id::for_obligation(reference),
                    collection: c,
                    reader,
                    allowed: true,
                },
            )?;
            let receipt = client.grant(Target::Item(body.item), signed.clone())?;
            #[cfg(feature = "test-interrupt")]
            if std::env::var_os("TN_INTERRUPT_GRANT").is_some() {
                report!("Grant accepted {receipt}");
                std::process::exit(86);
            }
            space.save(&format!("grant/{receipt}"), signed)?;
        }
        let mut history: Vec<Exact> = space.load("history")?.unwrap_or_default();
        if !history.contains(&pin) {
            history.push(pin.clone());
            space.save("history", &history)?;
        }
        space.remove("publication")?;
        Ok(pin)
    }
}
