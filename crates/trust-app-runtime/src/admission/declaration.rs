//! Signed limits on proposals. Features describe bindings available to the
//! component. The operation set bounds what reaches the host adapter.
use super::invalid;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, io};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Operation {
    ReadSnapshot,
    ReadText,
    CreateText,
    ReviseText,
    ListItems,
    ReturnReference,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Scope {
    Snapshot,
    Selected,
    Collection,
    Result,
}

impl Operation {
    pub const ALL: [Self; 6] = [
        Self::ReadSnapshot,
        Self::ReadText,
        Self::CreateText,
        Self::ReviseText,
        Self::ListItems,
        Self::ReturnReference,
    ];

    pub const LIBRARY: [Self; 5] = [
        Self::ReadText,
        Self::CreateText,
        Self::ReviseText,
        Self::ListItems,
        Self::ReturnReference,
    ];

    pub fn feature(self) -> &'static str {
        match self {
            Self::ListItems => "library",
            _ => "text",
        }
    }

    fn scope(self) -> Scope {
        match self {
            Self::ReadSnapshot => Scope::Snapshot,
            Self::ReadText | Self::ReviseText => Scope::Selected,
            Self::CreateText | Self::ListItems => Scope::Collection,
            Self::ReturnReference => Scope::Result,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    pub profile: String,
    pub required: Vec<(Operation, Scope)>,
    pub optional: Vec<(Operation, Scope)>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    pub app: String,
    pub release: String,
    pub publisher: [u8; 32],
    pub sha256: [u8; 32],
    length: usize,
    interface: String,
    world: String,
    state: String,
    pub features: Vec<String>,
    pub optional: Vec<String>,
    pub offers: Vec<(String, Option<String>, Option<String>)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<Permissions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inventory: Option<crate::messages::MessageInventory>,
}

impl Declaration {
    fn validate(&self, component: &[u8]) -> io::Result<()> {
        let identifier = |s: &str| {
            (1..=48).contains(&s.len())
                && s.as_bytes()[0].is_ascii_alphanumeric()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b))
        };
        let mut features = HashSet::new();
        if !identifier(&self.app)
            || !identifier(&self.release)
            || !identifier(&self.state)
            || self.features.len() + self.optional.len() > 32
            || !self
                .features
                .iter()
                .chain(&self.optional)
                .all(|name| identifier(name) && features.insert(name.as_str()))
            || self.optional.iter().any(|f| f == "navigation")
            || self.interface != "tn:host-trial@0.12.0"
            || self.world != "sandbox"
            || !component.starts_with(b"\0asm\x0d\0\x01\0")
            || component.len() > 1 << 20
            || self.length != component.len()
            || self.sha256 != <[u8; 32]>::from(Sha256::digest(component))
            || self.offers.len() > 16
            || self.inventory.as_ref().is_some_and(|i| !i.validate())
        {
            return Err(invalid());
        }
        if let Some(limits) = &self.permissions {
            let mut seen = HashSet::new();
            if limits.profile != "application-runtime/1"
                || !limits
                    .required
                    .iter()
                    .chain(&limits.optional)
                    .all(|&(op, scope)| {
                        op.scope() == scope && features.contains(op.feature()) && seen.insert(op)
                    })
                // The same WIT read cannot name both a local snapshot and a live item.
                || (seen.contains(&Operation::ReadSnapshot) && seen.contains(&Operation::ReadText))
            {
                return Err(invalid());
            }
        } else if features.contains("text") || features.contains("library") {
            return Err(invalid());
        }
        Ok(())
    }

    /// Check host support before showing a handler or opening its private state.
    pub fn compatible(&self, supported: &[&str], operations: &[Operation]) -> bool {
        self.features
            .iter()
            .all(|f| supported.contains(&f.as_str()))
            && self.permissions.as_ref().is_none_or(|limits| {
                limits
                    .required
                    .iter()
                    .all(|(op, _)| supported.contains(&op.feature()) && operations.contains(op))
            })
    }
}

/// A structurally checked package. The host verifies the publisher signature
/// over the exact declaration. The worker pins the entire installed envelope.
pub struct Package<'a> {
    pub signature: &'a [u8; 64],
    pub raw: &'a [u8],
    pub declaration: Declaration,
    pub component: &'a [u8],
}

impl<'a> Package<'a> {
    pub fn parse(bytes: &'a [u8]) -> io::Result<Self> {
        let header = bytes.get(..68).ok_or_else(invalid)?;
        let n = u32::from_le_bytes(header[64..].try_into().unwrap()) as usize;
        if n > 4096 || bytes.len() < 68 + n {
            return Err(invalid());
        }
        let (raw, component) = bytes[68..].split_at(n);
        let declaration: Declaration = serde_json::from_slice(raw)?;
        declaration.validate(component)?;
        Ok(Self {
            signature: header[..64].try_into().unwrap(),
            raw,
            declaration,
            component,
        })
    }
}
