//! The installer controls the sibling approval file separately from package
//! storage. The worker receives no approval path or expected digest over IPC.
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
pub const MAX_PACKAGE: usize = 68 + 4096 + (1 << 20);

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
        let exe = std::env::current_exe()?;
        let file = File::from(open(
            exe.with_file_name("admissions.json"),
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
                || !names.insert(record.app.to_ascii_lowercase())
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
        self.0
            .iter()
            .find(|r| r.sha256 == hash)
            .ok_or(ErrorKind::PermissionDenied)?;
        let header = bytes.get(..68).ok_or_else(invalid)?;
        let n = u32::from_le_bytes(header[64..].try_into().unwrap()) as usize;
        if n > 4096 {
            return Err(invalid());
        }
        let component = bytes.get(68 + n..).ok_or_else(invalid)?;
        if component.len() > 1 << 20 || !component.starts_with(b"\0asm\x0d\0\x01\0") {
            return Err(invalid());
        }
        Ok(component)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_covers_the_whole_envelope() {
        let wasm = b"\0asm\x0d\0\x01\0";
        let mut package = vec![0; 68];
        package.extend(wasm);
        let approval =
            serde_json::json!({"app":"Editor", "kind":"application", "sha256":digest(&package)});
        let approvals = Inventory::parse(&serde_json::to_vec(&[&approval]).unwrap()).unwrap();
        assert_eq!(approvals.component(&package).unwrap(), wasm);
        assert!(approvals.component(wasm).is_err());
        let raw = serde_json::json!({"app":"Editor","kind":"raw","sha256":digest(wasm)});
        assert!(Inventory::parse(&serde_json::to_vec(&[raw]).unwrap()).is_err());
        package[0] = 1;
        assert!(approvals.component(&package).is_err());
        assert!(Inventory::parse(&serde_json::to_vec(&[&approval, &approval]).unwrap()).is_err());
    }
}
