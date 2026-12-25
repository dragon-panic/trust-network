//! Signed limits on proposals. Features describe bindings available to the
//! component. The operation set bounds what reaches the host adapter.
use super::{INTERFACE, MAX_DECLARATION, SIGNING_DOMAIN, invalid};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, io};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Operation {
    ListChannels,
    ViewChannel,
    PostChannel,
    SaveChannelFile,
    ReadSnapshot,
    ReadText,
    CreateText,
    ReviseText,
    ListItems,
    ReturnReference,
    ListApplications,
    ReviewApplication,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Scope {
    Snapshot,
    Selected,
    Collection,
    Result,
    Profile,
}

impl Operation {
    pub const ALL: [Self; 12] = [
        Self::ListChannels,
        Self::ViewChannel,
        Self::PostChannel,
        Self::SaveChannelFile,
        Self::ListApplications,
        Self::ReviewApplication,
        Self::ReadSnapshot,
        Self::ReadText,
        Self::CreateText,
        Self::ReviseText,
        Self::ListItems,
        Self::ReturnReference,
    ];

    pub const DESKTOP: [Self; 11] = [
        Self::ListChannels,
        Self::ViewChannel,
        Self::PostChannel,
        Self::SaveChannelFile,
        Self::ListApplications,
        Self::ReviewApplication,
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
            Self::ListChannels | Self::ViewChannel | Self::PostChannel | Self::SaveChannelFile => {
                "intents"
            }
            Self::ListItems => "library",
            Self::ListApplications | Self::ReviewApplication => "applications",
            _ => "text",
        }
    }

    fn scope(self) -> Scope {
        match self {
            Self::ReadSnapshot => Scope::Snapshot,
            Self::ReadText | Self::ReviseText | Self::ReviewApplication => Scope::Selected,
            Self::ListApplications | Self::ListChannels => Scope::Profile,
            Self::ViewChannel | Self::PostChannel | Self::SaveChannelFile => Scope::Selected,
            Self::CreateText | Self::ListItems => Scope::Collection,
            Self::ReturnReference => Scope::Result,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    pub profile: String,
    pub required: Vec<(Operation, Scope)>,
    pub optional: Vec<(Operation, Scope)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    pub network: [u8; 16],
    pub subject: [u8; 16],
    pub sequence: u64,
    pub description: String,
    pub app: String,
    pub release: String,
    pub publisher: [u8; 32],
    pub sha256: [u8; 32],
    pub length: usize,
    pub interface: String,
    world: String,
    pub state: String,
    pub features: Vec<String>,
    pub optional: Vec<String>,
    pub offers: Vec<(String, Option<String>, Option<String>)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<Permissions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inventory: Option<crate::messages::MessageInventory>,
    /// A direct launch may request a list under an existing participant grant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list_on_open: Option<u32>,
}

impl Declaration {
    /// Authenticate the separately retrievable declaration without trusting
    /// a reserialization of the publisher's bytes or admitting any code.
    pub fn verify(raw: &[u8], signature: &[u8]) -> io::Result<Self> {
        let declaration = Self::parse(raw)?;
        declaration.authenticate(raw, signature)?;
        Ok(declaration)
    }

    fn authenticate(&self, raw: &[u8], signature: &[u8]) -> io::Result<()> {
        VerifyingKey::from_bytes(&self.publisher)
            .map_err(|_| invalid())?
            .verify_strict(
                &[SIGNING_DOMAIN, raw].concat(),
                &Signature::from_slice(signature).map_err(|_| invalid())?,
            )
            .map_err(|_| invalid())
    }

    fn parse(raw: &[u8]) -> io::Result<Self> {
        if raw.len() > MAX_DECLARATION {
            return Err(invalid());
        }
        let declaration: Self = serde_json::from_slice(raw)?;
        declaration.validate()?;
        Ok(declaration)
    }

    fn validate(&self) -> io::Result<()> {
        let identifier = |s: &str| {
            (1..=48).contains(&s.len())
                && s.as_bytes()[0].is_ascii_alphanumeric()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b))
        };
        let mut features = HashSet::new();
        if self.sequence == 0
            || self.network == [0; 16]
            || self.subject == [0; 16]
            || self.description.len() > 1024
            || self.description.chars().any(|c| {
                (c.is_control() && c != '\n') || matches!(c,
                    '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{206f}')
            })
            || !identifier(&self.app)
            || !identifier(&self.release)
            || !identifier(&self.state)
            || self.features.len() + self.optional.len() > 32
            || !self
                .features
                .iter()
                .chain(&self.optional)
                .all(|name| identifier(name) && features.insert(name.as_str()))
            || self.optional.iter().any(|f| f == "navigation")
            || self.interface != INTERFACE
            || self.world != "sandbox"
            || !(8..=1 << 20).contains(&self.length)
            || self.offers.iter().any(|(verb, input, result)| {
                !matches!(verb.as_str(), "view" | "edit" | "create" | "pick")
                    || input.iter().chain(result).any(|s| {
                        !(1..=128).contains(&s.len()) || !s.bytes().all(|b| b.is_ascii_graphic())
                    })
            })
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
                || (self.list_on_open.is_some() && !seen.contains(&Operation::ListItems))
                // The same WIT read cannot name both a local snapshot and a live item.
                || (seen.contains(&Operation::ReadSnapshot) && seen.contains(&Operation::ReadText))
            {
                return Err(invalid());
            }
        } else if self.list_on_open.is_some()
            || features.contains("text")
            || features.contains("library")
            || features.contains("applications")
        {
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
    pub fn verify(bytes: &'a [u8]) -> io::Result<Self> {
        let package = Self::parse(bytes)?;
        package
            .declaration
            .authenticate(package.raw, package.signature)?;
        Ok(package)
    }

    pub fn parse(bytes: &'a [u8]) -> io::Result<Self> {
        let header = bytes.get(..68).ok_or_else(invalid)?;
        let n = u32::from_le_bytes(header[64..].try_into().unwrap()) as usize;
        if n > MAX_DECLARATION || bytes.len() < 68 + n {
            return Err(invalid());
        }
        let (raw, component) = bytes[68..].split_at(n);
        let declaration = Declaration::parse(raw)?;
        if !component.starts_with(b"\0asm\x0d\0\x01\0")
            || declaration.length != component.len()
            || declaration.sha256 != <[u8; 32]>::from(Sha256::digest(component))
        {
            return Err(invalid());
        }
        Ok(Self {
            signature: header[..64].try_into().unwrap(),
            raw,
            declaration,
            component,
        })
    }
}
