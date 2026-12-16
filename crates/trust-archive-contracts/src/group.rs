//! Optional discovery hints. Each ciphertext address is still quoted and bought separately.
use anyhow::{Result, ensure};
use crypto::Address;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub id: Address,
    pub width: u8,
    pub hashes: Vec<Address>,
}

impl Group {
    pub fn new(width: u8, hashes: &[Address]) -> Result<Self> {
        let id = Self::key(width, hashes)?;
        Ok(Self {
            id,
            width,
            hashes: hashes.to_vec(),
        })
    }
    fn key(width: u8, hashes: &[Address]) -> Result<Address> {
        ensure!(
            matches!(width, 32 | 64) && (1..=usize::from(width)).contains(&hashes.len()),
            "invalid group length"
        );
        let mut input = b"archive/group/1".to_vec();
        input.extend([width, hashes.len() as u8]);
        for hash in hashes {
            input.extend(hash.as_bytes());
        }
        Ok(Address::of(&input))
    }
    pub fn check(&self) -> Result<()> {
        ensure!(
            self.id == Self::key(self.width, &self.hashes)?,
            "mismatched group"
        );
        Ok(())
    }
}

/// The signed Directory key binds width, count and hashes. Its publisher
/// identifies the supplier. Bit zero is the low bit of the first mask byte.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coverage {
    pub mask: Vec<u8>,
    pub offer: Address,
}

impl Coverage {
    pub fn new(
        group: &Group,
        offer: Address,
        mut has: impl FnMut(Address) -> bool,
    ) -> Result<Self> {
        group.check()?;
        let mut mask = vec![0u8; usize::from(group.width / 8)];
        for (i, &hash) in group.hashes.iter().enumerate() {
            if has(hash) {
                mask[i / 8] |= 1 << (i % 8);
            }
        }
        let coverage = Self { mask, offer };
        coverage.check(group)?;
        Ok(coverage)
    }

    pub fn check(&self, group: &Group) -> Result<()> {
        group.check()?;
        ensure!(
            self.mask.len() == usize::from(group.width / 8)
                && self.mask.iter().any(|byte| *byte != 0),
            "invalid coverage mask"
        );
        ensure!(
            (group.hashes.len()..usize::from(group.width)).all(|i| !self.includes(i)),
            "out-of-range coverage"
        );
        let mut positions = std::collections::BTreeMap::new();
        for (i, hash) in group.hashes.iter().enumerate() {
            let bit = self.includes(i);
            ensure!(
                positions.insert(hash, bit).is_none_or(|old| old == bit),
                "inconsistent repeated position"
            );
        }
        Ok(())
    }

    pub fn includes(&self, index: usize) -> bool {
        self.mask
            .get(index / 8)
            .is_some_and(|byte| byte & (1 << (index % 8)) != 0)
    }
}
