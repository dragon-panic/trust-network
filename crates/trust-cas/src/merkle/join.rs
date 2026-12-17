//! Ordered concatenation with private, authenticated byte boundaries.
use super::*;
use crate::ReadStats;
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io::Write, ops::Range};

/// Release separately from the manifest. Knowing offsets need not confer keys.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boundaries {
    pub root: Address,
    salt: [u8; 32],
    lengths: Vec<u64>,
}

fn commitment(salt: &[u8; 32], lengths: &[u64]) -> Address {
    let mut bytes = b"archive/lengths/1".to_vec();
    bytes.extend(salt);
    for n in lengths {
        bytes.extend(n.to_be_bytes());
    }
    Address::of(&bytes)
}

impl Boundaries {
    fn check(&self, node: &Node, length: u64) -> Result<()> {
        ensure!(
            self.lengths.len() == node.children.len()
                && node.boundaries == Some(commitment(&self.salt, &self.lengths)),
            "wrong private boundaries"
        );
        let mut total = 0u64;
        for (&len, edge) in self.lengths.iter().zip(&node.children) {
            let capacity = node.mode.capacity() as u64;
            ensure!(
                (u64::from(edge.positions)..=u64::from(edge.positions) * capacity).contains(&len),
                "impossible child length"
            );
            total += len;
        }
        ensure!(total == length, "wrong joined length");
        Ok(())
    }
}

/// Combine nonempty streams without downloading their leaves. Each supplied
/// length must come from the publisher's private description of that child.
pub fn join(
    parts: &[(Address, u64)],
    mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    mut put: impl FnMut(Address, &[u8]) -> Result<()>,
) -> Result<Boundaries> {
    ensure!(
        (2..=FANOUT as usize).contains(&parts.len()),
        "invalid join width"
    );
    let mut children = Vec::new();
    let mut mode = None;
    let mut count = 0;
    let mut height = MAX_HEIGHT + 1;
    let mut length = 0u64;
    let mut lengths = vec![];
    for &(hash, n) in parts {
        let child = Node::root(hash, &fetch(hash)?)?;
        ensure!(
            child.positions > 0 && child.height < MAX_RANK,
            "invalid joined child"
        );
        ensure!(
            *mode.get_or_insert(child.mode) == child.mode,
            "mixed block modes"
        );
        if !child.joined() {
            ensure!(
                positions(n, child.mode)? == child.positions,
                "wrong stream length"
            );
        }
        height = height.max(child.height + 1);
        count += child.positions;
        ensure!(count <= MAX_POSITIONS, "too many joined positions");
        children.push(Edge {
            hash,
            positions: child.positions,
        });
        length = length.checked_add(n).context("joined length overflow")?;
        lengths.push(n);
    }
    let salt = crypto::random()?;
    let node = Node {
        mode: mode.context("missing block mode")?,
        height,
        positions: count,
        children,
        boundaries: Some(commitment(&salt, &lengths)),
    };
    let bytes = node.encode();
    let result = Boundaries {
        root: Address::of(&bytes),
        salt,
        lengths,
    };
    result.check(&node, length)?;
    put(result.root, &bytes)?;
    Ok(result)
}

/// Include only the authorized stream keys and necessary boundary openings.
/// The top root is checked against the signed edition by the SDK.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub root: Address,
    pub boundaries: Vec<Boundaries>,
    pub streams: Vec<Share>,
}

struct Reader<'a> {
    offsets: BTreeMap<Address, &'a Boundaries>,
    keys: BTreeMap<Address, &'a Share>,
    fetch: &'a mut dyn FnMut(Address) -> Result<Vec<u8>>,
    out: &'a mut dyn Write,
    stats: ReadStats,
}
impl Reader<'_> {
    fn visit(&mut self, hash: Address, node: &Node, length: u64, range: Range<u64>) -> Result<()> {
        if !node.joined() {
            let stream = self
                .keys
                .get(&hash)
                .with_context(|| format!("missing key for {hash}"))?;
            let stats = crate::read::read_tree(stream, node, length, range, self.fetch, self.out)?;
            self.stats.index_blocks += stats.index_blocks;
            self.stats.data_blocks += stats.data_blocks;
            self.stats.returned_bytes += stats.returned_bytes;
            return Ok(());
        }
        self.stats.index_blocks += 1;
        let offsets = *self
            .offsets
            .get(&hash)
            .with_context(|| format!("missing boundaries for {hash}"))?;
        offsets.check(node, length)?;
        let mut start = 0;
        for (index, &n) in offsets.lengths.iter().enumerate() {
            if start >= range.end {
                break;
            }
            let end = start + n;
            if end > range.start && !range.is_empty() {
                let child = node.children[index].hash;
                let data = (self.fetch)(child)
                    .with_context(|| format!("missing Merkle object {child}"))?;
                let next = node.branch(index, &data)?;
                self.visit(
                    child,
                    &next,
                    n,
                    range.start.saturating_sub(start)..range.end.min(end) - start,
                )?;
            }
            start = end;
        }
        Ok(())
    }
}

impl Material {
    pub fn read(
        &self,
        length: u64,
        range: Range<u64>,
        mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
        mut out: impl Write,
    ) -> Result<ReadStats> {
        ensure!(
            range.start <= range.end && range.end <= length,
            "range outside joined stream"
        );
        ensure!(
            self.boundaries.len() + self.streams.len() <= 4096,
            "too many reader entries"
        );
        let mut reader = Reader {
            offsets: self.boundaries.iter().map(|b| (b.root, b)).collect(),
            keys: self.streams.iter().map(|s| (s.root, s)).collect(),
            fetch: &mut fetch,
            out: &mut out,
            stats: ReadStats::default(),
        };
        ensure!(
            reader.offsets.len() == self.boundaries.len()
                && reader.keys.len() == self.streams.len(),
            "duplicate reader entries"
        );
        let data = (reader.fetch)(self.root)
            .with_context(|| format!("missing Merkle root {}", self.root))?;
        let node = Node::root(self.root, &data)?;
        ensure!(node.joined(), "expected concatenation");
        let expected = range.end - range.start;
        reader.visit(self.root, &node, length, range)?;
        ensure!(
            reader.stats.returned_bytes == expected,
            "truncated concatenation"
        );
        Ok(reader.stats)
    }
}
