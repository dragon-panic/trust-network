//! Disposable read models. The journal remains the only commit point. A
//! projection names the exact event prefix it covers and is never required
//! for a successful append.
use super::*;
use crate::crypto::{Address, Id};
use std::os::unix::fs::MetadataExt;

pub(super) const INTERVAL: u64 = 64;

pub(super) fn enabled<A: Aggregate>() -> bool {
    A::PROJECT && std::env::var_os("KERUX_REPLAY").is_none_or(|v| v != "1")
}

impl<A: Aggregate> Stream<A> {
    fn prefix(&self, n: u64) -> Result<Address> {
        use sha2::{Digest, Sha256};
        let mut hash = Sha256::new();
        hash.update(b"kerux/projection/1");
        hash.update(std::any::type_name::<A>());
        // Event files are immutable. Replacing, truncating or editing any of
        // them invalidates the optimization. Copying a store forces a replay.
        for i in 1..=n {
            let m = self.event_path(i).metadata()?;
            for field in [
                m.dev(),
                m.ino(),
                m.len(),
                m.ctime() as u64,
                m.ctime_nsec() as u64,
            ] {
                hash.update(field.to_be_bytes());
            }
        }
        Ok(Address::from_bytes(hash.finalize().into()))
    }
    pub(super) fn restore(&self, count: u64) -> Result<(u64, A)> {
        let data = fs::read(self.directory.join(".projection"))?;
        ensure!(data.len() > 72, "incomplete projection");
        let (checksum, body) = data.split_at(32);
        ensure!(
            Address::of(body).as_bytes() == checksum,
            "invalid projection digest"
        );
        let n = u64::from_be_bytes(body[..8].try_into()?);
        ensure!(
            n > 0 && n <= count && self.prefix(n)?.as_bytes() == &body[8..40],
            "stale projection"
        );
        Ok((n, A::restore(&body[40..])?))
    }
    pub(super) fn save_projection(&self, n: u64, state: &A) -> Result<()> {
        let mut data = vec![0; 32];
        data.extend_from_slice(&n.to_be_bytes());
        data.extend_from_slice(self.prefix(n)?.as_bytes());
        data.extend_from_slice(&state.encode()?);
        let checksum = Address::of(&data[32..]);
        data[..32].copy_from_slice(checksum.as_bytes());
        let temporary = self.directory.join(format!(".{}.snapshot", Id::new()?));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary)?;
        let result = (|| -> Result<()> {
            file.write_all(&data)?;
            crate::cost::count("projection", std::any::type_name::<A>(), data.len() as u64);
            fs::rename(&temporary, self.directory.join(".projection"))?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
        }
        result
    }
    /// Administrative consistency check against full replay under the same lock.
    pub fn rebuild(&self) -> Result<Address> {
        ensure!(A::PROJECT, "stream has no projection");
        let _lock = self.lock(true)?;
        let (revision, fresh) =
            self.fold(A::default(), A::apply, None::<fn(u64) -> Result<(u64, A)>>)?;
        let (_, cached) = self.current()?;
        let bytes = fresh.encode()?;
        ensure!(bytes == cached.encode()?, "projection differs from journal");
        if revision != 0 {
            self.save_projection(revision, &fresh)?;
        }
        Ok(Address::of(&bytes))
    }
}
