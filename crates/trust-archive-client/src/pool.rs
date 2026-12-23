//! One authenticated connection per selected supplier, at most four outstanding
//! data blocks. Cache scope and lifetime are the caller's responsibility.
use super::*;
use client::{RoutedChannel, data::Blocks};
use std::{
    collections::BTreeSet,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};

pub trait Cache: Sync {
    fn get(&self, hash: Address) -> Result<Option<Vec<u8>>>;
    fn put(&self, hash: Address, bytes: &[u8]) -> Result<()>;
}
impl Cache for () {
    fn get(&self, _: Address) -> Result<Option<Vec<u8>>> {
        Ok(None)
    }
    fn put(&self, _: Address, _: &[u8]) -> Result<()> {
        Ok(())
    }
}

type Connection = (Credential, Mutex<RoutedChannel>);

struct Supplier {
    id: Id,
    connection: OnceLock<Result<Connection, String>>,
    bytes: AtomicUsize,
}

struct Hint {
    description: Description,
    sent: bool,
    repeated: BTreeMap<Address, Vec<u8>>,
}

pub struct Pool<'a> {
    open: Box<dyn Fn(Id) -> Result<Connection> + Sync + 'a>,
    actor: Id,
    link: Id,
    suppliers: Vec<Supplier>,
    orders: FreeOrders,
    cursor: AtomicUsize,
    window: Mutex<BTreeMap<Address, Vec<u8>>>,
    cache: &'a dyn Cache,
    hits: AtomicUsize,
    tracker: Option<protocol::directory::TrackerHint>,
    resource: Option<(u8, bool)>,
    root: Option<Address>,
    width: Option<u8>,
    hint: Mutex<Option<Hint>>,
}

impl<'a> Pool<'a> {
    /// The caller explicitly selects every GUID that may learn the hashes.
    /// Omit the link GUID from suppliers to bypass the original source.
    pub fn connect(
        network: &'a Authority,
        buyer: &'a (impl Signer + Sync),
        link: Id,
        selected: &[Id],
        cache: &'a dyn Cache,
    ) -> Result<Self> {
        ensure!(selected.len() <= 16, "too many suppliers");
        let mut suppliers = vec![];
        let mut seen = BTreeSet::new();
        for &id in selected {
            if seen.insert(id) {
                suppliers.push(Supplier {
                    id,
                    connection: OnceLock::new(),
                    bytes: AtomicUsize::new(0),
                });
            }
        }
        Ok(Self {
            open: Box::new(move |id| {
                let service = network.locate(id, ARCHIVE)?.credential;
                let channel = network.channel(buyer, service, ARCHIVE)?;
                Ok((service, Mutex::new(channel)))
            }),
            actor: buyer.id(),
            link,
            suppliers,
            orders: FreeOrders::temporary()?,
            cursor: AtomicUsize::new(0),
            window: Mutex::default(),
            cache,
            hits: AtomicUsize::new(0),
            tracker: None,
            width: None,
            resource: None,
            root: None,
            hint: Mutex::default(),
        })
    }

    /// Share one instruction across fresh connections and uncached retries.
    pub fn with_orders(mut self, orders: FreeOrders) -> Self {
        self.orders = orders;
        self
    }

    /// Use a fresh pool for one authorized item. On a verified cache miss,
    /// disclose the preferred tracker to the single selected Archive.
    pub fn tracked(mut self, hint: &protocol::directory::TrackerHint) -> Result<Self> {
        ensure!(
            self.suppliers.len() == 1 && self.suppliers[0].connection.get().is_none(),
            "select one unused Archive circuit"
        );
        self.tracker = Some(hint.clone());
        Ok(self)
    }

    /// Approve disclosure of one public tree to one tracked intermediary.
    pub fn merkle(mut self, root: Address) -> Result<Self> {
        ensure!(
            self.tracker.is_some()
                && self.width.is_none()
                && self.resource.is_none()
                && self.suppliers[0].connection.get().is_none(),
            "select one unused tracked Archive"
        );
        self.root = Some(root);
        Ok(self)
    }

    /// Allow the Archive to link aligned fragments to this ciphertext root.
    pub fn resource(mut self, width: u8, double: bool) -> Result<Self> {
        ensure!(
            self.root.is_none()
                && self.tracker.is_some()
                && self.width.is_none()
                && matches!(width, 32 | 64),
            "select a tracked Archive and one resource format"
        );
        self.resource = Some((width, double));
        Ok(self)
    }

