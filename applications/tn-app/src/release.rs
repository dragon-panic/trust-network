//! Private developer fixture format. Trust is local, never supplied by the package.
use crate::worker::Release;
use ed25519_dalek::{Signature, VerifyingKey};
use rustix::fs::{Mode, OFlags, open};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

pub(crate) const PUBLISHER: [u8; 32] = [
    0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07, 0x3a,
    0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07, 0x51, 0x1a,
];
const MAX_MANIFEST: usize = 4096;
const MAX_COMPONENT: usize = 1024 * 1024;
const MAX_FILE: usize = 68 + MAX_MANIFEST + MAX_COMPONENT;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    app: String,
    publisher: [u8; 32],
    length: usize,
    sha256: [u8; 32],
    interface: String,
    state: String,
    features: [String; 1],
}

pub(crate) fn read(path: &Path) -> io::Result<Vec<u8>> {
    let flags =
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY;
    let file = File::from(open(path, flags, Mode::empty())?);
    let info = file.metadata()?;
    if !info.is_file() || info.len() > MAX_FILE as u64 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub fn load(path: &Path) -> io::Result<Release> {
    let bytes = read(path).map_err(|_| io::Error::other("Cannot read local release"))?;
    verify(&bytes, None).map_err(io::Error::other)
}

#[cfg(feature = "files")]
pub fn resources(path: &Path, app: &str) -> io::Result<Release> {
    let bytes = read(path).map_err(|_| io::Error::other("Cannot read local release"))?;
    verify(&bytes, Some(app)).map_err(io::Error::other)
}

fn verify(bytes: &[u8], resource: Option<&str>) -> Result<Release, &'static str> {
    const INVALID: &str = "Invalid local release";
    const UNVERIFIED: &str = "Unverified publisher. Release unopened";
    if !(68..=MAX_FILE).contains(&bytes.len()) {
        return Err(INVALID);
    }
    let signature = Signature::from_slice(&bytes[..64]).map_err(|_| INVALID)?;
    let size = u32::from_le_bytes(bytes[64..68].try_into().unwrap()) as usize;
    if size > MAX_MANIFEST || size > bytes.len() - 68 {
        return Err(INVALID);
    }
    let (raw, component) = bytes[68..].split_at(size);
    let manifest: Manifest = serde_json::from_slice(raw).map_err(|_| INVALID)?;
    let key = VerifyingKey::from_bytes(&PUBLISHER).map_err(|_| UNVERIFIED)?;
    let message = [b"tn-local-fixture-v1\0".as_slice(), raw].concat();
    if manifest.publisher != PUBLISHER || key.verify_strict(&message, &signature).is_err() {
        return Err(UNVERIFIED);
    }
    let allowed = if let Some(app) = resource {
        let (feature, expected) = match app {
            "Files" => (
                "files",
                include_bytes!("../../../experiments/local-applications/fixtures/files.wasm")
                    .as_slice(),
            ),
            "Viewer" => (
                "viewer",
                include_bytes!("../../../experiments/local-applications/fixtures/viewer.wasm")
                    .as_slice(),
            ),
            _ => return Err(INVALID),
        };
        manifest.app == app
            && manifest.interface == "tn:local/resources@0.2.0"
            && manifest.state == "resources-1"
            && manifest.features == [feature]
            && component == expected
    } else {
        manifest.interface == "tn:local/application@0.1.0"
            && manifest.state == "view-1"
            && manifest.features == ["present"]
    };
    if !(1..=16).contains(&manifest.app.len())
        || !manifest
            .app
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        || !allowed
        || component.len() > MAX_COMPONENT
        || manifest.length != component.len()
        || !component.starts_with(b"\0asm\x0d\0\x01\0")
        || manifest.sha256 != <[u8; 32]>::from(Sha256::digest(component))
    {
        return Err(INVALID);
    }
    Ok(Release {
        name: manifest.app,
        bytes: component.to_vec(),
    })
}
