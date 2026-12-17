use super::{
    Mode, Share,
    block::{self, Opened},
};
use anyhow::{Context, Result, ensure};
use crypto::Address;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, io::Write, ops::Range};

type Fetch<'a> = dyn FnMut(Address) -> Result<Vec<u8>> + 'a;
#[derive(Default, Serialize, Deserialize)]
pub struct ReadStats {
    pub index_blocks: u64,
    pub data_blocks: u64,
    pub returned_bytes: u64,
}

struct Pages {
    mode: Mode,
    key: [u8; 32],
    bytes: Vec<u8>,
    at: usize,
    next: Option<Address>,
    seen: HashSet<Address>,
}
impl Pages {
    fn start(root: Address, key: [u8; 32], page: Opened) -> Result<Self> {
        let mut pages = Self {
            mode: page.mode,
            key,
            bytes: Vec::new(),
            at: 0,
            next: None,
            seen: HashSet::from([root]),
        };
        pages.install(page)?;
        Ok(pages)
    }
    fn install(&mut self, page: Opened) -> Result<()> {
        ensure!(page.mode == self.mode, "index page changed stored size");
        let bytes = page.payload;
        let (at, next) = match bytes.first() {
            Some(0) if bytes.len() > 1 => (1, None),
            Some(1) if bytes.len() == self.mode.capacity() => {
                (33, Some(Address::from_bytes(bytes[1..33].try_into()?)))
            }
            _ => anyhow::bail!("invalid CAS page flag or fragment length"),
        };
        self.bytes = bytes;
        self.at = at;
        self.next = next;
        Ok(())
    }
    fn ready(&mut self, fetch: &mut Fetch<'_>, stats: &mut ReadStats) -> Result<()> {
        if self.at == self.bytes.len() {
            let address = self.next.context("truncated CAS index")?;
            ensure!(
                self.seen.len() < 1_000_000,
                "index exceeds reader page limit"
            );
            ensure!(self.seen.insert(address), "repeated CAS index page");
            let page = block::open(address, &self.key, &fetch(address)?)?;
            ensure!(page.kind == 3, "expected continuation page");
            self.install(page)?;
            stats.index_blocks += 1;
        }
        Ok(())
    }
    fn take<const N: usize>(
        &mut self,
        fetch: &mut Fetch<'_>,
        stats: &mut ReadStats,
    ) -> Result<[u8; N]> {
        let mut result = [0; N];
        let mut filled = 0;
        while filled < N {
            self.ready(fetch, stats)?;
            let n = (N - filled).min(self.bytes.len() - self.at);
            result[filled..filled + n].copy_from_slice(&self.bytes[self.at..self.at + n]);
            self.at += n;
            filled += n;
        }
        Ok(result)
    }
    fn skip(&mut self, mut n: u64, fetch: &mut Fetch<'_>, stats: &mut ReadStats) -> Result<()> {
        while n > 0 {
            self.ready(fetch, stats)?;
            let step = n.min((self.bytes.len() - self.at) as u64);
            self.at += step as usize;
            n -= step;
        }
        Ok(())
    }
    fn check_remaining(&self, remaining: u64) -> Result<()> {
        let available = (self.bytes.len() - self.at) as u64;
        ensure!(
            if self.next.is_some() {
                remaining > available
            } else {
                remaining == available
            },
            "inconsistent CAS index length"
        );
        Ok(())
    }
}

