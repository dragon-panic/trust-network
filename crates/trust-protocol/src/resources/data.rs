//! The signed payload, the signed envelope and the delivery root have different hashes.
use super::{Content, Item, Record};
use anyhow::{Result, ensure};
use crypto::{Address, Id};
use serde::{Deserialize, Serialize};

pub const FRAME_BYTES: usize = 128 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    pub length: u64,
    pub sha256: Address,
}
impl Payload {
    pub fn of(bytes: &[u8]) -> Self {
        Self {
            length: bytes.len() as u64,
            sha256: Address::of(bytes),
        }
    }
    pub fn part(self, offset: u64) -> Result<usize> {
        ensure!(
            offset < self.length && offset.is_multiple_of(FRAME_BYTES as u64),
            "invalid payload offset"
        );
        Ok((self.length - offset).min(FRAME_BYTES as u64) as usize)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Data {
    ByteStream,
    ArchiveLink { service: Id, root: layout::Share },
}

impl Content {
    pub fn inline(&self) -> Option<&[u8]> {
        match self {
            Self::Value(v) | Self::Document { value: v, .. } | Self::Linked { value: v, .. } => {
                Some(v)
            }
            _ => None,
        }
    }
    /// Only these variants require staged bytes and a transfer backing.
    pub fn stream(&self) -> Option<Payload> {
        match self {
            Self::Data(p) | Self::MerkleV1 { payload: p, .. } => Some(*p),
            _ => None,
        }
    }
    pub fn manifest(&self) -> Option<Address> {
        match self {
            Self::MerkleV1 { root, .. } => Some(*root),
            _ => None,
        }
    }
    pub fn payload(&self) -> Option<Payload> {
        self.stream().or_else(|| self.inline().map(Payload::of))
    }
}

// Inline schemas keep their typed fields. Include the exact commitment in the
// signed encoding and require a match even when decoding independent writers.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Envelope {
    item: Item,
    schema: String,
    revision: u64,
    content: Content,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    inline: Option<Payload>,
}
impl From<Record> for Envelope {
    fn from(r: Record) -> Self {
        Self {
            item: r.item,
            schema: r.schema,
            revision: r.revision,
            inline: r.content.inline().map(Payload::of),
            content: r.content,
        }
    }
}
impl TryFrom<Envelope> for Record {
    type Error = &'static str;
    fn try_from(r: Envelope) -> Result<Self, Self::Error> {
        if r.inline != r.content.inline().map(Payload::of) {
            return Err("incorrect inline data commitment");
        }
        Ok(Self {
            item: r.item,
            schema: r.schema,
            revision: r.revision,
            content: r.content,
        })
    }
}
