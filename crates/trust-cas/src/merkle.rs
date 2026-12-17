//! MerkleV1 public manifests. Each authenticated edge describes positions,
//! so a supplier can check the graph without the reader's key or byte length.
use super::{Mode, Put, Share, WriteStats, store};
use anyhow::{Result, ensure};
use crypto::Address;
use std::io::Read;

pub use super::read::read_merkle as read;
mod join;
pub use join::{Boundaries, Material, join};

pub const FANOUT: u32 = 64;
pub const MAX_POSITIONS: u32 = 1 << 20;
const MAX_HEIGHT: u8 = 3;
pub const MAX_RANK: u8 = 7;
const HEADER: usize = 8;
const ENTRY: usize = 36;
pub const MAX_NODE_BYTES: usize = HEADER + ENTRY * FANOUT as usize + 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub hash: Address,
    pub positions: u32,
}

#[derive(Debug)]
pub struct Node {
    mode: Mode,
    height: u8,
    positions: u32,
    children: Vec<Edge>,
    boundaries: Option<Address>,
}

fn height(count: u32) -> u8 {
    let mut h = 0;
    while count > FANOUT.pow(h + 1) {
        h += 1;
    }
    h as u8
}

pub(super) fn positions(length: u64, mode: Mode) -> Result<u32> {
    let count = length.div_ceil(mode.capacity() as u64);
    ensure!(
        count <= u64::from(MAX_POSITIONS),
        "too many Merkle positions"
    );
    Ok(count as u32)
}

impl Node {
    pub fn joined(&self) -> bool {
        self.boundaries.is_some()
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn height(&self) -> u8 {
        self.height
    }
    pub fn positions(&self) -> u32 {
        self.positions
    }
    pub fn children(&self) -> &[Edge] {
        &self.children
    }

    /// Check a stored node in isolation. Membership still requires `root`
    /// or `branch` to verify minimal height or the authenticated parent span.
    pub fn decode(hash: Address, bytes: &[u8]) -> Result<Self> {
        ensure!(
            (HEADER..=MAX_NODE_BYTES).contains(&bytes.len()),
            "invalid manifest length"
        );
        ensure!(Address::of(bytes) == hash, "wrong manifest digest");
        let joined = match &bytes[..4] {
            b"TNM1" => false,
            b"TNC1" => true,
            _ => anyhow::bail!("unknown manifest format"),
        };
        let mode = match bytes[4] {
            0 => Mode::Small,
            1 => Mode::Large,
            _ => anyhow::bail!("unknown manifest block mode"),
        };
        let height = bytes[5];
        let count = usize::from(bytes[6]);
        ensure!(
            (if joined {
                (MAX_HEIGHT + 1..=MAX_RANK).contains(&height) && count >= 2
            } else {
                height <= MAX_HEIGHT
            }) && count <= FANOUT as usize
                && (height == 0 || count > 0)
                && bytes[7] == 0
                && bytes.len() == HEADER + count * ENTRY + usize::from(joined) * 32,
            "invalid manifest header"
        );
        let capacity = if joined {
            MAX_POSITIONS
        } else {
            FANOUT.pow(height.into())
        };
        let end = HEADER + count * ENTRY;
        let boundaries = if joined {
            Some(Address::from_bytes(bytes[end..].try_into()?))
        } else {
            None
        };
        let mut children = Vec::with_capacity(count);
        let mut positions = 0;
        for (i, entry) in bytes[HEADER..end].as_chunks::<ENTRY>().0.iter().enumerate() {
            let span = u32::from_be_bytes(entry[..4].try_into()?);
            ensure!(
                (1..=capacity).contains(&span) && (joined || i + 1 == count || span == capacity),
                "invalid manifest span"
            );
            // Each of at most 64 spans fits the 20-bit position budget.
            positions += span;
            ensure!(
                positions <= MAX_POSITIONS,
                "manifest exceeds position limit"
            );
            children.push(Edge {
                hash: Address::from_bytes(entry[4..].try_into()?),
                positions: span,
            });
        }
        Ok(Self {
            mode,
            height,
            positions,
            children,
            boundaries,
        })
    }

    pub fn root(hash: Address, bytes: &[u8]) -> Result<Self> {
        let node = Self::decode(hash, bytes)?;
        ensure!(
            node.joined() || height(node.positions) == node.height,
            "nonminimal manifest height"
        );
        Ok(node)
    }

    /// A short rightmost branch may have only one child at several levels.
    pub fn branch(&self, index: usize, bytes: &[u8]) -> Result<Self> {
        ensure!(
            self.height > 0 && index < self.children.len(),
            "expected manifest branch"
        );
        let edge = self.children[index];
        let node = if self.joined() {
            let child = Self::root(edge.hash, bytes)?;
            ensure!(child.height < self.height, "nondecreasing join rank");
            child
        } else {
            let child = Self::decode(edge.hash, bytes)?;
            ensure!(child.height + 1 == self.height, "wrong child height");
            child
        };
        ensure!(
            node.mode == self.mode && node.positions == edge.positions,
            "manifest branch disagrees with parent"
        );
        Ok(node)
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER + ENTRY * self.children.len());
        bytes.extend(if self.joined() { b"TNC1" } else { b"TNM1" });
        bytes.extend([
            u8::from(self.mode == Mode::Large),
            self.height,
            self.children.len() as u8,
            0,
        ]);
        for edge in &self.children {
            bytes.extend(edge.positions.to_be_bytes());
            bytes.extend(edge.hash.as_bytes());
        }
        if let Some(digest) = self.boundaries {
            bytes.extend(digest.as_bytes());
        }
        bytes
    }
}

