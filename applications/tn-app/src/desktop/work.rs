//! Private work and accepted IDS resources have separate lifetimes. No token
//! table, approval or live agent connection is part of a saved draft.
use super::{
    Context,
    library::{Operation, Revision},
    policy::{Pin, Principal},
};
use crate::storage::{Installation, Space};
use anyhow::{Context as _, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, os::unix::fs::MetadataExt, path::Path, sync::Arc};
use trust_network::{
    Address, Authority, Credential, Id, Signed, Signer,
    agent::{Agent, Persona},
    direct,
    resources::{Collection, Content, Exact, MAX_PAGE, Query, Record},
};

const NOTE: &str = "personal/note/1";
const JOURNAL: &str = "desktop/requests-v1";

pub struct Work {
    pub(super) store: Installation,
    pub place: String,
    pub subject: String,
    pub notes: Option<Notes>,
    pub files: Option<super::files::Settings>,
}

pub struct Notes {
    network: Authority,
    signer: Arc<Persona>,
    space: Space,
    state: Journal,
}

#[derive(Default, Serialize, Deserialize)]
struct Journal {
    items: Vec<Exact>,
    pending: Option<Submission>,
    conflicts: Vec<Submission>,
}

#[derive(Serialize, Deserialize)]
struct Submission {
    package: Pin,
    network: Credential,
    destination: Credential,
    assignment: u64,
    expected: u64,
    record: Signed<Record>,
    exact: Exact,
}

impl Work {
    pub fn open(
        profile: &Path,
        home: &Path,
        network: Option<&str>,
        different: bool,
        options: super::files::Options,
    ) -> Result<Self> {
        let store = Installation::open(&profile.join("work"))?;
        let Some(name) = network else {
            ensure!(
                !different
                    && !options.offline
                    && options.guest.is_none()
                    && options.suppliers.is_empty()
                    && options.quota.is_none(),
                "select a network before accessing a library"
            );
            return Ok(Self {
                store,
                place: "This device".into(),
                subject: "Local".into(),
                notes: None,
                files: None,
            });
        };
        ensure!(
            (1..=80).contains(&name.len())
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)),
            "invalid network name"
        );
        #[derive(Deserialize)]
        struct AttachedNetwork {
            #[serde(flatten)]
            pin: Authority,
            direct: Option<direct::Attached>,
        }
        let attached: AttachedNetwork =
            serde_json::from_slice(&fs::read(home.join("networks").join(name))?)?;
        let conflict = home
            .join("pin-conflicts")
            .join(attached.pin.issuer.id.to_string());
        ensure!(
            !conflict.try_exists()?,
            "network suspended pending verification"
        );
        let network = if !options.offline
            && let Some(endpoint) = attached.direct
        {
            let path = home.join("links").join(name);
            let metadata = path.symlink_metadata()?;
            ensure!(
                metadata.is_file() && metadata.mode() & 0o077 == 0,
                "expected private reader link"
            );
            let link: direct::Installation = serde_json::from_slice(&fs::read(path)?)?;
            link.connect(&attached.pin, &endpoint)?
        } else {
            attached.pin
        };
        let socket = std::env::var_os("TN_AGENT_SOCKET")
            .map(Into::into)
            .unwrap_or_else(|| home.join("agent.sock"));
        let signer = if options.guest.is_none() {
            Some(Arc::new(Agent::new(socket).persona(
                (!options.offline).then_some(&network),
                different,
            )?))
        } else {
            ensure!(!different, "a visitor has no local persona");
            None
        };
        let subject = signer
            .as_ref()
            .map(|p| p.id().to_string())
            .unwrap_or_else(|| "Visitor".into());
        let files = Some(super::files::Settings {
            home: fs::canonicalize(home)?,
            network: network.clone(),
            options,
            signer: signer.clone(),
            pins: Vec::new(),
        });
        let Some(signer) = signer.filter(|_| !files.as_ref().unwrap().options.offline) else {
            return Ok(Self {
                store,
                place: name.into(),
                subject,
                notes: None,
                files,
            });
        };
        let space = store.scope(network.issuer, signer.id(), JOURNAL)?;
        let state = space.load("notes")?.unwrap_or_default();
        Ok(Self {
            store,
            place: name.to_owned(),
            subject,
            files,
            notes: Some(Notes {
                network,
                signer,
                space,
                state,
            }),
        })
    }
    fn drafts(&self, pin: &Pin) -> Result<Space> {
        let domain = format!("desktop/guest/{}", Address::of(&serde_json::to_vec(pin)?));
        match &self.files {
            None => self.store.local_scope(&domain),
            Some(config) => self.store.scope(
                config.network.issuer,
                config.signer.as_ref().context("no visitor drafts")?.id(),
                &domain,
            ),
        }
    }
    fn draft_name(&self, input: Option<&Revision>) -> Result<String> {
        if let Some(input) = input {
            if input.schema == super::files::SCHEMA {
                let file = self
                    .files
                    .as_ref()
                    .and_then(|config| config.resolve(input))
                    .context("unknown file")?;
                return Ok(format!("view/{}", file.digest));
            }
            let target = self
                .notes
                .as_ref()
                .context("unavailable input")?
                .target(input)?;
            return Ok(format!("edit/{}", target.digest));
        }
        Ok("new".into())
    }
    pub fn load(&self, pin: &Pin, input: Option<&Revision>) -> Result<Vec<u8>> {
        if self.files.as_ref().is_some_and(|f| f.signer.is_none()) {
            return Ok(vec![]);
        }
        Ok(self
            .drafts(pin)?
            .load(&self.draft_name(input)?)?
            .unwrap_or_default())
    }
    pub fn save(&self, pin: &Pin, input: Option<&Revision>, state: &[u8]) -> Result<()> {
        if self.files.as_ref().is_some_and(|f| f.signer.is_none()) {
            return Ok(());
        }
        self.drafts(pin)?.save(&self.draft_name(input)?, &state)
    }
}

