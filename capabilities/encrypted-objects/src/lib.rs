//! Content addressing belongs to stored ciphertext. The client owns the key and
//! reads the encrypted manifest. The archive knows inventory and delivery terms.
use anyhow::{Result, ensure};
use crypto::Address;
use serde::{Deserialize, Serialize};
pub const BLOCK: usize = 64 * 1024;
pub const MAX_FILE: usize = 16 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize)]
pub struct Share {
    pub root: Address,
    key: [u8; 32],
}
#[derive(Serialize, Deserialize)]
struct Manifest {
    version: u8,
    bytes: usize,
    chunks: Vec<Address>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Parcel {
    pub root: Address,
    pub blocks: Vec<Vec<u8>>,
}

pub fn pack(bytes: &[u8]) -> Result<(Share, Parcel)> {
    ensure!(bytes.len() <= MAX_FILE, "file exceeds profile limit");
    let key = crypto::random()?;
    let mut blocks = Vec::new();
    let mut chunks = Vec::new();
    for chunk in bytes.chunks(BLOCK) {
        let cipher = crypto::seal(&key, chunk)?;
        chunks.push(Address::of(&cipher));
        blocks.push(cipher);
    }
    let manifest = Manifest {
        version: 1,
        bytes: bytes.len(),
        chunks,
    };
    let encrypted = crypto::seal(&key, &serde_json::to_vec(&manifest)?)?;
    let root = Address::of(&encrypted);
    blocks.push(encrypted);
    Ok((Share { root, key }, Parcel { root, blocks }))
}

pub fn unpack(share: &Share, fetch: impl FnMut(Address) -> Result<Vec<u8>>) -> Result<Vec<u8>> {
    unpack_bounded(share, MAX_FILE, fetch)
}

pub fn unpack_bounded(
    share: &Share,
    max_bytes: usize,
    mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
) -> Result<Vec<u8>> {
    let mut reader = ObjectReader::open(share, max_bytes, &mut fetch)?;
    reader.read(0..reader.len(), &mut fetch)
}

/// Opens an authenticated manifest once. Sequential ranges reuse their shared boundary block.
pub struct ObjectReader<'a> {
    share: &'a Share,
    manifest: Manifest,
    cached: Option<(usize, Vec<u8>)>,
}

impl<'a> ObjectReader<'a> {
    pub fn open(
        share: &'a Share,
        max_bytes: usize,
        mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    ) -> Result<Self> {
        let manifest: Manifest =
            serde_json::from_slice(&Self::verified(share, share.root, &mut fetch)?)?;
        ensure!(
            manifest.version == 1
                && manifest.bytes <= MAX_FILE.min(max_bytes)
                && manifest.chunks.len() == manifest.bytes.div_ceil(BLOCK),
            "unsupported or invalid manifest"
        );
        Ok(Self {
            share,
            manifest,
            cached: None,
        })
    }

    fn verified(
        share: &Share,
        address: Address,
        fetch: &mut impl FnMut(Address) -> Result<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        let bytes = fetch(address)?;
        ensure!(Address::of(&bytes) == address, "block digest mismatch");
        crypto::open(&share.key, &bytes)
    }
    pub fn len(&self) -> usize {
        self.manifest.bytes
    }
    pub fn is_empty(&self) -> bool {
        self.manifest.bytes == 0
    }

    /// Ciphertext addresses needed to serve this logical range in order.
    pub fn needed(&self, range: std::ops::Range<usize>) -> Result<Vec<Address>> {
        ensure!(
            range.start <= range.end && range.end <= self.len(),
            "range outside object"
        );
        if range.is_empty() {
            return Ok(Vec::new());
        }
        let first = range.start / BLOCK;
        let reuse_first = self
            .cached
            .as_ref()
            .is_some_and(|(index, _)| *index == first);
        Ok(
            (first + usize::from(reuse_first)..range.end.div_ceil(BLOCK))
                .map(|i| self.manifest.chunks[i])
                .collect(),
        )
    }
    pub fn read(
        &mut self,
        range: std::ops::Range<usize>,
        mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        ensure!(
            range.start <= range.end && range.end <= self.len(),
            "range outside object"
        );
        let mut out = Vec::with_capacity(range.len());
        if range.is_empty() {
            return Ok(out);
        }
        for index in range.start / BLOCK..range.end.div_ceil(BLOCK) {
            let offset = index * BLOCK;
            if self
                .cached
                .as_ref()
                .is_none_or(|(prior, _)| *prior != index)
            {
                let bytes = Self::verified(self.share, self.manifest.chunks[index], &mut fetch)?;
                ensure!(
                    bytes.len() == BLOCK.min(self.len() - offset),
                    "invalid chunk length"
                );
                self.cached = Some((index, bytes));
            }
            let chunk = &self.cached.as_ref().unwrap().1;
            out.extend_from_slice(
                &chunk[range.start.saturating_sub(offset)..(range.end - offset).min(chunk.len())],
            );
        }
        Ok(out)
    }
}
