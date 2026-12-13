use crate::{
    catalog::Session,
    local::{label, load, save},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::PathBuf};
use trust_network::resources::{Item, Link, Record, Relation, Stored, address::ResourceAddress};

impl Session {
    pub fn uri(&self, link: Link) -> String {
        ResourceAddress {
            network: Some(self.network.issuer.id),
            link,
        }
        .to_string()
    }
    fn bookmark_path(&self) -> PathBuf {
        self.dir.join("bookmarks")
    }
    fn bookmarks(&self) -> Result<BTreeMap<String, String>> {
        let file = self.bookmark_path();
        if !file.try_exists()? {
            return Ok(BTreeMap::new());
        }
        load(&file)
    }
    pub fn bookmark(&self, alias: &str, address: &str) -> Result<Value> {
        for part in alias
            .strip_prefix('@')
            .context("use @name for bookmarks")?
            .split('/')
        {
            label(part)?;
        }
        let target = self.uri(self.reference(address)?);
        let mut map = self.bookmarks()?;
        map.insert(alias.into(), target.clone());
        save(&self.bookmark_path(), &map, true)?;
        Ok(json!(target))
    }
    pub fn reference(&self, address: &str) -> Result<Link> {
        let parsed: ResourceAddress = if address.starts_with('@') {
            self.bookmarks()?
                .get(address)
                .context("unknown local bookmark")?
                .parse()?
        } else {
            address.parse()?
        };
        ensure!(
            parsed.network.is_none_or(|id| id == self.network.issuer.id),
            "select a trusted context for the addressed network"
        );
        Ok(parsed.link)
    }
    pub fn relation(&self, argument: &str) -> Result<Relation> {
        let (name, address) = argument
            .split_once('=')
            .context("expected NAME=REFERENCE")?;
        Ok(Relation {
            name: name.into(),
            target: self.reference(address)?,
        })
    }
    pub fn target_item(&self, address: &str) -> Result<Item> {
        if address.starts_with("ids:") || address.starts_with('@') {
            Ok(self.reference(address)?.item())
        } else {
            self.item(address)
        }
    }
    pub fn read(&self, address: &str, schema: Option<&str>) -> Result<Stored> {
        let link = if address.starts_with("ids:") || address.starts_with('@') {
            Some(self.reference(address)?)
        } else {
            None
        };
        let item = match &link {
            Some(l) => l.item(),
            None => self.item(address)?,
        };
        let stored = self
            .network
            .open_collection(&self.signer, item.collection)?
            .client()
            .inspect(item, schema)?;
        if let Some(link) = link {
            let pin = Record::verify(
                &stored.record,
                stored.resolution.body.credential,
                item,
                link.schema(),
            )?;
            ensure!(
                link.matches(&pin),
                "current record does not match the pinned revision"
            );
        }
        Ok(stored)
    }
    pub fn address(&self, address: &str, exact: bool) -> Result<Value> {
        let stored = self.read(address, None)?;
        let body = &stored.record.body;
        let link = if exact {
            Link::Revision(Record::verify(
                &stored.record,
                stored.resolution.body.credential,
                body.item,
                &body.schema,
            )?)
        } else {
            Link::Address {
                item: body.item,
                schema: body.schema.clone(),
            }
        };
        Ok(json!(self.uri(link)))
    }
    pub fn links(&self, stored: &Stored) -> BTreeMap<String, String> {
        stored
            .record
            .body
            .content
            .links()
            .map(|(name, target)| (name.into(), self.uri(target.clone())))
            .collect()
    }
    pub fn follow(&self, address: &str, rel: &str) -> Result<String> {
        let source = self.read(address, None)?;
        self.links(&source).remove(rel).context("unknown relation")
    }
}