struct Builder<'a> {
    source: &'a mut dyn Read,
    remaining: u64,
    mode: Mode,
    key: [u8; 32],
    buffer: Vec<u8>,
    put: &'a mut Put<'a>,
    stats: WriteStats,
}

impl Builder<'_> {
    fn write(&mut self, height: u8, positions: u32) -> Result<Address> {
        let mut node = Node {
            mode: self.mode,
            height,
            positions,
            children: vec![],
            boundaries: None,
        };
        let mut left = positions;
        while left > 0 {
            let span = left.min(FANOUT.pow(height.into()));
            let hash = if height == 0 {
                let size = self.remaining.min(self.buffer.len() as u64) as usize;
                self.source.read_exact(&mut self.buffer[..size])?;
                self.remaining -= size as u64;
                self.stats.data_blocks += 1;
                store(self.mode, &self.key, 0, &self.buffer[..size], self.put)?
            } else {
                self.write(height - 1, span)?
            };
            node.children.push(Edge {
                hash,
                positions: span,
            });
            left -= span;
        }
        let bytes = node.encode();
        let hash = Address::of(&bytes);
        (self.put)(hash, &bytes)?;
        self.stats.index_blocks += 1;
        Ok(hash)
    }
}

/// Emit objects bottom-up with one block buffer and one node per level.
/// Publish the returned root only after the source length check succeeds.
pub fn pack(
    mut source: impl Read,
    length: u64,
    mode: Mode,
    mut put: impl FnMut(Address, &[u8]) -> Result<()>,
) -> Result<(Share, WriteStats)> {
    let count = positions(length, mode)?;
    let key = crypto::random()?;
    let mut builder = Builder {
        source: &mut source,
        remaining: length,
        mode,
        key,
        buffer: vec![0; mode.capacity()],
        put: &mut put,
        stats: WriteStats::default(),
    };
    let root = builder.write(height(count), count)?;
    ensure!(
        builder.source.read(&mut [0])? == 0,
        "source longer than declared length"
    );
    Ok((Share { root, key }, builder.stats))
}

#[cfg(test)]
mod tests;