impl Notes {
    pub fn principal(&self) -> Principal {
        Principal {
            network: *Address::of(&serde_json::to_vec(&self.network.issuer).unwrap()).as_bytes(),
            subject: serde_json::from_value(serde_json::json!(self.signer.id())).unwrap(),
        }
    }
    fn collection(&self) -> Collection {
        Collection::named(self.signer.id(), "notes")
    }
    pub(super) fn target(&self, revision: &Revision) -> Result<&Exact> {
        let pin = self
            .state
            .items
            .get(revision.id.checked_sub(1).context("invalid item")? as usize)
            .context("unknown item")?;
        ensure!(
            pin.revision == revision.version
                && pin.item.collection == self.collection()
                && pin.schema == NOTE
                && revision.schema == "text/plain",
            "mismatched revision"
        );
        Ok(pin)
    }
    fn remember(&mut self, pin: Exact) -> Revision {
        let version = pin.revision;
        let index = if let Some(i) = self.state.items.iter().position(|r| r == &pin) {
            i
        } else {
            self.state.items.push(pin);
            self.state.items.len() - 1
        };
        Revision {
            owner: Context::default(),
            id: (index + 1) as u64,
            version,
            schema: "text/plain".into(),
        }
    }
    pub fn list(&mut self) -> Result<Vec<Revision>> {
        let collection = self.collection();
        let mut pins = Vec::new();
        {
            let mut route = self
                .network
                .open_collection(self.signer.as_ref(), collection)?;
            let mut client = route.client();
            let mut after = None;
            while pins.len() < 32 {
                let page = client.list(Query {
                    collection,
                    schema: Some(NOTE.into()),
                    after,
                    linked_to: None,
                    limit: MAX_PAGE.min(32 - pins.len()),
                })?;
                for stored in page.records {
                    let r = stored.record;
                    let pin = Record::verify(&r, r.issuer, r.body.item, NOTE)?;
                    ensure!(pin.item.collection == collection, "wrong collection");
                    pins.push(pin);
                }
                after = page.next;
                if after.is_none() {
                    break;
                }
            }
        }
        let available = pins.into_iter().map(|pin| self.remember(pin)).collect();
        self.space.save("notes", &self.state)?;
        Ok(available)
    }
    pub fn contains(&self, revision: &Revision) -> bool {
        self.target(revision).is_ok()
    }
    pub fn read(&self, revision: &Revision) -> Result<String> {
        let pin = self.target(revision)?;
        let stored = self
            .network
            .open_collection(self.signer.as_ref(), self.collection())?
            .client()
            .read(pin.item, NOTE)?;
        pin.verify(&stored.record, stored.record.issuer)?;
        let Content::Value(data) = stored.record.body.content else {
            anyhow::bail!("not an inline note")
        };
        ensure!(data.len() <= 4000, "note too long");
        Ok(String::from_utf8(data)?)
    }
    pub fn conflicts(&self) -> Vec<String> {
        let mut rows = Vec::new();
        for op in self.state.conflicts.iter().rev() {
            rows.push(op.package.label());
            rows.push(format!(
                "notes/{} r{}",
                op.record.body.item.key, op.exact.revision
            ));
            if let Content::Value(bytes) = &op.record.body.content {
                let text = String::from_utf8_lossy(bytes).escape_default().to_string();
                rows.extend(
                    text.as_bytes()
                        .chunks(48)
                        .map(|s| String::from_utf8_lossy(s).into_owned()),
                );
            }
        }
        rows
    }
    pub fn pending(&self) -> bool {
        self.state.pending.is_some()
    }
    pub fn write(&mut self, op: &Operation, value: &str) -> Result<Revision> {
        ensure!(!self.pending(), "reconcile the pending write first");
        let previous = &op.resource;
        let collection = self.collection();
        let item = if previous.id == 0 {
            ensure!(previous.version == 0, "new revision expected");
            collection.item(Address::of(&serde_json::to_vec(&Id::new()?)?))
        } else {
            self.target(previous)?.item
        };
        let body = Record {
            item,
            schema: NOTE.into(),
            revision: previous.version.checked_add(1).context("revision limit")?,
            content: Content::Value(value.as_bytes().to_vec()),
        };
        let mut route = self
            .network
            .open_collection(self.signer.as_ref(), collection)?;
        let assignment = route.revision();
        let destination = route
            .resolution()
            .body
            .assignment
            .as_ref()
            .context("missing assignment")?
            .locator
            .ids;
        let mut client = route.client();
        client
            .describe(collection)?
            .context("missing notes collection")?
            .check_record(&body)?;
        if previous.id != 0 {
            let current = client.read(item, NOTE)?.record;
            self.target(previous)?.verify(&current, current.issuer)?;
        }
        let record = self.signer.sign(body)?;
        let exact = Record::verify(&record, self.signer.credential(), item, NOTE)?;
        self.state.pending = Some(Submission {
            package: op.package.clone(),
            network: self.network.issuer,
            destination,
            assignment,
            expected: previous.version,
            record: record.clone(),
            exact: exact.clone(),
        });
        self.space.save("notes", &self.state)?;
        let accepted = client.submit(assignment, record)?;
        ensure!(accepted == exact, "unrelated acceptance");
        #[cfg(feature = "test-interrupt")]
        if std::env::var_os("TN_INTERRUPT_AFTER_COMMIT").is_some() {
            std::process::exit(86);
        }
        drop(client);
        drop(route);
        self.confirm(accepted)
    }
    fn confirm(&mut self, accepted: Exact) -> Result<Revision> {
        let revision = self.remember(accepted);
        let pending = self.state.pending.take();
        if let Err(e) = self.space.save("notes", &self.state) {
            self.state.pending = pending;
            return Err(e);
        }
        Ok(revision)
    }
    pub fn recover(&mut self) -> Result<Option<Revision>> {
        let op = self.state.pending.as_ref().context("no pending write")?;
        ensure!(
            op.network == self.network.issuer
                && op.exact.item.collection == self.collection()
                && op.expected + 1 == op.exact.revision,
            "mismatched pending operation"
        );
        op.exact.verify(&op.record, op.record.issuer)?;
        let stored = self
            .network
            .open_collection(self.signer.as_ref(), self.collection())?
            .client()
            .inspect(op.exact.item, None)?;
        if stored.record == op.record {
            let pin = op.exact.clone();
            return Ok(Some(self.confirm(pin)?));
        }
        ensure!(
            stored.record.body.revision >= op.exact.revision,
            "write not confirmed"
        );
        // Never replay over a competing or later revision. Keep the original
        // signed proposal so the participant can recover the work separately.
        self.state
            .conflicts
            .push(self.state.pending.take().unwrap());
        if let Err(error) = self.space.save("notes", &self.state) {
            self.state.pending = self.state.conflicts.pop();
            return Err(error);
        }
        Ok(None)
    }
}
