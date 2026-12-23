//! A private library is an IDS client. Neither this adapter nor the player
//! needs a Files release, a share index or a publisher's filesystem.
use crate::storage::{Space, cache::Local};
use anyhow::{Context, Result, ensure};
use crypto::aead;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use trust_network::{
    Address, Authority, Id, Signed, Signer,
    agent::private::{Access, Domain, Output},
    archive, cas,
    data::Blocks,
    local_operator,
    resolution::Placement,
    resources::{private, *},
};

fn traffic(network: &Authority, pool: &archive::Pool<'_>) {
    let trace = network.trace();
    if trace.enabled() {
        trace.cache_hits(pool.hits());
        for (supplier, bytes) in pool.traffic() {
            trace.delivery(supplier, bytes);
        }
    }
}

pub const LIBRARY: &str = "personal/library/1";
pub const SHARES: &str = "personal/shares/1";
pub const SHARE: &str = "personal/share/1";
const KEYS: &str = "personal/library-keys/1";
const KEY: &str = "personal/library-key/1";
const ENTRY: &str = "personal/file-entry/1";
const TYPES: &[(&str, &str)] = &[
    ("personal/sealed-webm/1", "video/webm"),
    ("personal/sealed-pdf/1", "application/pdf"),
    ("personal/sealed-text/1", "text/plain"),
    ("personal/sealed-file/1", "application/octet-stream"),
];
pub fn format(name: &str) -> (&'static str, &'static str) {
    TYPES[match name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "webm" => 0,
        "pdf" => 1,
        "txt" | "md" => 2,
        _ => 3,
    }]
}
pub fn exact(stored: &Stored) -> Result<Exact> {
    let r = &stored.record.body;
    Record::verify(
        &stored.record,
        stored.resolution.body.credential,
        r.item,
        &r.schema,
    )
}
pub fn address() -> Result<Address> {
    Ok(Address::from_bytes(crypto::random()?))
}

