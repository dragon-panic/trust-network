//! Kerux indexed CAS objects. Providers need only the stored bytes and their address.
use crate::crypto::{self, Address, Id};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

mod block;
mod read;
pub use read::{ReadStats, read, read_child, read_child_batched};

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Mode {
    Small,
    Large,
}
impl Mode {
    pub fn size(self) -> usize {
        match self {
            Self::Small => 4096,
            Self::Large => 262144,
        }
    }
    fn capacity(self) -> usize {
        self.size() - 45
    }
    fn from_size(n: usize) -> Result<Self> {
        match n {
            4096 => Ok(Self::Small),
            262144 => Ok(Self::Large),
            _ => bail!("invalid CAS stored size"),
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Share {
    pub root: Address,
    key: [u8; 32],
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Child {
    pub share: Share,
    pub logical_bytes: u64,
}
#[derive(Default, Serialize, Deserialize)]
pub struct WriteStats {
    pub data_blocks: u64,
    pub index_blocks: u64,
    pub spooled_index_bytes: u64,
}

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
        crate::sharing::install_or_compare(&path, bytes)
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

type Put<'a> = dyn FnMut(Address, &[u8]) -> Result<()> + 'a;
fn store(
    mode: Mode,
    key: &[u8; 32],
    kind: u8,
    payload: &[u8],
    put: &mut Put<'_>,
) -> Result<Address> {
    let block = block::seal(mode, key, kind, payload)?;
    let address = Address::of(&block);
    put(address, &block)?;
    Ok(address)
}

fn spool() -> Result<File> {
    let path = std::env::temp_dir().join(format!("kerux-index-{}", Id::new()?));
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    fs::remove_file(path)?;
    Ok(file)
}
fn header(length: u64, metadata: &[u8], mut out: impl Write) -> Result<()> {
    out.write_all(&length.to_be_bytes())?;
    out.write_all(&u64::try_from(metadata.len())?.to_be_bytes())?;
    out.write_all(metadata)?;
    Ok(())
}

fn pages(
    mode: Mode,
    key: &[u8; 32],
    kind: u8,
    mut index: File,
    put: &mut Put<'_>,
    stats: &mut WriteStats,
) -> Result<Address> {
    let length = index.stream_position()?;
    stats.spooled_index_bytes = length;
    let final_capacity = (mode.capacity() - 1) as u64;
    let earlier_capacity = final_capacity - 32;
    let preceding = length
        .saturating_sub(final_capacity)
        .div_ceil(earlier_capacity);
    let mut next: Option<Address> = None;
    for page in (0..=preceding).rev() {
        let offset = page * earlier_capacity;
        index.seek(SeekFrom::Start(offset))?;
        let mut payload = Vec::with_capacity(mode.capacity());
        let size = if let Some(address) = next {
            payload.push(1);
            payload.extend(address.as_bytes());
            earlier_capacity
        } else {
            payload.push(0);
            length - offset
        };
        let prefix = payload.len();
        payload.resize(prefix + usize::try_from(size)?, 0);
        index.read_exact(&mut payload[prefix..])?;
        next = Some(store(
            mode,
            key,
            if page == 0 { kind } else { 3 },
            &payload,
            put,
        )?);
        stats.index_blocks += 1;
    }
    next.context("empty index")
}

pub fn pack(
    mut source: impl Read,
    length: u64,
    metadata: &[u8],
    mode: Mode,
    mut put: impl FnMut(Address, &[u8]) -> Result<()>,
) -> Result<(Share, WriteStats)> {
    let key = crypto::random()?;
    let mut stats = WriteStats::default();
    let total = length
        .checked_add(metadata.len() as u64)
        .and_then(|v| v.checked_add(16))
        .context("file length overflow")?;
    let root = if total <= mode.capacity() as u64 {
        let mut inline = Vec::with_capacity(total as usize);
        header(length, metadata, &mut inline)?;
        let prefix = inline.len();
        inline.resize(total as usize, 0);
        source.read_exact(&mut inline[prefix..])?;
        stats.index_blocks = 1;
        store(mode, &key, 1, &inline, &mut put)?
    } else {
        let mut index = spool()?;
        header(length, metadata, &mut index)?;
        let mut left = length;
        let mut buf = vec![0; mode.capacity()];
        while left > 0 {
            let n = left.min(buf.len() as u64) as usize;
            source.read_exact(&mut buf[..n])?;
            index.write_all(store(mode, &key, 0, &buf[..n], &mut put)?.as_bytes())?;
            left -= n as u64;
            stats.data_blocks += 1;
        }
        pages(mode, &key, 2, index, &mut put, &mut stats)?
    };
    ensure!(
        source.read(&mut [0])? == 0,
        "source longer than declared length"
    );
    Ok((Share { root, key }, stats))
}

pub fn compose(
    children: &[Child],
    metadata: &[u8],
    mode: Mode,
    mut put: impl FnMut(Address, &[u8]) -> Result<()>,
) -> Result<(Share, WriteStats)> {
    let length = children.iter().try_fold(0u64, |sum, c| {
        sum.checked_add(c.logical_bytes)
            .context("composite length overflow")
    })?;
    let key = crypto::random()?;
    let mut stats = WriteStats::default();
    let mut index = spool()?;
    header(length, metadata, &mut index)?;
    index.write_all(&(children.len() as u64).to_be_bytes())?;
    for child in children {
        index.write_all(child.share.root.as_bytes())?;
        index.write_all(&child.share.key)?;
        index.write_all(&child.logical_bytes.to_be_bytes())?;
    }
    let root = pages(mode, &key, 4, index, &mut put, &mut stats)?;
    Ok((Share { root, key }, stats))
}
