use crate::{catalog::Session, local::load};
use anyhow::{Context, Result, ensure};
use clap::Args;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};
use trust_network::{
    Signed, Signer,
    resources::{Collection, Content, Definition, Metadata, Record, schema::Schema},
};

#[derive(Args)]
pub struct Define {
    /// Exact collection name used by the operator for the first assignment.
    name: String,
    #[arg(long, default_value = "")]
    description: String,
    /// A schema name with application-defined encoding.
    #[arg(long = "schema")]
    schemas: Vec<String>,
    /// A signed schema file. Repeat for multiple types.
    #[arg(long = "document")]
    documents: Vec<PathBuf>,
}

#[derive(Args)]
pub struct Put {
    pub address: String,
    pub file: PathBuf,
    /// Send the exact bytes as a stream. Use a schema without a document definition.
    #[arg(long, conflicts_with = "links")]
    pub stream: bool,
    #[arg(long)]
    pub schema: String,
    /// Current revision. Use zero for a new item.
    #[arg(long)]
    pub expected: u64,
    /// Repeat NAME=REFERENCE for each outgoing relationship.
    #[arg(long = "link")]
    pub links: Vec<String>,
}

impl Session {
    pub fn sign_schema(&self, file: &Path) -> Result<crate::Response> {
        let schema: Schema = load(file)?;
        schema.validate()?;
        crate::Response::signed(&self.signer.sign(schema)?)
    }
    pub fn define(&self, args: Define, assign: bool) -> Result<Value> {
        let collection = Collection::named(self.signer.id(), &args.name);
        let mut schemas = args.schemas;
        let mut documents = Vec::new();
        for file in args.documents {
            let doc: Signed<Schema> = load(&file)?;
            schemas.push(doc.body.name.clone());
            documents.push(doc);
        }
        let metadata = Metadata {
            name: args.name,
            description: args.description,
            documents,
        };
        let definition = Definition {
            collection,
            schemas,
            metadata,
        };
        definition.validate()?;
        if assign {
            trust_network::local_operator::assign(&self.network, &self.signer, collection)?;
        }
        self.network
            .open_collection(&self.signer, collection)?
            .client()
            .define(definition)?;
        Ok(json!({"collection":collection.collection.to_string()}))
    }
    pub fn schema(&self, name: &str, source: Option<String>) -> Result<Value> {
        let defs = if let Some(c) = source {
            let collection = self.collection(&c)?;
            vec![
                self.network
                    .open_collection(&self.signer, collection)?
                    .client()
                    .describe(collection)?
                    .context("no collection definition")?,
            ]
        } else {
            load::<Vec<Definition>>(&self.dir.join("catalog"))?
        };
        let mut found = None;
        for d in &defs {
            if let Some(doc) = d.document(name) {
                d.validate()?;
                ensure!(
                    found.is_none_or(|other| other == doc),
                    "conflicting schema definitions, select one with --in"
                );
                found = Some(doc);
            }
        }
        let doc = found.context("no portable definition, refresh tn collections or use --in")?;
        Ok(json!({"digest":doc.reference()?.to_string(),"document":doc}))
    }
    pub fn edit(
        &self,
        address: &str,
        schema: String,
        expected: u64,
        file: Option<(PathBuf, bool)>,
        links: Vec<String>,
    ) -> Result<Value> {
        let item = self.item(address)?;
        ensure!(
            item.collection.subject == self.signer.id(),
            "owner signature required"
        );
        let mut route = self
            .network
            .open_collection(&self.signer, item.collection)?;
        let assignment = route.revision();
        let mut client = route.client();
        let def = client
            .describe(item.collection)?
            .context("undefined collection")?;
        let mut source = None;
        let content = if let Some((file, true)) = file {
            use std::io::Seek;
            ensure!(
                def.pin(&schema)?.is_none(),
                "a portable document must be inline"
            );
            let mut input = fs::File::open(file)?;
            ensure!(input.metadata()?.is_file(), "choose a regular file");
            let payload = trust_network::data::measure(&mut input)?;
            input.rewind()?;
            source = Some(input);
            Content::Data(payload)
        } else if let Some((file, false)) = file {
            let definition = def.pin(&schema)?;
            let value = fs::read(file)?;
            let links = links
                .iter()
                .map(|arg| self.relation(arg))
                .collect::<Result<Vec<_>>>()?;
            if definition.is_some() || !links.is_empty() {
                Content::Document {
                    definition,
                    value,
                    links,
                }
            } else {
                Content::Value(value)
            }
        } else {
            Content::Removed
        };
        let record = Record {
            item,
            schema,
            revision: expected.checked_add(1).context("revision overflow")?,
            content,
        };
        def.check_record(&record)?;
        let signed = self.signer.sign(record)?;
        let pin = if let Some(input) = source {
            client.submit_data(assignment, signed, input)?
        } else {
            client.submit(assignment, signed)?
        };
        Ok(
            json!({"key":item.key.to_string(),"revision":pin.revision,"digest":pin.digest.to_string()}),
        )
    }
}
