use crate::{
    catalog::Session,
    local::{label, load},
    preferences,
};
use anyhow::{Context, Result, ensure};
use clap::Args;
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use trust_network::{
    Address,
    resources::{Collection, Content, Cursor, Definition, Item, MAX_PAGE, Query, Stored, Target},
};

#[derive(Args)]
pub struct Get {
    /// COLLECTION/KEY or OWNER/COLLECTION/KEY.
    pub address: String,
    #[arg(long)]
    pub schema: Option<String>,
    /// Permit disclosure to this Archive only at zero price.
    #[arg(long, requires = "export")]
    pub archive: Option<trust_network::Id>,
    /// Write the verified bytes to a new file.
    #[arg(long)]
    pub export: Option<PathBuf>,
}

#[derive(Args)]
pub struct Search {
    #[arg(long)]
    pub schema: String,
    /// Repeat to choose several explicit collections.
    #[arg(long = "in", conflicts_with = "group")]
    pub sources: Vec<String>,
    #[arg(long)]
    pub group: Option<String>,
    #[arg(long,conflicts_with_all=["group","sources"])]
    pub default: bool,
}

#[derive(Args)]
pub struct Watch {
    pub collection: String,
    #[arg(long, conflicts_with = "schema")]
    pub key: Option<Address>,
    #[arg(long)]
    pub schema: Option<String>,
    #[arg(long, requires = "schema")]
    pub linked_to: Option<String>,
    /// Resume from the last processed batch.
    #[arg(long)]
    pub cursor: Option<Address>,
    /// Return just the initial snapshot or one resumed poll.
    #[arg(long)]
    pub once: bool,
}

fn summary(stored: &Stored) -> Result<Value> {
    let record = &stored.record;
    let body = &record.body;
    let c = body.item.collection;
    Ok(
        json!({"owner":c.subject.to_string(),"collection":c.collection.to_string(),
        "key":body.item.key.to_string(),"schema":body.schema,"revision":body.revision,
        "digest":record.reference()?.to_string(),"accepted_by":stored.receipt.issuer.id.to_string(),
        "signer":Address::of(&record.issuer.key).to_string()}),
    )
}

/// A partial response stays provisional until its exact payload verifies.
fn export(file: &Path, write: impl FnOnce(&mut fs::File) -> Result<()>) -> Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let file = std::path::absolute(file)?;
    let dir = file.parent().context("missing destination directory")?;
    let temp = dir.join(format!(".{}", trust_network::Id::new()?));
    let mut out = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&temp)?;
    let result = (|| -> Result<()> {
        write(&mut out)?;
        out.sync_all()?;
        fs::hard_link(&temp, file.as_path())?;
        Ok(())
    })();
    fs::remove_file(temp)?;
    fs::File::open(dir)?.sync_all()?;
    result
}

impl Session {
    pub fn item(&self, address: &str) -> Result<Item> {
        let (name, key) = address
            .rsplit_once('/')
            .context("expected COLLECTION/KEY")?;
        Ok(self.collection(name)?.item(key.parse()?))
    }
    pub fn get(&self, args: Get, evidence: bool) -> Result<Value> {
        let stored = self.read(&args.address, args.schema.as_deref())?;
        let mut out = summary(&stored)?;
        if let Content::Document {
            definition: Some(pin),
            ..
        } = &stored.record.body.content
        {
            let doc = self
                .network
                .open_collection(&self.signer, stored.record.body.item.collection)?
                .client()
                .schema(&stored)?;
            out["definition"] = json!(pin.to_string());
            out["schema_document"] = json!(doc);
        }
        out["links"] = json!(self.links(&stored));
        if evidence {
            out["evidence"] = json!(stored);
        } else {
            match &stored.record.body.content {
                Content::Value(bytes)
                | Content::Document { value: bytes, .. }
                | Content::Linked { value: bytes, .. } => {
                    if let Some(file) = args.export {
                        export(&file, |output| Ok(output.write_all(bytes)?))?;
                    }
                    out["size"] = json!(bytes.len());
                    out["value"] = match serde_json::from_slice::<Value>(bytes) {
                        Ok(value) => value,
                        Err(_) => std::str::from_utf8(bytes)
                            .map(|s| json!(s))
                            .unwrap_or(Value::Null),
                    };
                }
                Content::Data(payload) | Content::MerkleV1 { payload, .. } => {
                    if let Some(root) = stored.record.body.content.manifest() {
                        out["merkle_v1"] = json!(root.to_string());
                    }
                    out["size"] = json!(payload.length);
                    out["value_digest"] = json!(payload.sha256.to_string());
                    if let Some(file) = args.export {
                        let r = &stored.record.body;
                        let mut route = self
                            .network
                            .open_collection(&self.signer, r.item.collection)?;
                        let mut client = route.client();
                        let mut reader = client.open_item(r.item, &r.schema)?;
                        ensure!(reader.metadata() == &stored, "item changed");
                        export(&file, |output| match reader.data() {
                            trust_network::resources::Data::ByteStream => reader.copy(&(), output),
                            trust_network::resources::Data::ArchiveLink { service, .. } => {
                                ensure!(
                                    args.archive == Some(*service),
                                    "approve zero-price delivery with --archive {service}"
                                );
                                let pool = trust_network::archive::Pool::connect(
                                    &self.network,
                                    &self.signer,
                                    *service,
                                    &[*service],
                                    &(),
                                )?;
                                reader.copy(&pool, output)
                            }
                        })?;
                    }
                }
                Content::Digest(hash) => {
                    ensure!(args.export.is_none(), "record contains only a digest");
                    out["value_digest"] = json!(hash.to_string());
                }
                Content::Removed => anyhow::bail!("removed item"),
            }
        }
        Ok(out)
    }