pub struct Account {
    pub network: Authority,
    pub signer: super::FileSigner,
    pub suppliers: Vec<Id>,
}
pub struct Secret(pub [u8; 32]);
impl Drop for Secret {
    fn drop(&mut self) {
        crypto::wipe(&mut self.0);
    }
}
impl Account {
    pub fn collection(&self, name: &str) -> Collection {
        Collection::named(self.signer.id(), name)
    }
    pub fn domain(&self) -> Domain {
        Domain {
            issuer: self.network.issuer,
            collection: self.collection(KEYS),
        }
    }
    fn unlock(&self, stored: Stored) -> Result<Secret> {
        ensure!(
            stored.record.body.item == self.collection(KEYS).item(Address::of(KEY.as_bytes())),
            "different key address"
        );
        let Output::Opened(bytes) = self.signer.persona()?.private(
            self.domain(),
            Access::Read {
                stored: Box::new(stored),
                schema: KEY.into(),
            },
        )?
        else {
            anyhow::bail!("expected library key")
        };
        Ok(Secret(
            bytes.try_into().ok().context("invalid library key")?,
        ))
    }
    pub fn offline(&self, space: &Space) -> Result<Secret> {
        self.unlock(
            space
                .load("key-record")?
                .context("no offline key authorization")?,
        )
    }
    /// This call only runs under an explicit initialization decision.
    pub fn initialize(&self) -> Result<()> {
        let mut known = BTreeSet::new();
        let mut after = None;
        loop {
            let page = self.network.assignments(&self.signer, after)?.body;
            for entry in page.entries {
                if [KEYS, LIBRARY, SHARES]
                    .iter()
                    .any(|s| self.collection(s).collection == entry.id())
                {
                    ensure!(
                        matches!(entry, Placement::Assigned(_)),
                        "unresolved library assignment"
                    );
                    known.insert(entry.id());
                }
            }
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        let mut schemas = vec![ENTRY];
        schemas.extend(TYPES.iter().map(|(s, _)| *s));
        for (name, types) in [
            (KEYS, vec![private::SCHEMA]),
            (LIBRARY, schemas),
            (SHARES, vec![SHARE]),
        ] {
            let collection = self.collection(name);
            if !known.contains(&collection.collection) {
                local_operator::assign(&self.network, &self.signer, collection)?;
            }
            self.network
                .open_collection(&self.signer, collection)?
                .client()
                .define(Definition {
                    collection,
                    schemas: types.into_iter().map(str::to_owned).collect(),
                    metadata: Metadata {
                        name: name.into(),
                        ..Default::default()
                    },
                })?;
        }
        let keys = self.collection(KEYS);
        if self.snapshot(keys)?.is_empty() {
            self.signer
                .persona()?
                .private(self.domain(), Access::Initialize)?;
            let key = Secret(crypto::random()?);
            let Output::Prepared(record) = self.signer.persona()?.private(
                self.domain(),
                Access::Seal {
                    key: Address::of(KEY.as_bytes()),
                    expected: 0,
                    schema: KEY.into(),
                    value: key.0.to_vec(),
                },
            )?
            else {
                anyhow::bail!("expected protected key")
            };
            self.submit(&self.signer.sign(*record)?)?;
        }
        println!("Library key collection for recovery · {}", keys.collection);
        Ok(())
    }
    fn key_record(&self) -> Result<Stored> {
        let c = self.collection(KEYS);
        let stored = self
            .network
            .open_collection(&self.signer, c)?
            .client()
            .read(c.item(Address::of(KEY.as_bytes())), private::SCHEMA)?;
        Ok(stored)
    }
    pub fn current_key(&self, space: &Space) -> Result<Secret> {
        let stored = self.key_record()?;
        let secret = self.unlock(stored.clone())?;
        space.save("key-record", &stored)?;
        Ok(secret)
    }
    pub fn snapshot(&self, c: Collection) -> Result<Vec<Stored>> {
        let mut route = self.network.open_collection(&self.signer, c)?;
        let mut client = route.client();
        let target = Target::Collection(c);
        let first = client.snapshot(target)?;
        let mut cursor = first.cursor;
        let mut page = first.page.context("collection is not readable")?;
        let mut result = std::collections::BTreeMap::new();
        loop {
            for r in page.records {
                result.insert(r.record.body.item.key, r);
            }
            let Some(after) = page.next else { break };
            page = client.continue_snapshot(target, cursor, after)?;
        }
        // Drain changes that happened during pagination. Never mix a partial
        // result into a previously verified snapshot.
        for _ in 0..=transfer::MAX_REVISIONS {
            let batch = client.poll(target, cursor)?;
            if batch.notices.is_empty() {
                return Ok(result.into_values().collect());
            }
            for n in batch.notices {
                if n.change == Change::Removed {
                    result.remove(&n.item.key);
                } else {
                    result.insert(n.item.key, client.inspect(n.item, None)?);
                }
            }
            cursor = batch.cursor;
        }
        anyhow::bail!("collection changing too quickly, refresh")
    }
    /// Discard a queued decision only with verified evidence that its slot
    /// belongs to another revision. Unreachable providers leave work pending.
    pub fn competing(&self, record: &Signed<Record>) -> Result<Option<Exact>> {
        let body = &record.body;
        let current = self
            .network
            .open_collection(&self.signer, body.item.collection)?
            .client()
            .inspect(body.item, None)?;
        let pin = exact(&current)?;
        Ok((pin.revision >= body.revision && current.record != *record).then_some(pin))
    }
    pub fn submit(&self, record: &Signed<Record>) -> Result<Exact> {
        let mut route = self
            .network
            .open_collection(&self.signer, record.body.item.collection)?;
        let revision = route.revision();
        route.client().submit(revision, record.clone())
    }
    pub fn library(&self, secret: &Secret) -> Result<Vec<Personal>> {
        let mut items = vec![];
        for stored in self.snapshot(self.collection(LIBRARY))? {
            let body = &stored.record.body;
            if body.schema != ENTRY {
                continue;
            }
            items.push(self.personal(secret, &stored)?);
        }
        Ok(items)
    }

    pub fn copy_selected(&self, pin: &Exact, cache: &Local) -> Result<(String, Vec<u8>)> {
        let secret = self.unlock(self.key_record()?)?;
        let entry = self.selected(&secret, pin)?.entry;
        ensure!(
            entry.stream.author.body.item == entry.data.item
                && entry.stream.author.reference()? == entry.data.digest,
            "different source record"
        );
        let sealed = self.read_private(&entry, cache)?;
        let bytes = entry.stream.open(&sealed)?;
        Ok((entry.name, bytes))
    }
    pub fn selected(&self, secret: &Secret, pin: &Exact) -> Result<Personal> {
        ensure!(
            pin.item.collection == self.collection(LIBRARY) && pin.schema == ENTRY,
            "wrong file collection"
        );
        let stored = self
            .network
            .open_collection(&self.signer, pin.item.collection)?
            .client()
            .read(pin.item, ENTRY)?;
        ensure!(exact(&stored)? == *pin, "selected file has changed");
        self.personal(secret, &stored)
    }

    fn personal(&self, secret: &Secret, stored: &Stored) -> Result<Personal> {
        let body = &stored.record.body;
        let pin = exact(stored)?;
        let ad = serde_json::to_vec(&(pin.item, pin.revision, ENTRY))?;
        let entry: Entry = serde_json::from_slice(&aead::open(
            &secret.0,
            &ad,
            body.content.inline().context("invalid private entry")?,
        )?)?;
        entry.verify(&self.network)?;
        ensure!(
            entry.data.item.collection == pin.item.collection,
            "entry outside private library"
        );
        Ok(Personal { pin, entry })
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Stream {
    // The original owner's statement binds format, exact sealed length and
    // hash. The 40-byte overhead is fixed by XChaCha20-Poly1305.
    pub author: Signed<Record>,
    pub key: [u8; 32],
    pub root: Option<cas::Share>,
}
impl Drop for Stream {
    fn drop(&mut self) {
        crypto::wipe(&mut self.key);
    }
}
impl Stream {
    pub fn payload(&self) -> Result<Payload> {
        let Content::Data(p) = self.author.body.content else {
            anyhow::bail!("missing stream commitment")
        };
        ensure!(
            (40..=128 * 1024 * 1024 + 40).contains(&p.length),
            "unsupported file size"
        );
        Ok(p)
    }
    pub fn length(&self) -> u64 {
        self.payload().map_or(0, |p| p.length - 40)
    }
    pub fn mime(&self) -> &'static str {
        TYPES
            .iter()
            .find(|(name, _)| *name == self.author.body.schema)
            .map_or("unknown", |(_, m)| *m)
    }
    pub fn verify(&self, network: &Authority) -> Result<()> {
        let body = &self.author.body;
        let author = network.resolve(self.author.issuer.id)?.credential;
        Record::verify(&self.author, author, body.item, &body.schema)?;
        self.payload()?;
        ensure!(self.mime() != "unknown", "unsupported file schema");
        Ok(())
    }
    pub fn open(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        ensure!(
            Payload::of(bytes) == self.payload()?,
            "different stream payload"
        );
        aead::open(&self.key, self.author.body.schema.as_bytes(), bytes)
    }
    pub fn retrieve(
        &self,
        network: &Authority,
        buyer: &(impl Signer + Sync),
        suppliers: &[Id],
        cache: &Local,
    ) -> Result<Vec<u8>> {
        let root = self.root.clone().context("no retained stream")?;
        let source = *suppliers.first().context("select an Archive supplier")?;
        let pool = archive::Pool::connect(network, buyer, source, suppliers, cache)?;
        let mut bytes = vec![];
        let length = self.payload()?.length;
        let result = cas::read_child_batched(
            &cas::Child {
                share: root,
                logical_bytes: length,
            },
            0..length,
            |h| pool.fetch(source, h),
            |hs| pool.prepare(source, hs),
            &mut bytes,
        );
        traffic(network, &pool);
        result?;
        ensure!(
            Payload::of(&bytes) == self.payload()?,
            "incorrect stream digest"
        );
        Ok(bytes)
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub id: Id,
    pub name: String,
    pub data: Exact,
    pub stream: Stream,
}
impl Entry {
    pub fn verify(&self, network: &Authority) -> Result<()> {
        ensure!(
            safe_name(&self.name) && self.data.schema == self.stream.author.body.schema,
            "invalid stream description"
        );
        self.stream.verify(network)
    }
}
pub fn safe_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 180
        && !value.chars().any(|c| {
            c.is_control()
                || ('\u{202a}'..='\u{202e}').contains(&c)
                || ('\u{2066}'..='\u{2069}').contains(&c)
        })
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Personal {
    pub pin: Exact,
    pub entry: Entry,
}

impl Account {
    pub fn read_private(&self, entry: &Entry, cache: &Local) -> Result<Vec<u8>> {
        let pin = &entry.data;
        let mut route = self
            .network
            .open_collection(&self.signer, pin.item.collection)?;
        let mut client = route.client();
        let mut reader = client.open_item(pin.item, &pin.schema)?;
        ensure!(
            reader.pin() == pin && reader.payload() == entry.stream.payload()?,
            "private file revision changed"
        );
        let mut bytes = vec![];
        match reader.data() {
            Data::ByteStream => reader.copy(&(), &mut bytes)?,
            Data::ArchiveLink { service, .. } => {
                ensure!(
                    self.suppliers.contains(service),
                    "delivery requires supplier approval for {service}"
                );
                let pool = archive::Pool::connect(
                    &self.network,
                    &self.signer,
                    *service,
                    &self.suppliers,
                    cache,
                )?;
                let result = reader.copy(&pool, &mut bytes);
                traffic(&self.network, &pool);
                result?;
            }
        }
        Ok(bytes)
    }
}

#[derive(Serialize, Deserialize)]
pub struct Write {
    pub record: Option<Signed<Record>>,
    pub fingerprint: Payload,
    pub entry: Entry,
    pub index: Item,
    pub revision: u64,
    pub staged: Option<Id>,
    pub description: Option<Signed<Record>>,
}
impl Account {
    pub fn prepare(
        &self,
        space: &mut Space,
        name: String,
        bytes: &[u8],
        reuse: Option<Stream>,
        edit: Option<&Personal>,
    ) -> Result<Write> {
        ensure!(safe_name(&name), "unsafe display name");
        let collection = self.collection(LIBRARY);
        let (schema, _) = format(&name);
        let key = crypto::random()?;
        let fingerprint = if let Some(stream) = &reuse {
            let mut plain = stream.open(bytes)?;
            let fp = Payload::of(&plain);
            crypto::wipe(&mut plain);
            fp
        } else {
            Payload::of(bytes)
        };
        let (sealed, kind) = if let Some(stream) = &reuse {
            (bytes.to_vec(), stream.author.body.schema.clone())
        } else {
            (aead::seal(&key, schema.as_bytes(), bytes)?, schema.into())
        };
        let item = collection.item(address()?);
        let record = self.signer.sign(Record {
            item,
            schema: kind,
            revision: 1,
            content: Content::Data(Payload::of(&sealed)),
        })?;
        let data = Record::verify(&record, self.signer.credential(), item, &record.body.schema)?;
        let entry = Entry {
            id: edit.map_or(Id::new()?, |e| e.entry.id),
            name,
            data,
            stream: reuse.unwrap_or_else(|| Stream {
                author: record.clone(),
                key,
                root: None,
            }),
        };
        let index = edit.map_or(collection.item(address()?), |e| e.pin.item);
        let revision = edit.map_or(1, |e| e.pin.revision + 1);
        Ok(Write {
            record: Some(record),
            fingerprint,
            entry,
            index,
            revision,
            staged: Some(space.draft(&sealed)?),
            description: None,
        })
    }
    pub fn upload(&self, space: &mut Space, job: &mut Write, secret: &Secret) -> Result<()> {
        if job.description.is_some() {
            return Ok(());
        }
        let mut route = self
            .network
            .open_collection(&self.signer, job.index.collection)?;
        let assignment = route.revision();
        let mut client = route.client();
        if let Some(record) = &job.record {
            // An interrupted acceptance may have succeeded before the queue
            // could advance. Avoid staging already accepted bytes again.
            if let Ok(accepted) = client.inspect(job.entry.data.item, None) {
                ensure!(
                    exact(&accepted)? == job.entry.data,
                    "conflicting stream already present"
                );
            } else {
                let handle = space.bind(job.staged.context("missing upload snapshot")?)?;
                let bytes = space.read(handle)?;
                ensure!(
                    client.submit_data(assignment, record.clone(), &bytes[..])? == job.entry.data,
                    "wrong file acceptance"
                );
            }
        }
        let reader = client.open_item(job.entry.data.item, &job.entry.data.schema)?;
        ensure!(
            *reader.pin() == job.entry.data && reader.payload() == job.entry.stream.payload()?,
            "data changed during submission"
        );
        if job.entry.stream.root.is_none()
            && let Data::ArchiveLink { root, .. } = reader.data()
        {
            job.entry.stream.root = Some(root.clone());
        }
        job.description = Some(self.describe(secret, &job.entry, job.index, job.revision)?);
        Ok(())
    }
    pub fn describe(
        &self,
        secret: &Secret,
        entry: &Entry,
        index: Item,
        revision: u64,
    ) -> Result<Signed<Record>> {
        let ad = serde_json::to_vec(&(index, revision, ENTRY))?;
        let sealed = aead::seal(&secret.0, &ad, &serde_json::to_vec(entry)?)?;
        ensure!(
            sealed.len() <= MAX_VALUE_BYTES,
            "private description too large"
        );
        self.signer.sign(Record {
            item: index,
            schema: ENTRY.into(),
            revision,
            content: Content::Value(sealed),
        })
    }
}