type Describe<'a> = dyn FnMut(Address, u64, u64, &[Address]) -> Result<()> + 'a;
type Prefetch<'a> = dyn FnMut(&[Address]) -> Result<()> + 'a;
struct Reader<'a> {
    prefetch: Option<&'a mut Prefetch<'a>>,
    group: Option<(u8, &'a mut Describe<'a>)>,
    fetch: &'a mut Fetch<'a>,
    out: &'a mut dyn Write,
    stats: ReadStats,
    ancestors: HashSet<Address>,
}
impl Reader<'_> {
    fn object(
        &mut self,
        share: &Share,
        selection: Option<Range<u64>>,
        expected: Option<u64>,
    ) -> Result<()> {
        ensure!(
            self.ancestors.len() < 64 && self.ancestors.insert(share.root),
            "cyclic or too deeply nested CAS share"
        );
        let opened = block::open(share.root, &share.key, &(self.fetch)(share.root)?)?;
        self.stats.index_blocks += 1;
        let mode = opened.mode;
        let kind = opened.kind;
        ensure!(matches!(kind, 1 | 2 | 4), "invalid CAS root kind");
        let mut pages = if kind == 1 {
            Pages {
                mode,
                key: share.key,
                bytes: opened.payload,
                at: 0,
                next: None,
                seen: HashSet::new(),
            }
        } else {
            Pages::start(share.root, share.key, opened)?
        };
        let length = u64::from_be_bytes(pages.take(self.fetch, &mut self.stats)?);
        let metadata = u64::from_be_bytes(pages.take(self.fetch, &mut self.stats)?);
        ensure!(
            expected.is_none_or(|v| v == length),
            "child length differs from its authenticated root"
        );
        let range = selection.unwrap_or(0..length);
        ensure!(
            range.start <= range.end && range.end <= length,
            "range outside CAS object"
        );
        match kind {
            1 => {
                pages.check_remaining(
                    metadata
                        .checked_add(length)
                        .context("inline length overflow")?,
                )?;
                let start = pages.at + metadata as usize;
                self.out.write_all(
                    &pages.bytes[start + range.start as usize..start + range.end as usize],
                )?;
                self.stats.returned_bytes += range.end - range.start;
            }
            2 => {
                let capacity = mode.capacity() as u64;
                let count = length.div_ceil(capacity);
                let address_bytes = count.checked_mul(32).context("index size overflow")?;
                pages.check_remaining(
                    metadata
                        .checked_add(address_bytes)
                        .context("index length overflow")?,
                )?;
                pages.skip(metadata, self.fetch, &mut self.stats)?;
                pages.check_remaining(address_bytes)?;
                if !range.is_empty() {
                    let first = range.start / capacity;
                    let last = range.end.div_ceil(capacity);
                    let window = if self.prefetch.is_some() { 4 } else { 1 };
                    // Index lookahead is independent of the data transfer window.
                    // Align each child to its own authenticated position zero.
                    let width = self.group.as_ref().map_or(window, |(n, _)| usize::from(*n));
                    let start = if self.group.is_some() {
                        first / width as u64 * width as u64
                    } else {
                        first
                    };
                    pages.skip(start * 32, self.fetch, &mut self.stats)?;
                    for base in (start..last).step_by(width) {
                        let limit = if self.group.is_some() { count } else { last };
                        let end = (base + width as u64).min(limit);
                        let mut addresses = Vec::with_capacity(width);
                        for i in base..end {
                            addresses.push(Address::from_bytes(
                                pages.take(self.fetch, &mut self.stats)?,
                            ));
                            pages.check_remaining((count - i - 1) * 32)?;
                        }
                        if let Some((_, describe)) = &mut self.group {
                            describe(share.root, count, base, &addresses)?;
                        }
                        let from = first.max(base);
                        let wanted =
                            &addresses[(from - base) as usize..(last.min(end) - base) as usize];
                        let mut position = from;
                        for batch in wanted.chunks(window) {
                            if let Some(prefetch) = &mut self.prefetch {
                                prefetch(batch)?;
                            }
                            for &address in batch {
                                let i = position;
                                position += 1;
                                let data =
                                    block::open(address, &share.key, &(self.fetch)(address)?)?;
                                let offset = i * capacity;
                                ensure!(
                                    data.mode == mode
                                        && data.kind == 0
                                        && data.payload.len() as u64
                                            == (length - offset).min(capacity),
                                    "unexpected CAS data kind, size or length"
                                );
                                let a = range.start.saturating_sub(offset) as usize;
                                let b = (range.end - offset).min(capacity) as usize;
                                self.out.write_all(&data.payload[a..b])?;
                                self.stats.data_blocks += 1;
                                self.stats.returned_bytes += (b - a) as u64;
                            }
                        }
                    }
                }
            }
            4 => {
                pages.skip(metadata, self.fetch, &mut self.stats)?;
                let count = u64::from_be_bytes(pages.take(self.fetch, &mut self.stats)?);
                pages.check_remaining(
                    count
                        .checked_mul(72)
                        .context("child list length overflow")?,
                )?;
                let full = range == (0..length);
                let mut offset = 0u64;
                for i in 0..count {
                    let root = Address::from_bytes(pages.take(self.fetch, &mut self.stats)?);
                    let key = pages.take(self.fetch, &mut self.stats)?;
                    let n = u64::from_be_bytes(pages.take(self.fetch, &mut self.stats)?);
                    let end = offset.checked_add(n).context("composite length overflow")?;
                    ensure!(end <= length, "child exceeds parent length");
                    pages.check_remaining((count - i - 1) * 72)?;
                    if full
                        || (range.start < end && offset < range.end && n > 0 && !range.is_empty())
                    {
                        let within =
                            range.start.saturating_sub(offset)..range.end.min(end) - offset;
                        self.object(&Share { root, key }, Some(within), Some(n))?;
                    }
                    offset = end;
                }
                ensure!(
                    offset == length,
                    "child lengths differ from composite length"
                );
            }
            _ => unreachable!(),
        }
        self.ancestors.remove(&share.root);
        Ok(())
    }
}

