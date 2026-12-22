//! Reserve admission and ordinary resource capacity when public lookups spike.
use super::*;
use crypto::Signed;
use protocol::public::Busy;
use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) static IRS: AtomicUsize = AtomicUsize::new(0);
pub(super) static IDS: AtomicUsize = AtomicUsize::new(0);

pub(super) struct Permit(&'static AtomicUsize);
impl Permit {
    pub fn acquire(counter: &'static AtomicUsize) -> Option<Self> {
        let permit = Self(counter);
        (counter.fetch_add(1, Ordering::AcqRel) < 128).then_some(permit)
    }
}
impl Drop for Permit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Release);
    }
}
pub(super) fn busy(owner: &Wallet, network: Id) -> Result<Signed<Busy>> {
    let issued = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    owner.sign(Busy {
        network,
        key: None,
        issued,
        retry: issued + 3,
    })
}
