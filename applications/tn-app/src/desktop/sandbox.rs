//! Installation policy and terminal presentation for portable releases.
use super::policy::Pin;
use crate::release;
use app_runtime::admission::{Approval, Inventory, Kind, digest};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{io, path::Path};

#[derive(serde::Serialize, Deserialize)]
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
}

pub struct Inspected {
    pub pin: Pin,
    pub declaration: Declaration,
    pub kind: Kind,
    release: Vec<u8>,
}

pub fn discover(dir: &Path) -> Vec<Inspected> {
    let Ok(inventory) = Inventory::installed() else {
        return vec![];
    };
    inventory
        .0
        .iter()
        .filter_map(|record| inspect(dir, record).ok())
        .collect()
}

pub fn selected(dir: &Path, pin: &Pin) -> io::Result<Inspected> {
    let inventory = Inventory::installed()?;
    let record = inventory
        .0
        .iter()
        .find(|r| r.app == pin.app)
        .ok_or(io::ErrorKind::PermissionDenied)?;
    let checked = inspect(dir, record)?;
    if &checked.pin != pin {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(checked)
}

fn inspect(dir: &Path, approved: &Approval) -> io::Result<Inspected> {
    let bytes = release::read(&dir.join(format!("{}.tnapp", approved.app.to_ascii_lowercase())))?;
    checked(bytes, approved)
}

pub fn checked(bytes: Vec<u8>, approved: &Approval) -> io::Result<Inspected> {
    let name = &approved.app;
    if approved.sha256 != digest(&bytes) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let d = verify(&bytes)?;
    if &d.app != name
        || (approved.kind == Kind::Home) != d.features.iter().any(|f| f == "navigation")
        || (approved.kind == Kind::Home
            && (d.features.len() != 1 || !d.optional.is_empty() || !d.offers.is_empty()))
    {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Inspected {
        pin: Pin::new(&d, Sha256::digest(&bytes).into()),
        kind: approved.kind,
        declaration: d,
        release: bytes,
    })
}

pub fn verify(bytes: &[u8]) -> io::Result<Declaration> {
    let invalid = || io::Error::other("Unapproved desktop package");
    let header = bytes.get(..68).ok_or_else(invalid)?;
    let signature = Signature::from_slice(&header[..64]).map_err(|_| invalid())?;
    let n = u32::from_le_bytes(header[64..].try_into().unwrap()) as usize;
    if n > 4096 || bytes.len() < 68 + n {
        return Err(invalid());
    }
    let (raw, component) = bytes[68..].split_at(n);
    let d: Declaration = serde_json::from_slice(raw)?;
    let key = VerifyingKey::from_bytes(&d.publisher).map_err(|_| invalid())?;
    key.verify_strict(
        &[b"tn-local-fixture-v1\0".as_slice(), raw].concat(),
        &signature,
    )
    .map_err(|_| invalid())?;
    let identifier = |s: &str| {
        (1..=48).contains(&s.len())
            && s.as_bytes()[0].is_ascii_alphanumeric()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b))
    };
    if !identifier(&d.app)
        || !identifier(&d.release)
        || !identifier(&d.state)
        || d.features.len() + d.optional.len() > 32
        || !d
            .features
            .iter()
            .chain(&d.optional)
            .all(|name| identifier(name))
        || d.optional.iter().any(|f| f == "navigation")
        || d.interface != "tn:host-trial@0.9.0"
        || d.world != "sandbox"
        || !component.starts_with(b"\0asm\x0d\0\x01\0")
        || component.len() > 1 << 20
        || d.length != component.len()
        || d.sha256 != <[u8; 32]>::from(Sha256::digest(component))
        || d.offers.len() > 16
    {
        return Err(invalid());
    }
    Ok(d)
}

pub use app_runtime::{Control, Effect, Entry, Input, Intent, Item, Outcome, Shortcut};
pub type Sandbox = app_runtime::Instance<super::policy::Pin, super::Revision>;

pub fn display(control: &Control) -> String {
    match control {
        Control::Label(text) | Control::Button((_, text)) => text.clone(),
        Control::TextField(field) => format!("{}: {}", field.label, field.value),
    }
}

impl Inspected {
    pub fn open(
        self,
        state: Vec<u8>,
        shortcuts: Vec<Shortcut>,
        request: Option<(Intent, Option<super::Revision>)>,
        supported: &[&str],
    ) -> io::Result<Sandbox> {
        let d = self.declaration;
        let features = app_runtime::Features::negotiate(d.features, d.optional, supported)?;
        Sandbox::open(self.pin, self.release, features, state, shortcuts, request)
    }
}