pub fn read(
    share: &Share,
    range: Option<Range<u64>>,
    mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    mut out: impl Write,
) -> Result<ReadStats> {
    read_object(share, range, None, &mut fetch, None, None, &mut out)
}

pub fn read_child(
    child: &super::Child,
    range: Range<u64>,
    mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    mut out: impl Write,
) -> Result<ReadStats> {
    read_object(
        &child.share,
        Some(range),
        Some(child.logical_bytes),
        &mut fetch,
        None,
        None,
        &mut out,
    )
}

/// The swarm client prepares up to four ordered data addresses before they are opened.
pub fn read_child_batched(
    child: &super::Child,
    range: Range<u64>,
    mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    mut prepare: impl FnMut(&[Address]) -> Result<()>,
    mut out: impl Write,
) -> Result<ReadStats> {
    read_object(
        &child.share,
        Some(range),
        Some(child.logical_bytes),
        &mut fetch,
        Some(&mut prepare),
        None,
        &mut out,
    )
}

/// Describe the authenticated addresses of each touched group once. No keys
/// or index metadata are passed to the supplier. Only requested data enters
/// the ordinary four-block preparation window.
pub fn read_child_grouped(
    child: &super::Child,
    range: Range<u64>,
    width: u8,
    mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    mut describe: impl FnMut(&[Address]) -> Result<()>,
    mut prepare: impl FnMut(&[Address]) -> Result<()>,
    mut out: impl Write,
) -> Result<ReadStats> {
    ensure!(matches!(width, 32 | 64), "invalid group width");
    read_object(
        &child.share,
        Some(range),
        Some(child.logical_bytes),
        &mut fetch,
        Some(&mut prepare),
        Some((width, &mut |_, _, _, addresses| describe(addresses))),
        &mut out,
    )
}

/// Link each touched fragment to its authenticated ciphertext root.
/// Counts refer to data positions within one child, excluding index pages.
pub fn read_child_linked(
    child: &super::Child,
    range: Range<u64>,
    mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    mut describe: impl FnMut(Address, u64, u64, &[Address]) -> Result<()>,
    mut prepare: impl FnMut(&[Address]) -> Result<()>,
    mut out: impl Write,
) -> Result<ReadStats> {
    read_object(
        &child.share,
        Some(range),
        Some(child.logical_bytes),
        &mut fetch,
        Some(&mut prepare),
        Some((64, &mut describe)),
        &mut out,
    )
}

fn read_object<'a>(
    share: &Share,
    range: Option<Range<u64>>,
    expected: Option<u64>,
    fetch: &'a mut Fetch<'a>,
    prefetch: Option<&'a mut Prefetch<'a>>,
    group: Option<(u8, &'a mut Describe<'a>)>,
    out: &'a mut dyn Write,
) -> Result<ReadStats> {
    let mut reader = Reader {
        prefetch,
        group,
        fetch,
        out,
        stats: ReadStats::default(),
        ancestors: HashSet::new(),
    };
    reader.object(share, range, expected)?;
    Ok(reader.stats)
}

struct MerkleReader<'a> {
    share: &'a Share,
    length: u64,
    range: Range<u64>,
    fetch: &'a mut Fetch<'a>,
    out: &'a mut dyn Write,
    stats: ReadStats,
}

