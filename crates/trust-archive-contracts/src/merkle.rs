//! A supplier traverses its own holdings. The reader checks stock reports
//! against independently authenticated paths. No query carries an address list.
use anyhow::{Context, Result, ensure};
use crypto::Address;
pub use layout::merkle::{MAX_NODE_BYTES, MAX_POSITIONS, Node};
use serde::{Deserialize, Serialize};

/// Apply tracker_key(primary, merkle_key(root)) at every destination.
pub fn merkle_key(root: Address) -> Address {
    Address::of(&[b"archive/merkle/1".as_slice(), root.as_bytes()].concat())
}

/// A live listing always implies possession of the root. Absence or loss of
/// the root requires withdrawal even if some physical leaves remain.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum RootOffer {
    MerkleV1(ManifestMask),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestPath {
    pub root: Address,
    pub path: Vec<u8>,
}

impl ManifestPath {
    pub fn root(root: Address) -> Self {
        Self { root, path: vec![] }
    }
    pub fn check(&self) -> Result<()> {
        ensure!(
            self.path.len() <= usize::from(layout::merkle::MAX_RANK)
                && self.path.iter().all(|&i| i < 64),
            "invalid manifest path"
        );
        Ok(())
    }
    pub fn resolve(&self, mut get: impl FnMut(Address) -> Result<Vec<u8>>) -> Result<VerifiedNode> {
        self.check()?;
        let mut hash = self.root;
        let mut node = Node::root(hash, &get(hash)?)?;
        let mut first = 0;
        for &i in &self.path {
            let index = usize::from(i);
            ensure!(
                node.height() > 0 && index < node.children().len(),
                "path outside manifest"
            );
            first += node.children()[..index]
                .iter()
                .map(|e| e.positions)
                .sum::<u32>();
            hash = node.children()[index].hash;
            node = node.branch(index, &get(hash)?)?;
        }
        Ok(VerifiedNode {
            path: self.clone(),
            hash,
            node,
            first,
        })
    }
}

/// A proof checked against a caller-selected root. Keep the path and node
/// together so a reply for another branch cannot supply the mask layout.
pub struct VerifiedNode {
    path: ManifestPath,
    hash: Address,
    first: u32,
    node: Node,
}

