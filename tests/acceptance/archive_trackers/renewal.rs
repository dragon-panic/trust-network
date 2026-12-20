//! Compare the same supplier's per-key revisions across independent trackers.
//! A primary can still have a live record from before the outage.
use super::*;
use trust_network::directory::Record;

pub(super) struct Listings<const N: usize> {
    keys: [Address; N],
    seller: Id,
}

impl<const N: usize> Listings<N> {
    pub(super) fn new(keys: [Address; N], seller: Id) -> Self {
        Self { keys, seller }
    }

    fn at(&self, directory: &records::Directory, now: u64) -> Result<[u64; N]> {
        let mut revisions = [0; N];
        for (revision, key) in revisions.iter_mut().zip(self.keys) {
            let page = directory.lookup(key, None, now)?;
            ensure!(
                page.next.is_none(),
                "unexpected pagination in tracker fixture"
            );
            if let Some(record) = page.records.iter().find(|r| r.issuer.id == self.seller) {
                *revision = record.body.revision;
            }
        }
        Ok(revisions)
    }

    pub(super) fn read(&self, ops: &Operators, name: &str) -> Result<[u64; N]> {
        let directory = records::Directory::at(
            &ops.root.join(name).join("tracker/providers"),
            ops.network.id(),
        );
        self.at(&directory, std::time::UNIX_EPOCH.elapsed()?.as_secs())
    }
}

pub(super) fn renewed<const N: usize>(current: [u64; N], previous: [u64; N]) -> bool {
    current
        .into_iter()
        .zip(previous)
        .all(|(new, old)| old > 0 && new > old)
}

#[then("old and partially renewed tracker leases cannot signal recovery")]
fn overlap(w: &mut World) -> Result<()> {
    let network = Id::new()?;
    let seller = Wallet::new()?;
    let primary = records::Directory::at(&w.temp.0.join("host"), network);
    let mirror = records::Directory::at(&w.temp.0.join("mirror"), network);
    let keys = [Address::of(b"index"), Address::of(b"coverage")];
    let listings = Listings::new(keys, seller.id());
    let publish = |directory: &records::Directory, key, revision, issued| -> Result<_> {
        let record = seller.sign(Record {
            network,
            key,
            publisher: seller.id(),
            id: Id::for_obligation(key),
            revision,
            issued,
            expires: issued + 12,
            value: Some(vec![1]),
        })?;
        directory.apply(seller.credential(), &record, issued)
    };
    // The host restarts while its old listings are still live. The two
    // keys renew independently. The mirror expires exactly at second 119.
    for key in keys {
        publish(&primary, key, 1, 100)?;
        publish(&mirror, key, 2, 107)?;
    }
    let previous = listings.at(&mirror, 108)?;
    assert_eq!(previous, [2, 2]);
    assert_eq!(listings.at(&primary, 108)?, [1, 1]);
    assert!(!renewed(listings.at(&primary, 108)?, previous));
    publish(&primary, keys[0], 3, 109)?;
    assert!(!renewed(listings.at(&primary, 109)?, previous));
    publish(&primary, keys[1], 2, 110)?;
    assert!(!renewed(listings.at(&primary, 110)?, previous));
    publish(&primary, keys[1], 3, 111)?;
    assert!(renewed(listings.at(&primary, 111)?, previous));
    assert_eq!(listings.at(&mirror, 118)?, previous);
    assert_eq!(listings.at(&mirror, 119)?, [0, 0]);
    assert!(renewed(listings.at(&primary, 119)?, previous));
    assert!(!renewed(listings.at(&primary, 121)?, previous));
    Ok(())
}