impl MerkleReader<'_> {
    fn visit(&mut self, node: &super::merkle::Node, mut start: u64) -> Result<()> {
        self.stats.index_blocks += 1;
        let capacity = node.mode().capacity() as u64;
        for (index, edge) in node.children().iter().enumerate() {
            if start >= self.range.end {
                break;
            }
            // The position and block limits keep the entire address space below 2^38 bytes.
            let end = (start + capacity * u64::from(edge.positions)).min(self.length);
            if end > self.range.start {
                let hash = edge.hash;
                let bytes =
                    (self.fetch)(hash).with_context(|| format!("missing Merkle object {hash}"))?;
                if node.height() > 0 {
                    // Strictly decreasing authenticated heights rule out cycles. Two
                    // sibling edges may still use exactly the same immutable bytes.
                    let child = node.branch(index, &bytes)?;
                    self.visit(&child, start)?;
                } else {
                    ensure!(bytes.len() == node.mode().size(), "wrong Merkle leaf size");
                    let leaf = block::open(hash, &self.share.key, &bytes)?;
                    ensure!(
                        leaf.kind == 0 && leaf.payload.len() as u64 == end - start,
                        "wrong Merkle leaf kind or length"
                    );
                    let from = self.range.start.saturating_sub(start) as usize;
                    let to = (self.range.end.min(end) - start) as usize;
                    self.out.write_all(&leaf.payload[from..to])?;
                    self.stats.data_blocks += 1;
                    self.stats.returned_bytes += (to - from) as u64;
                }
            }
            start = end;
        }
        Ok(())
    }
}

/// Verify every visited edge and decrypt only the requested leaves. A complete
/// publisher commitment additionally requires checking the logical digest.
pub fn read_merkle(
    share: &Share,
    length: u64,
    range: Range<u64>,
    mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    mut out: impl Write,
) -> Result<ReadStats> {
    ensure!(
        range.start <= range.end && range.end <= length,
        "range outside Merkle stream"
    );
    let root = share.root;
    let bytes = fetch(root).with_context(|| format!("missing Merkle root {root}"))?;
    let node = super::merkle::Node::root(root, &bytes)?;
    read_tree(share, &node, length, range, &mut fetch, &mut out)
}

