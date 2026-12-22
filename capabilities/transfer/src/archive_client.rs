//! The local transport uses the same quotes, requests and checks as a remote buyer.
use anyhow::{Result, ensure};
use archive::{Archive, Inventory};
use crypto::{Address, Id, Signed, Wallet};
use objects::Parcel;
use service_host::Network;

pub struct ArchiveClient<'a> {
    pub network: &'a Network,
    pub host: &'a Wallet,
}
impl ArchiveClient<'_> {
    pub fn retain(
        &self,
        owner: &Wallet,
        parcel: &Parcel,
        through: u64,
        now: u64,
    ) -> Result<Signed<Inventory>> {
        let blobs = parcel
            .blocks
            .iter()
            .map(|b| (Address::of(b), b.clone()))
            .collect::<std::collections::BTreeMap<_, _>>();
        ensure!(
            blobs.contains_key(&parcel.root)
                && blobs.len() == parcel.blocks.len()
                && blobs.len() <= market::BATCH,
            "invalid file inventory"
        );
        let provider = Archive::at(&self.network.providers, self.host);
        self.network
            .session(owner, self.host, "content-archive/3", |c| {
                let mut buyer = market::ArchiveClient::new(
                    owner.id(),
                    self.host.credential(),
                    |pattern, request| {
                        c.call(pattern, &request, |caller, r| {
                            provider.handle(caller, r, now)
                        })
                    },
                )
                .with_clock(move || Ok(now));
                Ok(buyer
                    .deposit(Id::for_obligation(parcel.root), &blobs, through)?
                    .remove(0))
            })
    }
    pub fn read<T>(
        &self,
        actor: &Wallet,
        now: u64,
        read: impl FnOnce(&mut dyn FnMut(Address) -> Result<Vec<u8>>) -> Result<T>,
    ) -> Result<T> {
        let provider = Archive::at(&self.network.providers, self.host);
        self.network
            .session(actor, self.host, "content-archive/3", |c| {
                let mut buyer = market::ArchiveClient::new(
                    actor.id(),
                    self.host.credential(),
                    |pattern, request| {
                        c.call(pattern, &request, |caller, r| {
                            provider.handle(caller, r, now)
                        })
                    },
                )
                .with_clock(move || Ok(now));
                read(&mut |address| buyer.buy(address))
            })
    }
}