impl VerifiedNode {
    pub fn path(&self) -> &ManifestPath {
        &self.path
    }
    pub fn hash(&self) -> Address {
        self.hash
    }
    pub fn first(&self) -> u32 {
        self.first
    }
    pub fn node(&self) -> &Node {
        &self.node
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestMask {
    pub all_nodes: bool,
    pub presence: [u8; 8],
    pub complete: [u8; 8],
    pub offer: Address,
}

fn used(count: usize) -> u64 {
    u64::MAX.checked_shr((64 - count) as u32).unwrap_or(0)
}

impl ManifestMask {
    pub fn check(&self, node: &Node) -> Result<()> {
        let some = u64::from_le_bytes(self.presence);
        let all = u64::from_le_bytes(self.complete);
        let valid = used(node.children().len());
        ensure!(
            some & !valid == 0
                && all & !some == 0
                && (node.height() != 0 || (some == all && self.all_nodes))
                && (all != valid || self.all_nodes),
            "impossible manifest coverage"
        );
        for (i, edge) in node.children().iter().enumerate() {
            let bit = 1u64 << i;
            ensure!(
                edge.positions > 1 || (some & bit == all & bit),
                "inconsistent single position"
            );
        }
        Ok(())
    }
    pub fn entire(&self, node: &Node) -> Result<bool> {
        self.check(node)?;
        Ok(self.all_nodes && u64::from_le_bytes(self.complete) == used(node.children().len()))
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestStock {
    pub path: ManifestPath,
    pub node: Address,
    pub mask: ManifestMask,
}

impl ManifestStock {
    pub fn check(&self, expected: &VerifiedNode, offer: Address) -> Result<()> {
        ensure!(
            self.path == expected.path && self.node == expected.hash && self.mask.offer == offer,
            "unrelated manifest stock"
        );
        self.mask.check(&expected.node)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PositionRange {
    pub root: Address,
    pub first: u32,
    pub count: u8,
}

impl PositionRange {
    pub fn end(&self) -> Result<u32> {
        let end = self
            .first
            .checked_add(self.count.into())
            .context("range overflow")?;
        ensure!(
            (1..=64).contains(&self.count) && end <= MAX_POSITIONS,
            "invalid position range"
        );
        Ok(end)
    }

    /// Authenticate each intersecting node once. A missing path is an error
    /// even if an application happens to have a list of leaf hashes.
    pub fn resolve(
        &self,
        mut get: impl FnMut(Address) -> Result<Vec<u8>>,
    ) -> Result<VerifiedRange> {
        let end = self.end()?;
        let root = Node::root(self.root, &get(self.root)?)?;
        ensure!(end <= root.positions(), "range outside manifest");
        let mut hashes = vec![];
        self.collect(&root, 0, end, &mut get, &mut hashes)?;
        ensure!(
            hashes.len() == usize::from(self.count),
            "incomplete manifest range"
        );
        Ok(VerifiedRange {
            range: *self,
            hashes,
            size: root.mode().size(),
        })
    }

    fn collect(
        &self,
        node: &Node,
        mut start: u32,
        end: u32,
        get: &mut impl FnMut(Address) -> Result<Vec<u8>>,
        hashes: &mut Vec<Address>,
    ) -> Result<()> {
        for (index, edge) in node.children().iter().enumerate() {
            if start >= end {
                break;
            }
            if start + edge.positions > self.first {
                if node.height() == 0 {
                    hashes.push(edge.hash);
                } else {
                    let child = node.branch(index, &get(edge.hash)?)?;
                    self.collect(&child, start, end, get, hashes)?;
                }
            }
            start += edge.positions;
        }
        Ok(())
    }
}

pub struct VerifiedRange {
    range: PositionRange,
    hashes: Vec<Address>,
    size: usize,
}

impl VerifiedRange {
    pub fn range(&self) -> PositionRange {
        self.range
    }
    pub fn size(&self) -> usize {
        self.size
    }
    pub fn hashes(&self) -> &[Address] {
        &self.hashes
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RangeStock {
    pub range: PositionRange,
    pub offer: Address,
    pub held: Vec<Option<Address>>,
}
impl RangeStock {
    pub fn check(&self, expected: &VerifiedRange, offer: Address) -> Result<()> {
        ensure!(
            self.range == expected.range
                && self.offer == offer
                && self.held.len() == expected.hashes.len()
                && self
                    .held
                    .iter()
                    .zip(&expected.hashes)
                    .all(|(h, wanted)| h.is_none_or(|hash| hash == *wanted)),
            "unrelated range stock"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn reports_are_bound_to_the_requested_path_positions_and_offer() -> Result<()> {
        let mode = layout::Mode::Small;
        let bytes = vec![1; 64 * mode.capacity() + 1];
        let mut objects = BTreeMap::new();
        let (share, _) =
            layout::merkle::pack(&bytes[..], bytes.len() as u64, mode, |hash, bytes| {
                objects.insert(hash, bytes.to_vec());
                Ok(())
            })?;
        let root = share.root;
        let get = |h| Ok(objects[&h].clone());
        let path = ManifestPath::root(root);
        let parent = path.resolve(get)?;
        let tail = ManifestPath {
            root,
            path: vec![1],
        }
        .resolve(get)?;
        assert_eq!(tail.first(), 64);
        let offer = Address::of(b"offer");
        let mask = ManifestMask {
            all_nodes: true,
            presence: 3u64.to_le_bytes(),
            complete: 2u64.to_le_bytes(),
            offer,
        };
        let mut stock = ManifestStock {
            path,
            node: root,
            mask,
        };
        stock.check(&parent, offer)?;
        assert!(!stock.mask.entire(parent.node())?);
        assert!(stock.check(&tail, offer).is_err());
        assert!(stock.check(&parent, root).is_err());
        for (some, all, known) in [(1, 2, true), (4, 0, true), (3, 1, true), (3, 3, false)] {
            stock.mask.presence[0] = some;
            stock.mask.complete[0] = all;
            stock.mask.all_nodes = known;
            assert!(stock.check(&parent, offer).is_err());
        }
        let range = PositionRange {
            root,
            first: 63,
            count: 2,
        };
        let verified = range.resolve(get)?;
        let mut reply = RangeStock {
            range,
            offer,
            held: verified.hashes().iter().copied().map(Some).collect(),
        };
        reply.check(&verified, offer)?;
        reply.held.reverse();
        assert!(reply.check(&verified, offer).is_err());
        assert!(
            PositionRange {
                first: u32::MAX,
                ..range
            }
            .resolve(|_| panic!())
            .is_err()
        );
        assert!(
            PositionRange { count: 65, ..range }
                .resolve(|_| panic!())
                .is_err()
        );
        assert!(
            ManifestPath {
                root,
                path: vec![0; 8]
            }
            .resolve(|_| panic!())
            .is_err()
        );
        Ok(())
    }
}
