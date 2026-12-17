//! A cold seek and a full read with no provider dependencies.
use std::{collections::BTreeMap, io, sync::Mutex};
use trust_network::{
    Address, Authority, Id, Result, Wallet,
    archive::{Cache, Pool},
    cas::{Mode, merkle::Node},
    data::Blocks,
    resources::address::ResourceAddress,
};

#[derive(Default)]
struct Memory(Mutex<BTreeMap<Address, Vec<u8>>>);

impl Cache for Memory {
    fn get(&self, hash: Address) -> Result<Option<Vec<u8>>> {
        Ok(self.0.lock().unwrap().get(&hash).cloned())
    }
    fn put(&self, hash: Address, bytes: &[u8]) -> Result<()> {
        let mut store = self.0.lock().unwrap();
        assert!(store.len() < 4161);
        assert!(store.insert(hash, bytes.to_vec()).is_none());
        Ok(())
    }
}

pub fn trial(
    network: &Authority,
    actor: &Wallet,
    address: ResourceAddress,
    supplier: Id,
    material: &[u8],
    gap: bool,
) -> Result<()> {
    assert_eq!(address.network, Some(network.issuer.id));
    let item = address.link.item();
    let mut edition = {
        let mut route = network.open_collection(actor, item.collection)?;
        let mut client = route.client();
        let reader = client.open_item(item, address.link.schema())?;
        assert!(address.link.matches(reader.pin()));
        assert!(reader.tracker().is_none());
        reader.edition(material)?
    };
    let cache = Memory::default();
    let pool = Pool::connect(network, actor, supplier, &[supplier], &cache)?;
    let fetch = |hash| pool.fetch(supplier, hash);
    let offset = 3500 * Mode::Small.capacity() as u64;
    let mut slice = vec![];
    let stats = edition.range(offset..offset + 37, fetch, &mut slice)?;
    assert!(!edition.verified());
    assert_eq!((stats.index_blocks, stats.data_blocks), (2, 1));
    let missing = {
        let store = cache.0.lock().unwrap();
        assert_eq!(store.len(), 3);
        let hash = edition.root();
        let root = Node::root(hash, &store[&hash])?;
        let page = root.branch(54, &store[&root.children()[54].hash])?;
        assert!(store.contains_key(&page.children()[44].hash));
        root.children()[0].hash
    };
    if gap {
        let err = edition
            .copy(fetch, io::sink())
            .err()
            .expect("missing opening");
        assert!(err.to_string().contains(&missing.to_string()), "{err:#}");
        assert!(!edition.verified());
        assert_eq!(edition.progress(), 0);
    } else {
        let stats = edition.copy(fetch, io::sink())?;
        assert!(edition.verified());
        assert_eq!((stats.index_blocks, stats.data_blocks), (65, 4096));
        assert_eq!(cache.0.lock().unwrap().len(), 4161);
        assert_eq!(pool.hits(), 3);
    }
    io::Write::write_all(&mut io::stdout(), &slice)?;
    Ok(())
}
