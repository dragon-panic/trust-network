//! Signed, in-process service circuits. Only this disposable fixture has all the keys.
use anyhow::{Context, Result, ensure};
use std::{
    collections::BTreeMap, fs, os::unix::fs::DirBuilderExt, path::PathBuf, time::UNIX_EPOCH,
};
use trust_archive::Market;
use trust_circuit::Ncs;
use trust_directory::{Directory, Registration};
use trust_identity::collections::Collections;
use trust_network::{
    Address, Id, Pattern, ResourceClient, Wallet,
    archive::{self, ArchiveClient},
    authorization::{Grant, Rights},
    cas::{Mode, merkle},
    data, profiles,
    resolution::Locator,
    resources::{
        Collection, Content, Definition, Exact, Link, Payload, Record, Reply, Request, Target,
        address::ResourceAddress,
    },
};

pub const PACK: &str = "trial/pack/1";
pub const RELEASE: &str = "trial/game/1";
pub const MANIFEST: &str = "trial/assets/1";
pub const REVIEW: &str = "trial/recommendation/1";
pub const EXTENSION: &str = "trial/decoder/1";
pub const MAX_BYTES: u64 = 16 << 20;

pub struct Lab {
    pub root: PathBuf,
    pub network: Wallet,
    ncs: Ncs,
    directory: Directory,
    ids: Wallet,
    pub author: Wallet,
    pub curator: Wallet,
    pub readers: [Wallet; 2],
    pub sellers: [Wallet; 2],
    pub device: Wallet,
    // Released separately, after checking the reader's access to the exact edition.
    material: BTreeMap<Address, Vec<u8>>,
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn collection(owner: &Wallet) -> Collection {
    Collection::named(owner.id(), "graphics-trial")
}

impl Lab {
    pub fn new() -> Result<Self> {
        let root = std::env::temp_dir().join(format!("graphics-{}", Id::new()?));
        let network = Wallet::new()?;
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let lab = Self {
            ncs: Ncs::at(&root, network.credential()),
            directory: Directory::attach(&root, network.credential()),
            network,
            root,
            ids: Wallet::new()?,
            author: Wallet::new()?,
            curator: Wallet::new()?,
            readers: [Wallet::new()?, Wallet::new()?],
            sellers: [Wallet::new()?, Wallet::new()?],
            device: Wallet::new()?,
            material: BTreeMap::new(),
        };
        let admin = &lab.network;
        for actor in [&lab.author, &lab.curator, &lab.ids, &lab.device]
            .into_iter()
            .chain(&lab.readers)
            .chain(&lab.sellers)
        {
            lab.directory.register(
                admin,
                actor.sign(Registration {
                    network: admin.id(),
                    recovery: admin.credential(),
                })?,
                None,
            )?;
        }
        for actor in [&lab.author, &lab.curator].into_iter().chain(&lab.readers) {
            lab.ncs.bootstrap(admin, actor.id(), lab.ids.id())?;
            if actor.id() != lab.curator.id() {
                for seller in &lab.sellers {
                    lab.ncs.bootstrap(admin, actor.id(), seller.id())?;
                }
            }
        }
        for reader in &lab.readers {
            lab.ncs.bootstrap(admin, reader.id(), lab.device.id())?;
        }
        for owner in [&lab.author, &lab.curator] {
            let collection = collection(owner);
            lab.directory.assign(
                admin,
                owner.id(),
                collection.collection,
                0,
                Locator {
                    ids: lab.ids.credential(),
                    access_point: "lab".into(),
                },
            )?;
            lab.client(owner)?.define(Definition {
                collection,
                schemas: [PACK, RELEASE, MANIFEST, REVIEW, EXTENSION]
                    .map(String::from)
                    .into(),
                metadata: Default::default(),
            })?;
        }
        Ok(lab)
    }

    pub fn network(&self) -> Id {
        self.network.id()
    }

    pub fn address(&self, pin: &Exact) -> String {
        ResourceAddress {
            network: Some(self.network()),
            link: Link::Revision(pin.clone()),
        }
        .to_string()
    }

    pub fn exact(&self, input: &str) -> Result<Exact> {
        let addr: ResourceAddress = input.parse()?;
        ensure!(addr.network == Some(self.network()), "wrong network");
        let Link::Revision(pin) = addr.link else {
            anyhow::bail!("exact revision required")
        };
        Ok(pin)
    }

