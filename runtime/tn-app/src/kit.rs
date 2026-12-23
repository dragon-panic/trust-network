//! Signed Archive bundles carry a complete portable release and its supporting assets.
//! Verifying the distribution does not approve the executable.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use trust_network::{
    Address, Credential, Signed, Statement,
    cas::merkle::{self, Material},
    data::Edition,
    directory::TrackerHint,
    resources::{Exact, Item, Payload, Record},
};

pub const SCHEMA: &str = "trial/app-release/1";
pub const MAX_PACKAGE: usize = 2 * 1024 * 1024;
pub const INTERFACE: &str = "tn:host-trial@0.12.0";

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub name: String,
    pub payload: Payload,
    pub root: Address,
}

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub app: String,
    pub version: String,
    pub interface: String,
    pub state: String,
    pub actions: Vec<String>,
    pub capabilities: Vec<String>,
    pub parts: Vec<Part>,
}
impl Statement for Manifest {
    const SCHEMA: &'static str = "trial/app-manifest/1";
}
impl Manifest {
    pub fn additions<'a>(&'a self, previous: &Self) -> Vec<&'a str> {
        self.capabilities
            .iter()
            .filter(|p| !previous.capabilities.contains(p))
            .map(String::as_str)
            .collect()
    }
}

pub struct Inspected<'a> {
    pub signed: Signed<Manifest>,
    pub release: &'a [u8],
    pub digest: Address,
}

/// Authenticate a distributed bundle without deciding whether a release is admissible.
pub fn unpack(bytes: &[u8], publisher: Credential) -> Result<Inspected<'_>> {
    ensure!(
        (8..=MAX_PACKAGE).contains(&bytes.len()) && &bytes[..4] == b"TNP1",
        "invalid package"
    );
    let n = u32::from_be_bytes(bytes[4..8].try_into()?) as usize;
    ensure!(n <= 16384 && n <= bytes.len() - 8, "oversized manifest");
    let signed: Signed<Manifest> = serde_json::from_slice(&bytes[8..8 + n])?;
    signed.verify(publisher)?;
    let m = &signed.body;
    ensure!(
        m.interface == INTERFACE && m.parts.len() == 5,
        "unsupported declaration"
    );
    let mut rest = &bytes[8 + n..];
    let mut release = &bytes[0..0];
    let mut names = std::collections::BTreeSet::new();
    for (i, entry) in m.parts.iter().enumerate() {
        ensure!(
            !entry.name.is_empty()
                && names.insert(&entry.name)
                && entry.payload.length <= rest.len() as u64,
            "invalid package part"
        );
        let (part, next) = rest.split_at(entry.payload.length as usize);
        ensure!(
            entry.payload == Payload::of(part),
            "wrong part digest or length"
        );
        if i == 0 {
            ensure!(entry.name == "release", "missing portable release");
            release = part;
        } else if i == 1 {
            ensure!(
                entry.name == "interface"
                    && part == include_bytes!("../../../guest-kit/wit-host/host.wit"),
                "wrong interface"
            );
        }
        rest = next;
    }
    ensure!(rest.is_empty(), "trailing package bytes");
    Ok(Inspected {
        signed,
        release,
        digest: Address::of(bytes),
    })
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicLink {
    pub record: Signed<Record>,
    pub material: Material,
    pub tracker: TrackerHint,
}
impl PublicLink {
    pub fn pin(&self, publisher: Credential, item: Item) -> Result<Exact> {
        let pin = Record::verify(&self.record, publisher, item, SCHEMA)?;
        ensure!(
            self.record.body.content.manifest() == Some(self.material.root),
            "substituted package root"
        );
        Ok(pin)
    }
    pub fn recover(
        &self,
        publisher: Credential,
        item: Item,
        mut get: impl FnMut(Address) -> Result<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        let pin = self.pin(publisher, item)?;
        let mut edition = Edition::open(
            &pin,
            &self.record,
            publisher,
            &serde_json::to_vec(&self.material)?,
        )?;
        ensure!(
            edition.payload().length <= MAX_PACKAGE as u64,
            "package too large"
        );
        let mut bytes = Vec::new();
        let mut parent = None;
        edition.copy(
            |h| {
                let data = get(h)?;
                if h == self.material.root {
                    parent = Some(merkle::Node::root(h, &data)?);
                }
                Ok(data)
            },
            &mut bytes,
        )?;
        ensure!(edition.verified(), "incomplete edition");
        let checked = unpack(&bytes, publisher)?;
        let node = parent.context("missing package manifest")?;
        ensure!(
            node.joined()
                && node.children().len() == 6
                && checked
                    .signed
                    .body
                    .parts
                    .iter()
                    .zip(&node.children()[1..])
                    .all(|(part, edge)| part.root == edge.hash),
            "substituted dependency"
        );
        Ok(bytes)
    }
}

pub use app_runtime::selections::Rectangle;

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    pub width: u32,
    pub height: u32,
    pub prior: Option<Rectangle>,
    pub manual: Option<Rectangle>,
}

/// An installation decision identifies one verified package at one home.
/// Reopening a different revision requires a new decision.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Approval {
    publisher: Credential,
    package: Address,
    permissions: Vec<String>,
}

impl Inspected<'_> {
    pub fn approve(&self, permissions: &[String]) -> Result<Approval> {
        ensure!(
            permissions == self.signed.body.capabilities,
            "review requested permissions"
        );
        Ok(Approval {
            publisher: self.signed.issuer,
            package: self.digest,
            permissions: permissions.to_vec(),
        })
    }
    pub fn authorized(&self, approval: &Approval) -> bool {
        approval.publisher == self.signed.issuer
            && approval.package == self.digest
            && approval.permissions == self.signed.body.capabilities
    }
}

pub fn preview(pixels: &[u8], width: u32, height: u32, crop: Rectangle) -> Result<String> {
    crop.check(width, height)?;
    ensure!(
        u64::from(width) * u64::from(height) == pixels.len() as u64,
        "invalid grayscale frame"
    );
    let mut output = String::new();
    for y in (crop.top..crop.top + crop.height).step_by(crop.height.div_ceil(12) as usize) {
        for x in (crop.left..crop.left + crop.width).step_by(crop.width.div_ceil(32) as usize) {
            let value = pixels[y as usize * width as usize + x as usize];
            output.push(b" .:-=+*#%@"[value as usize * 9 / 255] as char);
        }
        output.push('\n');
    }
    Ok(output)
}
