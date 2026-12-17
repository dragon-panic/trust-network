//! Project verified membership from current stock. Rebuilding the projection
//! also drops every stale ancestor of a missing or damaged object.
use super::*;
use inventory::merkle::{MAX_NODE_BYTES, Node};

/// Bound unsolicited scans independently of the codec's maximum stream size.
/// A caller can narrow a large request by supplying a deeper path.
const NODE_LIMIT: usize = 256;
const DATA_LIMIT: usize = 8192;
const BYTE_LIMIT: usize = 32 * 1024 * 1024;

/// A position is meaningful only with its root. This index is local to the
/// operator's selected roots and never grants permission to advertise them.
#[derive(Default)]
pub struct Memberships {
    pub roots: BTreeMap<Address, ManifestMask>,
    pub positions: BTreeMap<Address, BTreeMap<Address, Vec<u32>>>,
}

struct Scan<'a> {
    market: &'a Market<'a>,
    state: &'a State,
    now: u64,
    nodes: usize,
    positions: usize,
    bytes: usize,
    checked: BTreeMap<Address, Option<usize>>,
    members: BTreeMap<Address, Vec<u32>>,
    scope: Option<(Id, Address, bool)>,
    deadline: u64,
}

impl Scan<'_> {
    fn eligible(&mut self, hash: Address) -> bool {
        let Some((primary, root, provisioned)) = self.scope else {
            return true;
        };
        let mut through = 0;
        if provisioned {
            through = self.state.seed_end(hash);
            for a in self.state.agreements.values() {
                if a.receipt.is_some()
                    && a.live(self.now)
                    && a.quote.body.retention.block(hash).is_ok()
                {
                    through = through.max(a.quote.body.retention.through);
                }
            }
        }
        if self.state.trackers.get(&hash) == Some(&primary)
            && self.state.manifests.get(&hash) == Some(&root)
        {
            through = through.max(self.state.automatic[&hash]);
        }
        if through <= self.now {
            return false;
        }
        self.deadline = self.deadline.min(through);
        true
    }
    fn manifest(&mut self, hash: Address) -> Result<Vec<u8>> {
        ensure!(self.nodes < NODE_LIMIT, "manifest scan limit");
        self.nodes += 1;
        ensure!(self.eligible(hash), "ineligible manifest");
        let block = self
            .state
            .available(hash, self.now)
            .context("missing manifest")?;
        ensure!(block.bytes as usize <= MAX_NODE_BYTES, "oversized manifest");
        self.market.check(block)
    }

    fn held(&mut self, hash: Address, size: usize) -> bool {
        if self.positions >= DATA_LIMIT {
            return false;
        }
        self.positions += 1;
        if !self.eligible(hash) {
            return false;
        }
        if let Some(result) = self.checked.get(&hash) {
            return *result == Some(size);
        }
        let Some(block) = self.state.available(hash, self.now) else {
            return false;
        };
        if block.bytes as usize != size || self.bytes + size > BYTE_LIMIT {
            return false;
        }
        self.bytes += size;
        let result = self.market.check(block).ok().map(|b| b.len());
        self.checked.insert(hash, result);
        result == Some(size)
    }

    fn find(&mut self, node: &Node, hash: Address, indices: &mut Vec<u8>) -> bool {
        for (i, edge) in node.children().iter().enumerate() {
            indices.push(i as u8);
            if edge.hash == hash {
                return true;
            }
            if node.height() > 0
                && self.nodes < NODE_LIMIT
                && let Ok(bytes) = self.manifest(edge.hash)
                && let Ok(child) = node.branch(i, &bytes)
                && self.find(&child, hash, indices)
            {
                return true;
            }
            indices.pop();
        }
        false
    }

    fn coverage(&mut self, node: &Node, offer: Address, mut first: u32) -> Result<ManifestMask> {
        let (mut some, mut all) = (0u64, 0u64);
        let mut all_nodes = true;
        for (i, edge) in node.children().iter().enumerate() {
            let position = first;
            first += edge.positions;
            let (present, complete) = if node.height() == 0 {
                let held = self.held(edge.hash, node.mode().size());
                if held {
                    self.members.entry(edge.hash).or_default().push(position);
                }
                (held, held)
            } else {
                let Ok(child) = self
                    .manifest(edge.hash)
                    .and_then(|bytes| node.branch(i, &bytes))
                else {
                    all_nodes = false;
                    continue;
                };
                let mask = self.coverage(&child, offer, position)?;
                all_nodes &= mask.all_nodes;
                (mask.presence != [0; 8], mask.entire(&child)?)
            };
            if present {
                some |= 1 << i;
            }
            if complete {
                all |= 1 << i;
            }
        }
        let mask = ManifestMask {
            all_nodes,
            presence: some.to_le_bytes(),
            complete: all.to_le_bytes(),
            offer,
        };
        mask.check(node)?;
        Ok(mask)
    }
}