pub(crate) fn read_tree(
    share: &Share,
    node: &super::merkle::Node,
    length: u64,
    range: Range<u64>,
    fetch: &mut dyn FnMut(Address) -> Result<Vec<u8>>,
    out: &mut dyn Write,
) -> Result<ReadStats> {
    ensure!(!node.joined(), "expected stream boundaries");
    ensure!(
        super::merkle::positions(length, node.mode())? == node.positions(),
        "manifest span disagrees with length"
    );
    let expected = range.end - range.start;
    let mut reader = MerkleReader {
        share,
        length,
        range,
        fetch,
        out,
        stats: ReadStats::default(),
    };
    if expected != 0 {
        reader.visit(node, 0)?;
    } else {
        reader.stats.index_blocks = 1;
    }
    ensure!(
        reader.stats.returned_bytes == expected,
        "truncated Merkle stream"
    );
    Ok(reader.stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Child, compose, pack};
    use std::collections::HashMap;

    #[test]
    fn grouped_seek_keeps_duplicate_positions_across_index_pages() -> Result<()> {
        let mode = Mode::Small;
        let capacity = mode.capacity();
        let key = [18; 32];
        let mut blobs = HashMap::new();
        let mut index = crate::spool()?;
        let length = 131 * capacity;
        crate::header(length as u64, b"", &mut index)?;
        let mut addresses = vec![];
        let mut original = vec![];
        for i in 0..131u8 {
            let value = if i == 127 { 123 } else { i };
            let data = vec![value; capacity];
            let hash: Address = if i == 127 {
                addresses[123]
            } else {
                let bytes = block::seal(mode, &key, 0, &data)?;
                let hash = Address::of(&bytes);
                blobs.insert(hash, bytes);
                hash
            };
            index.write_all(hash.as_bytes())?;
            addresses.push(hash);
            original.extend(data);
        }
        let root = crate::pages(
            mode,
            &key,
            2,
            index,
            &mut |hash, data| {
                blobs.insert(hash, data.to_vec());
                Ok(())
            },
            &mut crate::WriteStats::default(),
        )?;
        let child = Child {
            share: Share { root, key },
            logical_bytes: length as u64,
        };
        let mut offsets = vec![];
        read_child_linked(
            &child,
            (123 * capacity) as u64..length as u64,
            |h| Ok(blobs[&h].clone()),
            |id, count, first, hashes| {
                assert_eq!((id, count), (root, 131));
                assert_eq!(
                    hashes,
                    &addresses[first as usize..first as usize + hashes.len()]
                );
                offsets.push(first);
                Ok(())
            },
            |_| Ok(()),
            std::io::sink(),
        )?;
        assert_eq!(offsets, [64, 128]);
        for width in [32, 64] {
            let start = 123 * capacity + 11;
            let end = 129 * capacity + 9;
            let mut groups = vec![];
            let mut wanted = vec![];
            let mut data = vec![];
            let stats = read_child_grouped(
                &child,
                start as u64..end as u64,
                width,
                |h| Ok(blobs[&h].clone()),
                |hashes| {
                    groups.push(hashes.to_vec());
                    Ok(())
                },
                |batch| {
                    assert!(batch.len() <= 4);
                    wanted.extend_from_slice(batch);
                    Ok(())
                },
                &mut data,
            )?;
            assert_eq!(
                groups,
                [
                    addresses[128 - width as usize..128].to_vec(),
                    addresses[128..].to_vec()
                ]
            );
            assert_eq!(wanted, addresses[123..130]);
            assert_eq!((stats.index_blocks, stats.data_blocks), (2, 7));
            assert_eq!(data, original[start..end]);
        }
        Ok(())
    }

    #[test]
    fn integrity_and_declared_lengths_are_checked() -> Result<()> {
        let mode = Mode::Small;
        let key = [1; 32];
        let stored = block::seal(mode, &key, 1, &[0; 16])?;
        let root = Address::of(&stored);
        let share = Share { root, key };
        let mut changed = stored.clone();
        changed[100] ^= 1;
        assert!(read(&share, None, |_| Ok(changed.clone()), std::io::sink()).is_err());
        assert!(
            read(
                &Share { root, key: [2; 32] },
                None,
                |_| Ok(stored.clone()),
                std::io::sink()
            )
            .is_err()
        );
        assert!(
            read(
                &share,
                None,
                |_| Ok(stored[..200].to_vec()),
                std::io::sink()
            )
            .is_err()
        );
        let mut bad = vec![0; 17];
        bad[8..16].copy_from_slice(&u64::MAX.to_be_bytes());
        let malformed = block::seal(mode, &key, 2, &bad)?;
        assert!(
            read(
                &Share {
                    root: Address::of(&malformed),
                    key
                },
                None,
                |_| Ok(malformed.clone()),
                std::io::sink()
            )
            .is_err()
        );

        let mut blocks = HashMap::new();
        let (child, _) = pack(&b"a"[..], 1, &[], mode, |a, b| {
            blocks.insert(a, b.to_vec());
            Ok(())
        })?;
        let (parent, _) = compose(
            &[Child {
                share: child,
                logical_bytes: 2,
            }],
            &[],
            mode,
            |a, b| {
                blocks.insert(a, b.to_vec());
                Ok(())
            },
        )?;
        assert!(read(&parent, None, |a| Ok(blocks[&a].clone()), std::io::sink()).is_err());
        Ok(())
    }

    #[test]
    fn refuses_a_revisited_index_page_before_fetch() -> Result<()> {
        let address = Address::of(b"page");
        let mut payload = vec![0; Mode::Small.capacity()];
        payload[0] = 1;
        payload[1..33].copy_from_slice(address.as_bytes());
        let mut pages = Pages::start(
            address,
            [0; 32],
            Opened {
                mode: Mode::Small,
                kind: 2,
                payload,
            },
        )?;
        pages.at = pages.bytes.len();
        let error = pages
            .ready(
                &mut |_| panic!("repeated page fetched"),
                &mut ReadStats::default(),
            )
            .unwrap_err();
        assert!(error.to_string().contains("repeated"));
        Ok(())
    }
}
