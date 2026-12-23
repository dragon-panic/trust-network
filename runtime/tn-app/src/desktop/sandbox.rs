//! Installation policy and terminal presentation for portable releases.
mod snapshot;
use super::policy::Pin;
use crate::release;
pub use app_runtime::admission::Declaration;
use app_runtime::admission::{Approval, Inventory, Kind, Operation, Package, digest};
use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};
use std::{io, path::Path};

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
    let package = Package::parse(bytes)?;
    let signature = Signature::from_bytes(package.signature);
    let d = package.declaration;
    let key = VerifyingKey::from_bytes(&d.publisher).map_err(|_| invalid())?;
    key.verify_strict(
        &[b"tn-local-fixture-v1\0".as_slice(), package.raw].concat(),
        &signature,
    )
    .map_err(|_| invalid())?;
    Ok(d)
}

pub use app_runtime::{Control, Effect, Entry, Input, Intent, Item, Outcome, Shortcut};
pub type Sandbox = app_runtime::Instance<super::policy::Pin, super::Revision>;

pub fn display(control: &Control) -> String {
    match control {
        Control::Label(text)
        | Control::Heading(text)
        | Control::Status(text)
        | Control::Button((_, text)) => text.clone(),
        Control::Group(group) => group.label.clone(),
        Control::Address(field) | Control::Multiline(field) | Control::TextField(field) => {
            format!("{}: {}", field.label, field.value)
        }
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
        let support = app_runtime::Support {
            features: supported,
            operations: &Operation::LIBRARY,
        };
        Sandbox::open(self.pin, self.release, support, state, shortcuts, request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_component_and_offers_cannot_transfer_authority() {
        let notes = include_bytes!("../../../../applications/fixtures/notes.tnapp");
        let limited = include_bytes!("../../../../applications/fixtures/notes-readonly.tnapp");
        let full = verify(notes).unwrap();
        let read = verify(limited).unwrap();
        assert_eq!(full.sha256, read.sha256);
        assert_eq!(full.offers, read.offers);
        assert_eq!(full.optional, read.optional);
        assert_eq!(
            read.permissions.unwrap().optional,
            [(Operation::ReadText, app_runtime::admission::Scope::Selected)]
        );
        let mut forged = notes.to_vec();
        forged[..64].copy_from_slice(&limited[..64]);
        assert!(verify(&forged).is_err());
        let approval = Approval {
            app: read.app,
            sha256: digest(limited),
            kind: Kind::Application,
        };
        assert!(checked(notes.to_vec(), &approval).is_err());
        assert!(checked(limited.to_vec(), &approval).is_ok());
    }
}
