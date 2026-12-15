//! Exercise the public reader from an application with its own cache.
use std::{collections::BTreeMap, io::Write, sync::Mutex};
use trust_network::{
    Address, Authority, Id, Result, Wallet,
    archive::{Cache, Pool},
    resources::{Data, Link, address::ResourceAddress},
};

#[derive(Default)]
struct Memory(Mutex<BTreeMap<Address, Vec<u8>>>);

impl Cache for Memory {
    fn get(&self, hash: Address) -> Result<Option<Vec<u8>>> {
        Ok(self.0.lock().unwrap().get(&hash).cloned())
    }
    fn put(&self, hash: Address, bytes: &[u8]) -> Result<()> {
        let mut blocks = self.0.lock().unwrap();
        assert!(blocks.len() < 64);
        assert!(
            blocks.insert(hash, bytes.to_vec()).is_none(),
            "duplicate purchase"
        );
        Ok(())
    }
}

pub fn trial(
    network: &Authority,
    actor: &Wallet,
    doc: ResourceAddress,
    supplier: Id,
) -> Result<()> {
    assert_eq!(doc.network, Some(network.issuer.id));
    let item = doc.link.item();
    let mut route = network.open_collection(actor, item.collection)?;
    let mut client = route.client();
    let document = client.open_item(item, "sample/note/1")?;
    assert!(doc.link.matches(document.pin()));
    let content = &document.metadata().record.body.content;
    assert_eq!(content.json()?["title"], "Orchard");
    let Some(("attachment", Link::Revision(pin))) = content.links().next() else {
        panic!("expected pinned attachment")
    };
    assert_eq!(pin.item.collection, item.collection);
    let pin = pin.clone();
    let cache = Memory::default();
    let mut prefix = [0; 8192];
    let mut tail = vec![];
    {
        let mut reader = client.open_item(pin.item, "recording/sealed/1")?;
        assert_eq!(reader.pin(), &pin);
        assert!(matches!(reader.data(), Data::ArchiveLink { service, .. } if *service == supplier));
        let pool = Pool::connect(network, actor, supplier, &[supplier], &cache)?;
        let end = reader.payload().length;
        reader.range(end - 37..end, &pool, &mut tail)?;
        assert!(!reader.verified());
        assert!(reader.copy(&pool, &mut prefix[..]).is_err());
        assert_eq!(reader.progress(), prefix.len() as u64);
        assert!(!reader.verified());
    }
    // Reauthorize after interruption. Replay from zero so the SDK can verify
    // the entire commitment. Only missing blocks can go to the supplier.
    let mut fresh = network.open_collection(actor, item.collection)?;
    let mut client = fresh.client();
    let mut reader = client.open_item(pin.item, "recording/sealed/1")?;
    assert_eq!(reader.pin(), &pin);
    let pool = Pool::connect(network, actor, supplier, &[supplier], &cache)?;
    let mut verified = vec![];
    reader.copy(&pool, &mut verified)?;
    assert!(reader.verified() && pool.hits() > 0 && pool.traffic()[0].1 > 0);
    assert!(verified.starts_with(&prefix) && verified.ends_with(&tail));
    std::io::stdout().write_all(&verified)?;
    Ok(())
}