    /// Allow one selected intermediary to learn adjacent data addresses.
    /// The reader never sends the decryption key, root or byte range here.
    pub fn grouped(mut self, width: u8) -> Result<Self> {
        ensure!(
            self.root.is_none()
                && matches!(width, 32 | 64)
                && self.suppliers.len() == 1
                && self.resource.is_none(),
            "select one Archive and a group width of 32 or 64"
        );
        self.width = Some(width);
        Ok(self)
    }

    pub fn traffic(&self) -> Vec<(Id, usize)> {
        self.suppliers
            .iter()
            .map(|s| (s.id, s.bytes.load(Ordering::Relaxed)))
            .collect()
    }
    pub fn hits(&self) -> usize {
        self.hits.load(Ordering::Relaxed)
    }
    fn connection<'s>(&self, supplier: &'s Supplier) -> Result<&'s Connection> {
        supplier
            .connection
            .get_or_init(|| {
                let (credential, mut link) =
                    (self.open)(supplier.id).map_err(|e| format!("{e:#}"))?;
                if let Some(hint) = &self.tracker {
                    let mut client = channel(self.actor, credential, link.get_mut().unwrap());
                    client.track(hint).map_err(|e| format!("{e:#}"))?;
                    if let Some(root) = self.root {
                        client.track_root(root).map_err(|e| format!("{e:#}"))?;
                    }
                }
                Ok((credential, link))
            })
            .as_ref()
            .map_err(|e| anyhow::anyhow!("{e}"))
    }

    fn selected(&self, id: Id) -> Result<&Supplier> {
        self.suppliers
            .iter()
            .find(|s| s.id == id)
            .context("unapproved Archive supplier")
    }

    /// Retrieve one public node from verified local stock under a zero-price
    /// quote. A path is checked by ManifestPath::resolve or PositionRange::resolve.
    pub fn manifest(&self, hash: Address) -> Result<Vec<u8>> {
        if let Some(bytes) = self.cache.get(hash)?
            && inventory::merkle::Node::decode(hash, &bytes).is_ok()
        {
            self.hits.fetch_add(1, Ordering::Relaxed);
            return Ok(bytes);
        }
        let mut last = anyhow::anyhow!("no selected manifest supplier");
        for supplier in &self.suppliers {
            let attempt = || -> Result<Vec<u8>> {
                let (credential, link) = self.connection(supplier)?;
                let mut locked = link.lock().unwrap();
                channel(self.actor, *credential, &mut locked)
                    .with_orders(self.orders.clone())
                    .buy_manifest(hash)
            };
            match attempt() {
                Ok(bytes) => {
                    supplier.bytes.fetch_add(bytes.len(), Ordering::Relaxed);
                    self.cache.put(hash, &bytes)?;
                    return Ok(bytes);
                }
                Err(e) => last = e,
            }
        }
        Err(last).with_context(|| format!("missing manifest {hash}"))
    }

    /// Disclose exactly this root and path to the selected supplier.
    pub fn coverage(
        &self,
        supplier: Id,
        path: &VerifiedNode,
        offer: Address,
    ) -> Result<Option<ManifestStock>> {
        let (credential, link) = self.connection(self.selected(supplier)?)?;
        let mut locked = link.lock().unwrap();
        channel(self.actor, *credential, &mut locked).coverage(path, offer)
    }

    pub fn range_stock(
        &self,
        supplier: Id,
        range: &VerifiedRange,
        offer: Address,
    ) -> Result<Option<RangeStock>> {
        let (credential, link) = self.connection(self.selected(supplier)?)?;
        let mut locked = link.lock().unwrap();
        channel(self.actor, *credential, &mut locked).range_stock(range, offer)
    }

    fn obtain(&self, hash: Address, first: usize) -> Result<Vec<u8>> {
        if let Some(data) = self
            .hint
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|h| h.repeated.get(&hash))
        {
            self.hits.fetch_add(1, Ordering::Relaxed);
            return Ok(data.clone());
        }
        if let Some(bytes) = self.cache.get(hash)?
            && Block::of(&bytes).is_ok_and(|b| b.hash == hash)
        {
            self.hits.fetch_add(1, Ordering::Relaxed);
            return Ok(bytes);
        }
        let mut last = anyhow::anyhow!("no connected supplier");
        for index in 0..self.suppliers.len() {
            let supplier = &self.suppliers[(first + index) % self.suppliers.len()];
            // Resolve only on the first verified miss. A complete warm read
            // never introduces the buyer or any address to an Archive.
            let result = match self.connection(supplier) {
                Ok((credential, link)) => {
                    let mut locked = link.lock().unwrap();
                    let mut client = channel(self.actor, *credential, &mut locked);
                    {
                        let mut hint = self.hint.lock().unwrap();
                        if let Some(h) = hint.as_mut()
                            && !h.sent
                            && h.description.hashes().contains(&hash)
                        {
                            match &h.description {
                                Description::Group(g) => client.describe(g),
                                Description::Resource(s) => client.describe_resource(s),
                            }
                            .with_context(|| format!("describing addresses for {hash}"))?;
                            h.sent = true;
                        }
                    }
                    client.with_orders(self.orders.clone()).buy(hash)
                }
                Err(error) => Err(anyhow::anyhow!("{error}")),
            };
            match result {
                Ok(bytes) => {
                    supplier.bytes.fetch_add(bytes.len(), Ordering::Relaxed);
                    if let Some(h) = self.hint.lock().unwrap().as_mut()
                        && h.description
                            .hashes()
                            .iter()
                            .filter(|&&other| other == hash)
                            .count()
                            > 1
                    {
                        h.repeated.insert(hash, bytes.clone());
                    }
                    self.cache.put(hash, &bytes)?;
                    return Ok(bytes);
                }
                Err(e) => last = e,
            }
        }
        Err(last).with_context(|| format!("missing verified block {hash}"))
    }
}
impl Blocks for Pool<'_> {
    fn begin(&self, hint: Option<&protocol::directory::TrackerHint>) -> Result<()> {
        ensure!(
            self.tracker.is_none() || self.tracker.as_ref() == hint,
            "tracker differs from item reply"
        );
        Ok(())
    }
    fn link_stream(&self) -> bool {
        self.resource.is_some()
    }
    fn segment(
        &self,
        service: Id,
        root: Address,
        blocks: u64,
        first: u64,
        addresses: &[Address],
    ) -> Result<()> {
        ensure!(service == self.link, "unapproved Archive link");
        let (width, double) = self.resource.context("stream linkage disabled")?;
        let segment = Segment {
            root,
            first,
            layout: Layout {
                blocks,
                width,
                double,
            },
            hashes: addresses.to_vec(),
        };
        segment.check()?;
        *self.hint.lock().unwrap() = Some(Hint {
            description: Description::Resource(segment),
            sent: false,
            repeated: BTreeMap::new(),
        });
        Ok(())
    }
    fn group_width(&self) -> Option<u8> {
        self.width
    }
    fn describe(&self, service: Id, addresses: &[Address]) -> Result<()> {
        ensure!(service == self.link, "unapproved Archive link");
        let group = Group::new(self.width.context("group disclosure disabled")?, addresses)?;
        *self.hint.lock().unwrap() = Some(Hint {
            description: Description::Group(group),
            sent: false,
            repeated: BTreeMap::new(),
        });
        Ok(())
    }
    fn fetch(&self, service: Id, hash: Address) -> Result<Vec<u8>> {
        ensure!(service == self.link, "unapproved Archive link");
        if let Some(b) = self.window.lock().unwrap().get(&hash) {
            return Ok(b.clone());
        }
        self.obtain(hash, self.cursor.fetch_add(1, Ordering::Relaxed))
    }
    fn prepare(&self, service: Id, hashes: &[Address]) -> Result<()> {
        ensure!(
            service == self.link && hashes.len() <= 4,
            "unapproved batch"
        );
        let mut window = self.window.lock().unwrap();
        let unique = hashes.iter().copied().collect::<BTreeSet<_>>();
        window.retain(|h, _| unique.contains(h));
        std::thread::scope(|scope| -> Result<()> {
            let mut tasks = vec![];
            for hash in unique {
                if !window.contains_key(&hash) {
                    let first = self.cursor.fetch_add(1, Ordering::Relaxed);
                    tasks.push((hash, scope.spawn(move || self.obtain(hash, first))));
                }
            }
            for (hash, task) in tasks {
                window.insert(
                    hash,
                    task.join()
                        .map_err(|_| anyhow::anyhow!("block worker failed"))??,
                );
            }
            Ok(())
        })
    }
}
