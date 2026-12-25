//! The installer controls the sibling approval file separately from package
//! storage. The worker receives no approval path or expected digest over IPC.
mod declaration;
pub use declaration::{Declaration, Operation, Package, Permissions, Scope};

use rustix::fs::{Mode, OFlags, open};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::File,
    io::{self, ErrorKind, Read},
    os::unix::fs::MetadataExt,
};

const MAX_APPROVALS: u64 = 32 * 1024;
pub const MAX_DECLARATION: usize = 4096;
pub const SIGNING_DOMAIN: &[u8] = b"tn-application-v1\0";
pub const INTERFACE: &str = "tn:host@1.0.0";
pub const MAX_PACKAGE: usize = 68 + MAX_DECLARATION + (1 << 20);

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Home,
    Application,
    Resources,
    Publications,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    pub app: String,
    pub kind: Kind,
    pub sha256: String,
}

pub struct Inventory(pub Vec<Approval>);

fn invalid() -> io::Error {
    ErrorKind::InvalidData.into()
}

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl Inventory {
    // The only file opened by the worker at startup. Like the executable
    // itself this must be installed in a trusted directory. Close it before
    // entering the policy. Decode it and inspect input only after confinement.
    pub fn installed_bytes() -> io::Result<Vec<u8>> {
        Self::policy_bytes("admissions.json")
    }

    pub fn reviewed_bytes() -> io::Result<Vec<u8>> {
        Self::policy_bytes("participant-reviews.json")
    }

    fn policy_bytes(name: &str) -> io::Result<Vec<u8>> {
        let exe = std::env::current_exe()?;
        let file = File::from(open(
            exe.with_file_name(name),
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK | OFlags::NOCTTY,
            Mode::empty(),
        )?);
        let info = file.metadata()?;
        if !info.is_file()
            || info.mode() & 0o222 != 0
            || info.uid() != exe.metadata()?.uid()
            || info.len() > MAX_APPROVALS
        {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let mut bytes = Vec::new();
        file.take(MAX_APPROVALS + 1).read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    pub fn installed() -> io::Result<Self> {
        Self::parse(&Self::installed_bytes()?)
    }

    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        Self::validate(bytes, true)
    }

    /// This installation policy authorizes individual reviewed inputs.
    /// Multiple signers or versions can legitimately share a display name.
    pub fn reviews(bytes: &[u8]) -> io::Result<Self> {
        Self::validate(bytes, false)
    }

    fn validate(bytes: &[u8], unique_names: bool) -> io::Result<Self> {
        if bytes.len() as u64 > MAX_APPROVALS {
            return Err(invalid());
        }
        let records: Vec<Approval> = serde_json::from_slice(bytes)?;
        let mut names = HashSet::new();
        let mut hashes = HashSet::new();
        for record in &records {
            if record.app.is_empty()
                || record.app.len() > 48
                || !record
                    .app
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-.".contains(&c))
                || !record.app.as_bytes()[0].is_ascii_alphanumeric()
                || (unique_names && !names.insert(record.app.to_ascii_lowercase()))
                || !hashes.insert(&record.sha256)
                || record.sha256.len() != 64
                || !record
                    .sha256
                    .bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
            {
                return Err(invalid());
            }
        }
        Ok(Self(records))
    }

    /// Match the entire signed envelope, including its exact declaration,
    /// before locating the embedded component.
    pub fn component<'a>(&self, bytes: &'a [u8]) -> io::Result<&'a [u8]> {
        if bytes.len() > MAX_PACKAGE {
            return Err(invalid());
        }
        let hash = digest(bytes);
        let approval = self
            .0
            .iter()
            .find(|r| r.sha256 == hash)
            .ok_or(ErrorKind::PermissionDenied)?;
        let package = Package::verify(bytes)?;
        if package.declaration.app != approval.app {
            return Err(invalid());
        }
        Ok(package.component)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use serde_json::{Value, json};

    const WASM: &[u8] = b"\0asm\x0d\0\x01\0";

    pub(crate) fn fixture() -> Value {
        let hash: [u8; 32] = Sha256::digest(WASM).into();
        json!({
            "network":vec![1;16], "subject":vec![2;16], "sequence":1, "description":"",
            "app":"Editor", "release":"1.0.0", "publisher":vec![0;32],
            "length": WASM.len(), "sha256": hash, "world":"sandbox",
            "interface":"tn:host@1.0.0", "state":"private-1",
            "features":[], "optional":[], "offers":[]
        })
    }

    pub(crate) fn envelope(declaration: &Value) -> Vec<u8> {
        let raw = serde_json::to_vec(declaration).unwrap();
        let mut package = vec![0; 64];
        package.extend((raw.len() as u32).to_le_bytes());
        package.extend(raw);
        package.extend(WASM);
        package
    }

    #[test]
    fn approval_covers_the_whole_envelope() {
        let mut package = envelope(&fixture());
        let approval =
            serde_json::json!({"app":"Editor", "kind":"application", "sha256":digest(&package)});
        let approvals = Inventory::parse(&serde_json::to_vec(&[&approval]).unwrap()).unwrap();
        // An inventory entry alone cannot vouch for a forged signature.
        assert!(approvals.component(&package).is_err());
        let signed = include_bytes!("../../../applications/fixtures/notes.tnapp");
        let valid = Inventory(vec![Approval {
            app: "Notes".into(),
            kind: Kind::Application,
            sha256: digest(signed),
        }]);
        assert_eq!(
            valid.component(signed).unwrap(),
            Package::parse(signed).unwrap().component
        );
        assert!(approvals.component(WASM).is_err());
        let raw = serde_json::json!({"app":"Editor","kind":"raw","sha256":digest(WASM)});
        assert!(Inventory::parse(&serde_json::to_vec(&[raw]).unwrap()).is_err());
        package[0] = 1;
        assert!(approvals.component(&package).is_err());
        assert!(Inventory::parse(&serde_json::to_vec(&[&approval, &approval]).unwrap()).is_err());
    }

    #[test]
    fn automatic_list_needs_an_explicit_collection_declaration() {
        let mut declaration = fixture();
        declaration["list_on_open"] = json!(0);
        assert!(Package::parse(&envelope(&declaration)).is_err());
        declaration["optional"] = json!(["library", "text"]);
        declaration["permissions"] = json!({
            "profile":"application-runtime/1", "required":[], "optional":[["read-text","selected"]]
        });
        assert!(Package::parse(&envelope(&declaration)).is_err());
        declaration["permissions"]["optional"] = json!([["list-items", "collection"]]);
        assert!(Package::parse(&envelope(&declaration)).is_ok());
        declaration["list_on_open"] = json!(4294967296u64);
        assert!(Package::parse(&envelope(&declaration)).is_err());
    }

    #[test]
    fn invalid_permissions_fail_even_if_the_inventory_pins_the_package() {
        let mut declaration = fixture();
        declaration["optional"] = json!(["text"]);
        assert!(Package::parse(&envelope(&declaration)).is_err());
        let valid = json!({
            "profile":"application-runtime/1",
            "required":[],
            "optional":[["read-text","selected"]]
        });
        declaration["permissions"] = valid.clone();
        assert!(Package::parse(&envelope(&declaration)).is_ok());
        for (name, value) in [
            ("profile", json!("application-runtime/2")),
            ("optional", json!([["unknown", "selected"]])),
            ("optional", json!([["read-text", "any"]])),
            ("optional", json!([["read-text", "collection"]])),
            ("optional", json!([["list-items", "collection"]])),
            ("required", json!([["read-text", "selected"]])),
            ("extra", json!(true)),
        ] {
            declaration["permissions"] = valid.clone();
            declaration["permissions"][name] = value;
            let package = envelope(&declaration);
            let approvals = Inventory(vec![Approval {
                app: "Editor".into(),
                kind: Kind::Application,
                sha256: digest(&package),
            }]);
            assert!(approvals.component(&package).is_err(), "{name}");
        }
    }
}