    pub fn client<'a>(
        &'a self,
        actor: &Wallet,
    ) -> Result<ResourceClient<impl FnMut(Request) -> Result<Reply> + use<'a>>> {
        let mut circuit = self
            .ncs
            .establish(&self.directory, actor, &self.ids, profiles::IDS)?;
        let network = self.network.credential();
        let provider = self.ids.credential();
        let ids = Collections::new(&self.root, &self.ids, network);
        Ok(ResourceClient::new(network, provider, move |request| {
            circuit.call(request.pattern(), &request, |caller, req| {
                let who = caller.for_service(provider, req.pattern())?;
                ids.handle(who, req, |lookup| {
                    self.directory.answer_for(&self.network, provider, lookup)
                })
            })
        }))
    }

    pub fn archive<'a>(
        &'a self,
        actor: &Wallet,
        seller: &'a Wallet,
    ) -> Result<
        ArchiveClient<impl FnMut(Pattern, archive::Request) -> Result<archive::Reply> + use<'a>>,
    > {
        let mut circuit = self
            .ncs
            .establish(&self.directory, actor, seller, profiles::ARCHIVE)?;
        let market = Market::at(&self.root, seller, 256 << 20);
        Ok(ArchiveClient::new(
            actor.id(),
            seller.credential(),
            move |pattern, req| {
                circuit.call(pattern, &req, |caller, request| {
                    market.handle(caller, request, UNIX_EPOCH.elapsed()?.as_secs())
                })
            },
        ))
    }

    pub fn allow(&self, owner: &Wallet, pin: &Exact, reader: &Wallet) -> Result<Address> {
        let target = Target::Item(pin.item);
        self.client(owner)?.grant(
            target,
            owner.sign(Grant {
                issuance: Id::new()?,
                subject: reader.id().into(),
                network: self.network.credential(),
                service: self.ids.id(),
                profile: profiles::IDS.into(),
                scope: target.scope()?,
                rights: Rights::Direct(vec![target.read()]),
                through: UNIX_EPOCH.elapsed()?.as_secs() + 3600,
            })?,
        )
    }

    pub fn post(
        &self,
        owner: &Wallet,
        name: &str,
        schema: &str,
        content: Content,
    ) -> Result<Exact> {
        self.client(owner)?.submit(
            1,
            owner.sign(Record {
                item: collection(owner).item(Address::of(name.as_bytes())),
                schema: schema.into(),
                revision: 1,
                content,
            })?,
        )
    }

    pub fn read(
        &self,
        actor: &Wallet,
        pin: &Exact,
        owner: &Wallet,
        schema: &str,
    ) -> Result<Content> {
        ensure!(
            pin.schema == schema && pin.item.collection == collection(owner),
            "wrong document"
        );
        let stored = self.client(actor)?.read(pin.item, schema)?;
        pin.verify(&stored.record, owner.credential())?;
        Ok(stored.record.body.content)
    }

    pub fn publish(&mut self, name: &str, schema: &str, bytes: &[u8]) -> Result<Exact> {
        let payload = Payload::of(bytes);
        ensure!((1..=MAX_BYTES).contains(&payload.length), "pack size");
        let mut blocks = BTreeMap::new();
        let mode = if payload.length < 256 << 10 {
            Mode::Small
        } else {
            Mode::Large
        };
        let (share, _) = merkle::pack(bytes, payload.length, mode, |h, b| {
            blocks.insert(h, b.to_vec());
            Ok(())
        })?;
        let record = self.author.sign(Record {
            item: collection(&self.author).item(Address::of(name.as_bytes())),
            schema: schema.into(),
            revision: 1,
            content: Content::MerkleV1 {
                payload,
                root: share.root,
                previous: None,
            },
        })?;
        // Distinct signed retention orders per pack and supplier.
        for seller in &self.sellers {
            self.archive(&self.author, seller)?.deposit(
                Id::new()?,
                &blocks,
                UNIX_EPOCH.elapsed()?.as_secs() + 3600,
            )?;
        }
        let pin = self.client(&self.author)?.submit_data(1, record, bytes)?;
        self.material
            .insert(pin.digest, data::reader_material(&share)?);
        Ok(pin)
    }

    pub fn edition(&self, reader: &Wallet, pin: &Exact) -> Result<data::Edition> {
        ensure!(
            pin.item.collection == collection(&self.author),
            "wrong publisher"
        );
        let mut client = self.client(reader)?;
        let item = client.open_item(pin.item, &pin.schema)?;
        ensure!(
            item.pin() == pin && item.payload().length <= MAX_BYTES,
            "unexpected edition"
        );
        item.edition(
            self.material
                .get(&pin.digest)
                .context("missing reader material")?,
        )
    }
}