impl Market<'_> {
    fn scan<'a>(&'a self, state: &'a State, now: u64) -> Scan<'a> {
        Scan {
            market: self,
            state,
            now,
            nodes: 0,
            positions: 0,
            bytes: 0,
            checked: BTreeMap::new(),
            members: BTreeMap::new(),
            scope: None,
            deadline: u64::MAX,
        }
    }

    /// Rebuild selected root and reverse position indexes from one journal
    /// snapshot. A shared physical object needs only one integrity check.
    pub fn memberships(&self, roots: &[Address], now: u64) -> Result<Memberships> {
        ensure!(roots.len() <= 64, "too many roots in inventory scan");
        let state = self.stock()?;
        let mut scan = self.scan(&state, now);
        let mut index = Memberships::default();
        let offer = self.delivery_terms(now)?.offer;
        for &root in roots {
            if index.roots.contains_key(&root) {
                continue;
            }
            let Ok(bytes) = scan.manifest(root) else {
                continue;
            };
            let Ok(node) = Node::root(root, &bytes) else {
                continue;
            };
            let mask = scan.coverage(&node, offer, 0)?;
            for (hash, positions) in std::mem::take(&mut scan.members) {
                index
                    .positions
                    .entry(hash)
                    .or_default()
                    .insert(root, positions);
            }
            index.roots.insert(root, mask);
        }
        Ok(index)
    }

    /// Only explicit seed roots may advertise retained inventory. A cache
    /// fill contributes exclusively to the context and root of that purchase.
    pub fn tracked_manifests(
        &self,
        primary: Id,
        provisioned: &BTreeSet<Address>,
        now: u64,
    ) -> Result<BTreeMap<Address, (RootOffer, u64)>> {
        let state = self.stock()?;
        let mut roots = provisioned.clone();
        for (&hash, &root) in &state.manifests {
            if hash == root
                && state.trackers.get(&hash) == Some(&primary)
                && state.automatic[&hash] > now
            {
                roots.insert(root);
            }
        }
        let offer = self.delivery_terms(now)?.offer;
        let mut result = BTreeMap::new();
        for root in roots {
            let mut scan = self.scan(&state, now);
            scan.scope = Some((primary, root, provisioned.contains(&root)));
            let Ok(bytes) = scan.manifest(root) else {
                continue;
            };
            let Ok(node) = Node::root(root, &bytes) else {
                continue;
            };
            let mask = scan.coverage(&node, offer, 0)?;
            result.insert(root, (RootOffer::MerkleV1(mask), scan.deadline));
        }
        Ok(result)
    }

    /// A tracked miss must be the approved root itself or reachable from
    /// it via locally verified nodes. Never trust a customer-supplied list.
    pub fn trail(
        &self,
        root: Address,
        hash: Address,
        now: u64,
    ) -> Result<Vec<(VerifiedNode, usize)>> {
        if root == hash {
            return Ok(Vec::new());
        }
        let state = self.stock()?;
        let mut scan = self.scan(&state, now);
        let node = Node::root(root, &scan.manifest(root)?)?;
        let mut indices = vec![];
        ensure!(
            scan.find(&node, hash, &mut indices),
            "missing authenticated path to {hash}"
        );
        let mut path = ManifestPath::root(root);
        let mut trail = vec![];
        for i in indices {
            trail.push((path.resolve(|h| scan.manifest(h))?, usize::from(i)));
            path.path.push(i);
        }
        Ok(trail)
    }

    pub fn manifest_stock(&self, path: &ManifestPath, now: u64) -> Result<Option<ManifestStock>> {
        path.check()?;
        let state = self.stock()?;
        let mut scan = self.scan(&state, now);
        let Ok(verified) = path.resolve(|hash| scan.manifest(hash)) else {
            return Ok(None);
        };
        let mask = scan.coverage(
            verified.node(),
            self.delivery_terms(now)?.offer,
            verified.first(),
        )?;
        Ok(Some(ManifestStock {
            path: path.clone(),
            node: verified.hash(),
            mask,
        }))
    }

    pub fn range_stock(&self, range: PositionRange, now: u64) -> Result<Option<RangeStock>> {
        range.end()?;
        let state = self.stock()?;
        let mut scan = self.scan(&state, now);
        let Ok(expected) = range.resolve(|hash| scan.manifest(hash)) else {
            return Ok(None);
        };
        let held = expected
            .hashes()
            .iter()
            .map(|&hash| scan.held(hash, expected.size()).then_some(hash))
            .collect();
        Ok(Some(RangeStock {
            range,
            offer: self.delivery_terms(now)?.offer,
            held,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Home;
    use super::*;

    fn page(hashes: &[Address]) -> Vec<u8> {
        let mut data = b"TNM1\0\0\0\0".to_vec();
        data[6] = hashes.len() as u8;
        for hash in hashes {
            data.extend(1u32.to_be_bytes());
            data.extend(hash.as_bytes());
        }
        data
    }

    #[test]
    fn shared_positions_are_rebuilt_and_disappear_together() -> Result<()> {
        let home = Home::new()?;
        let wallet = Wallet::new()?;
        let m = Market::at(&home.0, &wallet, 8192);
        let block = [42u8; 4096];
        let h = Address::of(&block);
        let nodes = [page(&[h]), page(&[h, h]), page(&[])];
        let roots = nodes.each_ref().map(|b| Address::of(b));
        for (root, bytes) in roots.iter().zip(&nodes) {
            m.cache(*root, bytes, 100, 1)?;
        }
        let before = m.memberships(&roots, 1)?;
        for (i, root) in roots.iter().enumerate() {
            let mask = before.roots[root];
            assert!(mask.all_nodes);
            assert_eq!(mask.entire(&Node::root(*root, &nodes[i])?)?, i == 2);
        }
        m.cache(h, &block, 10, 2)?;
        let full = m.memberships(&roots, 3)?;
        assert_eq!(full.positions[&h][&roots[0]], [0]);
        assert_eq!(full.positions[&h][&roots[1]], [0, 1]);
        assert_eq!(full.roots[&roots[1]].complete[0], 3);
        assert!(m.memberships(&roots, 10)?.positions.is_empty());
        fs::write(m.blob(h), b"damaged")?;
        let cleared = m.memberships(&roots, 4)?;
        assert!(cleared.positions.is_empty());
        assert_eq!(cleared.roots, before.roots);
        assert!(m.memberships(&roots, 100)?.roots.is_empty());
        Ok(())
    }
}
