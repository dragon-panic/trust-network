//! Self-contained schema statements. No reference resolution or executable keywords.
use super::{Content, Definition, Record, versioned};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Signed, Statement};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schema {
    pub name: String,
    pub encoding: Encoding,
    #[serde(default)]
    pub relations: BTreeMap<String, String>,
}
impl Statement for Schema {
    const SCHEMA: &'static str = "ids/schema/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Encoding {
    Bytes,
    Json(Shape),
}

/// A closed vocabulary. BTreeMap orders property names in the signed JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Shape {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, Shape>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub additional_properties: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<Box<Shape>>,
}

impl Shape {
    fn validate(&self, depth: usize) -> Result<()> {
        ensure!(depth <= 12, "schema nesting too deep");
        ensure!(
            self.kind == "array" || self.items.is_none(),
            "items requires array"
        );
        ensure!(
            self.kind == "object"
                || (self.properties.is_empty()
                    && self.required.is_empty()
                    && self.additional_properties.is_none()),
            "object fields on non-object"
        );
        match self.kind.as_str() {
            "object" => {
                ensure!(
                    self.required
                        .iter()
                        .enumerate()
                        .all(|(i, k)| self.properties.contains_key(k)
                            && !self.required[..i].contains(k)),
                    "invalid required property"
                );
                for property in self.properties.values() {
                    property.validate(depth + 1)?;
                }
            }
            "array" => self
                .items
                .as_ref()
                .context("array needs items")?
                .validate(depth + 1)?,
            "string" | "number" | "integer" | "boolean" | "null" => {}
            _ => anyhow::bail!("unsupported JSON type"),
        }
        Ok(())
    }
    fn accepts(&self, v: &serde_json::Value) -> bool {
        match self.kind.as_str() {
            "object" => v.as_object().is_some_and(|obj| {
                self.required.iter().all(|k| obj.contains_key(k))
                    && obj.iter().all(|(k, v)| {
                        self.properties
                            .get(k)
                            .map_or(self.additional_properties.unwrap_or(true), |s| s.accepts(v))
                    })
            }),
            "array" => v.as_array().is_some_and(|arr| {
                self.items
                    .as_ref()
                    .is_some_and(|s| arr.iter().all(|v| s.accepts(v)))
            }),
            "string" => v.is_string(),
            "integer" => v.is_i64() || v.is_u64(),
            "number" => v.is_number(),
            "boolean" => v.is_boolean(),
            "null" => v.is_null(),
            _ => false,
        }
    }
}

impl Schema {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            versioned(&self.name) && serde_json::to_vec(self)?.len() <= 16384,
            "invalid schema name or size"
        );
        ensure!(
            self.relations
                .iter()
                .all(|(k, v)| super::relation_name(k) && versioned(v)),
            "invalid relation rule"
        );
        if let Encoding::Json(shape) = &self.encoding {
            shape.validate(0)?;
        }
        Ok(())
    }
    pub fn check(doc: &Signed<Self>, record: &Record) -> Result<()> {
        let Content::Document {
            definition: Some(pin),
            value,
            ..
        } = &record.content
        else {
            anyhow::bail!("missing definition pin")
        };
        ensure!(
            doc.reference()? == *pin && record.schema == doc.body.name,
            "wrong schema document"
        );
        doc.verify(doc.issuer)?;
        doc.body.validate()?;
        for (name, target) in record.content.links() {
            ensure!(
                doc.body
                    .relations
                    .get(name)
                    .is_some_and(|schema| schema == target.schema()),
                "undeclared or incompatible relation"
            );
        }
        if let Encoding::Json(shape) = &doc.body.encoding {
            ensure!(
                shape.accepts(&serde_json::from_slice(value)?),
                "value does not conform to schema"
            );
        }
        Ok(())
    }
}

impl Definition {
    pub fn document(&self, name: &str) -> Option<&Signed<Schema>> {
        self.metadata
            .documents
            .iter()
            .find(|doc| doc.body.name == name)
    }
    pub fn check_record(&self, record: &Record) -> Result<()> {
        ensure!(self.schemas.contains(&record.schema), "unsupported schema");
        if record.content == Content::Removed {
            return Ok(());
        }
        if let Some(doc) = self.document(&record.schema) {
            Schema::check(doc, record)?;
        } else {
            ensure!(
                !matches!(
                    record.content,
                    Content::Document {
                        definition: Some(_),
                        ..
                    }
                ),
                "unexpected definition pin"
            );
        }
        Ok(())
    }
    pub(super) fn check_documents(&self) -> Result<()> {
        ensure!(
            serde_json::to_vec(self)?.len() <= 96 * 1024,
            "definition too large"
        );
        for (idx, doc) in self.metadata.documents.iter().enumerate() {
            doc.body.validate()?;
            doc.verify(doc.issuer)?;
            ensure!(
                self.schemas.contains(&doc.body.name)
                    && !self.metadata.documents[..idx]
                        .iter()
                        .any(|other| other.body.name == doc.body.name),
                "unexpected or duplicate definition"
            );
        }
        Ok(())
    }
    pub fn pin(&self, name: &str) -> Result<Option<Address>> {
        self.document(name).map(Signed::reference).transpose()
    }
}
