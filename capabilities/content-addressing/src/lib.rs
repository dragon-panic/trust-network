//! Verified on-disk storage for indexed ciphertext.
use anyhow::{Context, Result, ensure};
use crypto::Address;
pub use layout::*;
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};
/// Local verified block storage used for staging and offline reads.
pub struct Blocks(PathBuf);
impl Blocks {
    pub fn at(path: &Path) -> Self {
        Self(path.to_owned())
    }
    pub fn put(&self, address: Address, bytes: &[u8]) -> Result<()> {
        Mode::from_size(bytes.len())?;
        ensure!(Address::of(bytes) == address, "wrong stored address");
        fs::create_dir_all(&self.0)?;
        let path = self.0.join(address.to_string());
        if path.try_exists()? {
            ensure!(self.get(address)? == bytes, "stored block conflict");
            return Ok(());
        }
        store::install_or_compare(&path, bytes)
    }
    pub fn contains(&self, address: Address) -> Result<bool> {
        Ok(self.0.join(address.to_string()).try_exists()?)
    }
    pub fn get(&self, address: Address) -> Result<Vec<u8>> {
        let file = File::open(self.0.join(address.to_string()))
            .with_context(|| format!("missing CAS block {address}"))?;
        let mut bytes = Vec::new();
        file.take(262145).read_to_end(&mut bytes)?;
        Mode::from_size(bytes.len())?;
        ensure!(
            Address::of(&bytes) == address,
            "wrong stored address {address}"
        );
        Ok(bytes)
    }
}