    pub fn list(&self, mut query: Query, all: bool) -> Result<Value> {
        let mut route = self
            .network
            .open_collection(&self.signer, query.collection)?;
        let mut records = Vec::new();
        let mut client = route.client();
        loop {
            let page = client.list(query.clone())?;
            for stored in &page.records {
                records.push(summary(stored)?);
            }
            query.after = page.next;
            if !all || page.next.is_none() {
                break;
            }
        }
        Ok(
            json!({"owner":query.collection.subject.to_string(),"collection":query.collection.collection.to_string(),
            "records":records,"next":query.after.map(|k|k.to_string())}),
        )
    }

    pub fn set_group(&self, name: &str, sources: &[String]) -> Result<Value> {
        let selected = self.select(sources)?;
        preferences::update(&self.dir, |prefs| {
            prefs.groups.insert(label(name)?.into(), selected);
            Ok(())
        })?;
        Ok(json!(name))
    }

    pub fn set_default(&self, name: &str, schema: &str) -> Result<Value> {
        let c = self.collection(name)?;
        let def = self
            .network
            .open_collection(&self.signer, c)?
            .client()
            .describe(c)?
            .context("expected defined collection")?;
        ensure!(
            def.schemas.iter().any(|s| s == schema),
            "schema outside collection"
        );
        preferences::update(&self.dir, |prefs| {
            prefs.collections.insert(schema.into(), c);
            Ok(())
        })?;
        Ok(json!(name))
    }

    fn select(&self, names: &[String]) -> Result<Vec<Collection>> {
        names.iter().map(|n| self.collection(n)).collect()
    }

    pub fn search(&self, args: Search, linked_to: Option<Item>) -> Result<Value> {
        let selected = if args.default {
            vec![
                *preferences::read(&self.dir)?
                    .collections
                    .get(&args.schema)
                    .context("missing collection default")?,
            ]
        } else if let Some(group) = args.group {
            preferences::read(&self.dir)?
                .groups
                .remove(label(&group)?)
                .context("unknown group")?
        } else if args.sources.is_empty() {
            let definitions: Vec<Definition> = load(&self.dir.join("catalog"))
                .context("run tn collections first or supply --in")?;
            definitions
                .into_iter()
                .filter(|d| d.schemas.contains(&args.schema))
                .map(|d| d.collection)
                .collect()
        } else {
            self.select(&args.sources)?
        };
        self.search_sources(selected, Some(args.schema), linked_to)
    }
    pub fn search_sources(
        &self,
        mut selected: Vec<Collection>,
        schema: Option<String>,
        linked_to: Option<Item>,
    ) -> Result<Value> {
        selected.sort();
        selected.dedup();
        let mut sources = Vec::new();
        let mut incomplete = false;
        for collection in selected {
            let query = Query {
                collection,
                schema: schema.clone(),
                linked_to,
                after: None,
                limit: MAX_PAGE,
            };
            match self.list(query, true) {
                Ok(page) => sources.push(page),
                Err(err) => {
                    incomplete = true;
                    sources.push(json!({"owner":collection.subject.to_string(),"collection":collection.collection.to_string(),"error":err.to_string()}));
                }
            }
        }
        Ok(json!({"incomplete":incomplete,"sources":sources}))
    }

    pub fn watch(&self, args: &Watch) -> Result<Value> {
        let linked_to = args
            .linked_to
            .as_deref()
            .map(|a| self.target_item(a))
            .transpose()?;
        let collection = self.collection(&args.collection)?;
        let target = match (&args.schema, args.key, linked_to) {
            (Some(s), _, Some(item)) => Target::links(collection, item, s),
            (Some(s), _, _) => Target::schema(collection, s),
            (_, Some(key), _) => Target::Item(collection.item(key)),
            _ => Target::Collection(collection),
        };
        let mut route = self.network.open_collection(&self.signer, collection)?;
        let mut client = route.client();
        if let Some(cursor) = args.cursor {
            let changes = client.poll(target, Cursor(cursor))?;
            let notices:Vec<_>=changes.notices.iter().map(|n|json!({
                "owner":n.item.collection.subject.to_string(),"collection":n.item.collection.collection.to_string(),
                "key":n.item.key.to_string(),"revision":n.revision,"change":n.change
            })).collect();
            return Ok(json!({"cursor":changes.cursor.0.to_string(),"notices":notices}));
        }
        let snapshot = client.snapshot(target)?;
        let mut records = Vec::new();
        let notice_only = snapshot.page.is_none();
        let mut next = snapshot.page;
        while let Some(page) = next {
            for stored in &page.records {
                records.push(summary(stored)?);
            }
            next = page
                .next
                .map(|after| client.continue_snapshot(target, snapshot.cursor, after))
                .transpose()?;
        }
        Ok(
            json!({"cursor":snapshot.cursor.0.to_string(),"records":records,"notice_only":notice_only}),
        )
    }
}
