//! Coarse coverage of a linked ciphertext stream. The tracker needs only
//! the scoped digest, layout, supplier offer and masks.
use anyhow::{Context, Result, ensure};
use crypto::Address;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub fn resource_key(root: Address) -> Address {
    Address::of(&[b"archive/resource/1".as_slice(), root.as_bytes()].concat())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub blocks: u64,
    pub width: u8,
    pub double: bool,
}
impl Layout {
    fn ranges(self) -> Result<u64> {
        ensure!(
            matches!(self.width, 32 | 64) && self.blocks > 0,
            "invalid resource layout"
        );
        Ok(self.blocks.min(self.width.into()))
    }
    pub fn range(self, i: u64) -> Result<usize> {
        ensure!(i < self.blocks, "position outside resource");
        let n = u128::from(self.ranges()?);
        let product = u128::from(i).checked_mul(n).context("position overflow")?;
        Ok(usize::try_from(product / u128::from(self.blocks))?)
    }
    fn boundary(self, r: u64) -> Result<u64> {
        let product = u128::from(r)
            .checked_mul(self.blocks.into())
            .context("boundary overflow")?;
        Ok(u64::try_from(product.div_ceil(self.ranges()?.into()))?)
    }
}

/// One aligned index fragment, never a key or the plaintext length.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    pub root: Address,
    pub layout: Layout,
    pub first: u64,
    pub hashes: Vec<Address>,
}
impl Segment {
    pub fn check(&self) -> Result<()> {
        self.layout.ranges()?;
        ensure!(
            self.first.is_multiple_of(64)
                && self.first < self.layout.blocks
                && self.hashes.len() as u64 == (self.layout.blocks - self.first).min(64),
            "invalid resource segment"
        );
        Ok(())
    }
    pub fn reference(&self) -> Result<Address> {
        self.check()?;
        Ok(Address::of(&serde_json::to_vec(&(
            "archive/segment/1",
            self,
        ))?))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResourceMask {
    pub layout: Layout,
    pub presence: Vec<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub complete: Option<Vec<u8>>,
    pub offer: Address,
}

fn set(mask: &mut [u8], i: usize) {
    mask[i / 8] |= 1 << (i % 8);
}
fn get(mask: &[u8], i: usize) -> bool {
    mask.get(i / 8).is_some_and(|v| v & (1 << (i % 8)) != 0)
}

impl ResourceMask {
    /// Count positions, including distinct occurrences of the same hash.
    /// Unknown positions never count toward completeness.
    pub fn new(
        layout: Layout,
        offer: Address,
        held: impl IntoIterator<Item = u64>,
    ) -> Result<Option<Self>> {
        let ranges = layout.ranges()?;
        let mut counts = [0u64; 64];
        let mut seen = BTreeSet::new();
        for i in held {
            if seen.insert(i) {
                counts[layout.range(i)?] += 1;
            }
        }
        if seen.is_empty() {
            return Ok(None);
        }
        let size = usize::from(layout.width / 8);
        let mut ad = Self {
            layout,
            presence: vec![0; size],
            complete: layout.double.then(|| vec![0; size]),
            offer,
        };
        for r in 0..ranges {
            let i = r as usize;
            if counts[i] > 0 {
                set(&mut ad.presence, i);
                if let Some(complete) = &mut ad.complete
                    && counts[i] == layout.boundary(r + 1)? - layout.boundary(r)?
                {
                    set(complete, i);
                }
            }
        }
        Ok(Some(ad))
    }
    pub fn check(&self, expected: Layout) -> Result<()> {
        let n = expected.ranges()? as usize;
        let size = usize::from(expected.width / 8);
        ensure!(
            self.layout == expected
                && self.presence.len() == size
                && self.presence.iter().any(|v| *v != 0)
                && self.complete.as_ref().map(Vec::len) == expected.double.then_some(size)
                && (n..usize::from(expected.width)).all(|i| !get(&self.presence, i))
                && self.complete.as_ref().is_none_or(|mask| mask
                    .iter()
                    .zip(&self.presence)
                    .all(|(all, any)| all & !any == 0)),
            "invalid resource coverage"
        );
        Ok(())
    }
    pub fn status(&self, position: u64) -> Result<(bool, bool)> {
        self.check(self.layout)?;
        let bit = self.layout.range(position)?;
        Ok((
            get(&self.presence, bit),
            self.complete.as_ref().is_some_and(|mask| get(mask, bit)),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equal_presence_conceals_sparse_inventory_until_an_exact_check() -> Result<()> {
        let offer = Address::of(b"price");
        for width in [32, 64] {
            for double in [true, false] {
                let layout = Layout {
                    blocks: 4096,
                    width,
                    double,
                };
                let new =
                    |held: Vec<u64>| ResourceMask::new(layout, offer, held).map(Option::unwrap);
                let dense = new((0..4096).collect())?;
                let sparse = new((0..4096).step_by(64).collect())?;
                assert_eq!(dense.presence, sparse.presence);
                assert_eq!(dense.status(2)?, (true, double));
                assert_eq!(sparse.status(2)?, (true, false));
                let evicted = new((1..4096).collect())?;
                assert_eq!(evicted.status(0)?, (true, false));
                assert_eq!(evicted.status(4095)?, (true, double));
                assert!(ResourceMask::new(layout, offer, [])?.is_none());
            }
        }
        Ok(())
    }
    #[test]
    fn incomplete_ranges_and_unused_bits_are_checked() -> Result<()> {
        let layout = Layout {
            blocks: 3,
            width: 32,
            double: true,
        };
        let mut m = ResourceMask::new(layout, Address::of(b"x"), [1, 1])?.unwrap();
        assert_eq!(m.status(1)?, (true, true));
        m.complete.as_mut().unwrap()[0] |= 1;
        assert!(m.check(layout).is_err());
        m.presence[0] |= 9;
        assert!(m.check(layout).is_err());
        assert_eq!(
            Layout {
                blocks: u64::MAX,
                ..layout
            }
            .range(u64::MAX - 1)?,
            31
        );
        Ok(())
    }
}
