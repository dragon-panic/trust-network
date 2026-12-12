//! Local transport adapter shared by file readers, auditors and workers.
use anyhow::Result;
use {
    archive::{Archive, DeliveryGrant, Inventory, Parcel, Purpose},
    circuit::Pattern,
    crypto::{Address, Signed, Wallet},
    runtime::Network,
};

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
        let service = Archive::at(&self.network.providers, self.host);
        self.network.session(owner, self.host, |c| {
            c.call(
                Pattern::Command,
                &(parcel.clone(), through),
                |caller, (parcel, through)| service.retain(caller, parcel, through, now),
            )
        })
    }
    pub fn grant(&self, owner: &Wallet, grant: &DeliveryGrant) -> Result<()> {
        let service = Archive::at(&self.network.providers, self.host);
        self.network.session(owner, self.host, |c| {
            c.call(Pattern::Command, grant, |caller, grant| {
                service.authorize(caller, grant)
            })
        })
    }
    /// Reuse one circuit for the whole operation. Each block still consumes
    /// the named reader's independent resource grant at this host.
    pub fn read<T>(
        &self,
        actor: &Wallet,
        root: Address,
        purpose: Purpose,
        now: u64,
        read: impl FnOnce(&mut dyn FnMut(Address) -> Result<Vec<u8>>) -> Result<T>,
    ) -> Result<T> {
        let service = Archive::at(&self.network.providers, self.host);
        self.network.session(actor, self.host, |c| {
            read(&mut |address| {
                c.call(
                    Pattern::Command,
                    &(root, address, purpose),
                    |caller, (root, address, purpose)| {
                        service.fetch(caller, root, address, purpose, now)
                    },
                )
            })
        })
    }
}
