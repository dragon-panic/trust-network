//! Content addressing belongs to stored ciphertext. The client owns the key and
//! reads the encrypted manifest. The archive knows inventory and delivery terms.
use crate::{
    circuit::{Caller, Pattern},
    crypto::{self, Address, Id, Signed, Statement, Wallet},
    store::{Aggregate, Stream, atomic_write},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub const BLOCK: usize = 64 * 1024;
pub const MAX_FILE: usize = 16 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize)]
pub struct Share {
    pub root: Address,
    key: [u8; 32],
}
#[derive(Serialize, Deserialize)]
struct Manifest {
    version: u8,
    bytes: usize,
    chunks: Vec<Address>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Parcel {
    pub root: Address,
    pub blocks: Vec<Vec<u8>>,
}

pub fn pack(bytes: &[u8]) -> Result<(Share, Parcel)> {
    ensure!(bytes.len() <= MAX_FILE, "file exceeds profile limit");
    let key = crypto::random()?;
    let mut blocks = Vec::new();
    let mut chunks = Vec::new();
    for chunk in bytes.chunks(BLOCK) {
        let cipher = crypto::seal(&key, chunk)?;
        chunks.push(Address::of(&cipher));
        blocks.push(cipher);
    }
    let manifest = Manifest {
        version: 1,
        bytes: bytes.len(),
        chunks,
    };
    let encrypted = crypto::seal(&key, &serde_json::to_vec(&manifest)?)?;
    let root = Address::of(&encrypted);
    blocks.push(encrypted);
    Ok((Share { root, key }, Parcel { root, blocks }))
}

pub fn unpack(share: &Share, fetch: impl FnMut(Address) -> Result<Vec<u8>>) -> Result<Vec<u8>> {
    unpack_bounded(share, MAX_FILE, fetch)
}

pub fn unpack_bounded(
    share: &Share,
    max_bytes: usize,
    mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
) -> Result<Vec<u8>> {
    let mut reader = ObjectReader::open(share, max_bytes, &mut fetch)?;
    reader.read(0..reader.len(), &mut fetch)
}

/// Opens an authenticated manifest once. Sequential ranges reuse their shared boundary block.
pub struct ObjectReader<'a> {
    share: &'a Share,
    manifest: Manifest,
    cached: Option<(usize, Vec<u8>)>,
}

impl<'a> ObjectReader<'a> {
    pub fn open(
        share: &'a Share,
        max_bytes: usize,
        mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    ) -> Result<Self> {
        let manifest: Manifest =
            serde_json::from_slice(&Self::verified(share, share.root, &mut fetch)?)?;
        ensure!(
            manifest.version == 1
                && manifest.bytes <= MAX_FILE.min(max_bytes)
                && manifest.chunks.len() == manifest.bytes.div_ceil(BLOCK),
            "unsupported or invalid manifest"
        );
        Ok(Self {
            share,
            manifest,
            cached: None,
        })
    }

    fn verified(
        share: &Share,
        address: Address,
        fetch: &mut impl FnMut(Address) -> Result<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        let bytes = fetch(address)?;
        ensure!(Address::of(&bytes) == address, "block digest mismatch");
        crypto::open(&share.key, &bytes)
    }
    pub fn len(&self) -> usize {
        self.manifest.bytes
    }
    pub fn is_empty(&self) -> bool {
        self.manifest.bytes == 0
    }

    /// Ciphertext addresses needed to serve this logical range in order.
    pub fn needed(&self, range: std::ops::Range<usize>) -> Result<Vec<Address>> {
        ensure!(
            range.start <= range.end && range.end <= self.len(),
            "range outside object"
        );
        if range.is_empty() {
            return Ok(Vec::new());
        }
        let first = range.start / BLOCK;
        let reuse_first = self
            .cached
            .as_ref()
            .is_some_and(|(index, _)| *index == first);
        Ok(
            (first + usize::from(reuse_first)..range.end.div_ceil(BLOCK))
                .map(|i| self.manifest.chunks[i])
                .collect(),
        )
    }
    pub fn read(
        &mut self,
        range: std::ops::Range<usize>,
        mut fetch: impl FnMut(Address) -> Result<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        ensure!(
            range.start <= range.end && range.end <= self.len(),
            "range outside object"
        );
        let mut out = Vec::with_capacity(range.len());
        if range.is_empty() {
            return Ok(out);
        }
        for index in range.start / BLOCK..range.end.div_ceil(BLOCK) {
            let offset = index * BLOCK;
            if self
                .cached
                .as_ref()
                .is_none_or(|(prior, _)| *prior != index)
            {
                let bytes = Self::verified(self.share, self.manifest.chunks[index], &mut fetch)?;
                ensure!(
                    bytes.len() == BLOCK.min(self.len() - offset),
                    "invalid chunk length"
                );
                self.cached = Some((index, bytes));
            }
            let chunk = &self.cached.as_ref().unwrap().1;
            out.extend_from_slice(
                &chunk[range.start.saturating_sub(offset)..(range.end - offset).min(chunk.len())],
            );
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    pub owner: Id,
    pub root: Address,
    pub blocks: BTreeSet<Address>,
    pub bytes: u64,
    pub through: u64,
}
impl Statement for Inventory {
    const SCHEMA: &'static str = "cas/retention/1";
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Purpose {
    Retrieval,
    Audit,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveryGrant {
    #[serde(default)]
    pub reference: Option<Id>,
    pub root: Address,
    pub reader: Id,
    pub purpose: Purpose,
    pub through: u64,
    pub byte_limit: u64,
}

#[derive(Serialize, Deserialize)]
pub enum ArchiveEvent {
    CapacityGranted {
        owner: Id,
        bytes: u64,
    },
    InventoryRetained(Signed<Inventory>),
    DeliveryAuthorized(DeliveryGrant),
    MeteredDeliveryAuthorized {
        grant: DeliveryGrant,
        authorization: Address,
    },
    DeliveryRevoked {
        root: Address,
        reader: Id,
        purpose: Purpose,
    },
    BatchDispatched {
        root: Address,
        reader: Id,
        request: Address,
        authorization: Address,
        items: Vec<(Address, u64)>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        order: Option<Box<Signed<crate::screening::Batch>>>,
    },
    BlockDispatched {
        #[serde(default)]
        address: Option<Address>,
        #[serde(default)]
        grant_reference: Option<Id>,
        root: Address,
        reader: Id,
        purpose: Purpose,
        bytes: u64,
    },
}
type GrantKey = (Address, Id, Purpose);
#[derive(Default)]
struct ArchiveState {
    capacities: BTreeMap<Id, u64>,
    inventory: BTreeMap<Address, Signed<Inventory>>,
    deliveries: BTreeMap<GrantKey, (DeliveryGrant, u64)>,
    requests: BTreeSet<Address>,
    dispatched: BTreeMap<(Address, Id, Address), u64>,
    metered: BTreeMap<GrantKey, Address>,
    issued: BTreeSet<(GrantKey, Option<Id>)>,
}
impl ArchiveState {
    fn delivery(
        &self,
        key: GrantKey,
        authorization: Option<Address>,
        now: u64,
    ) -> Result<&(DeliveryGrant, u64)> {
        let pair = self.deliveries.get(&key).context("no delivery grant")?;
        ensure!(
            self.metered.get(&key).copied() == authorization,
            "delivery requires matching accounting terms"
        );
        ensure!(now <= pair.0.through, "delivery grant expired");
        Ok(pair)
    }
}
impl Aggregate for ArchiveState {
    type Event = ArchiveEvent;
    fn apply(&mut self, event: &ArchiveEvent) {
        match event {
            ArchiveEvent::CapacityGranted { owner, bytes } => {
                self.capacities.insert(*owner, *bytes);
            }
            ArchiveEvent::InventoryRetained(receipt) => {
                self.inventory.insert(receipt.body.root, receipt.clone());
            }
            ArchiveEvent::DeliveryAuthorized(grant)
            | ArchiveEvent::MeteredDeliveryAuthorized { grant, .. } => {
                let key = (grant.root, grant.reader, grant.purpose);
                if let ArchiveEvent::MeteredDeliveryAuthorized { authorization, .. } = event {
                    self.metered.insert(key, *authorization);
                } else {
                    self.metered.remove(&key);
                }
                self.issued
                    .insert(((grant.root, grant.reader, grant.purpose), grant.reference));
                self.deliveries.insert(
                    (grant.root, grant.reader, grant.purpose),
                    (grant.clone(), 0),
                );
            }
            ArchiveEvent::DeliveryRevoked {
                root,
                reader,
                purpose,
            } => {
                self.deliveries.remove(&(*root, *reader, *purpose));
                self.metered.remove(&(*root, *reader, *purpose));
            }
            ArchiveEvent::BatchDispatched {
                root,
                reader,
                request,
                items,
                authorization,
                ..
            } => {
                let bytes = items.iter().map(|(_, bytes)| bytes).sum::<u64>();
                *self
                    .dispatched
                    .entry((*root, *reader, *authorization))
                    .or_default() += bytes;
                self.requests.insert(*request);
                if let Some((_, used)) =
                    self.deliveries
                        .get_mut(&(*root, *reader, Purpose::Retrieval))
                {
                    *used += bytes;
                }
            }
            ArchiveEvent::BlockDispatched {
                root,
                reader,
                purpose,
                bytes,
                ..
            } => {
                if let Some((_, used)) = self.deliveries.get_mut(&(*root, *reader, *purpose)) {
                    *used += bytes;
                }
            }
        }
    }
}
#[derive(Serialize, Deserialize)]
pub struct DeliveryBalance {
    pub root: Address,
    pub viewer: Id,
    pub authorization: Address,
    pub observed_at: u64,
    pub dispatched_bytes: u64,
    pub spendable_bytes: u64,
}
impl Statement for DeliveryBalance {
    const SCHEMA: &'static str = "cas/delivery-balance/1";
}

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
pub struct Traffic {
    pub retrieval_bytes: u64,
    pub audit_bytes: u64,
}
#[derive(Serialize, Deserialize)]
pub struct MeasuredBlock {
    pub block: Vec<u8>,
    pub events_read: u64,
    pub events_written: u64,
}
#[derive(Default)]
pub(crate) struct ArchiveReports {
    pub reports: Vec<(
        Signed<crate::screening::Batch>,
        Signed<crate::screening::Report>,
    )>,
    pub missing_orders: Vec<Address>,
}
pub struct Archive<'a> {
    signer: &'a Wallet,
    stream: Stream<ArchiveState>,
    blobs: PathBuf,
}
impl<'a> Archive<'a> {
    pub fn at(root: &Path, signer: &'a Wallet) -> Self {
        let dir = root.join(signer.id().to_string()).join("archive");
        Self {
            signer,
            stream: Stream::new(dir.join("events")),
            blobs: dir.join("blocks"),
        }
    }
    /// Operator control-plane command. Holding the provider wallet is the
    /// operator capability for this single-host profile.
    pub fn provision(&self, owner: Id, bytes: u64) -> Result<()> {
        self.stream
            .decide(|_, _| Ok((Some(ArchiveEvent::CapacityGranted { owner, bytes }), ())))
    }
    pub fn retain(
        &self,
        caller: &Caller,
        parcel: Parcel,
        through: u64,
        now: u64,
    ) -> Result<Signed<Inventory>> {
        let owner = caller
            .for_service(self.signer.credential(), Pattern::Command)?
            .id;
        ensure!(through >= now, "retention already expired");
        ensure!(
            !parcel.blocks.is_empty() && parcel.blocks.len() <= MAX_FILE.div_ceil(BLOCK) + 1,
            "invalid inventory size"
        );
        self.stream.decide(|state, _| {
            let capacity = state
                .capacities
                .get(&owner)
                .context("no retention capacity")?;
            let mut blocks = BTreeSet::new();
            let mut bytes = 0u64;
            for blob in &parcel.blocks {
                ensure!(
                    blob.len() >= 40 && blob.len() <= BLOCK + 40,
                    "invalid encrypted block length"
                );
                ensure!(
                    blocks.insert(Address::of(blob)),
                    "duplicate inventory block"
                );
                bytes += blob.len() as u64;
            }
            ensure!(blocks.contains(&parcel.root), "root missing from inventory");
            let inv = Inventory {
                owner,
                root: parcel.root,
                blocks,
                bytes,
                through,
            };
            if let Some(prior) = state.inventory.get(&parcel.root) {
                ensure!(prior.body == inv, "retention terms conflict");
                return Ok((None, prior.clone()));
            }
            let held: u64 = state
                .inventory
                .values()
                .filter(|r| r.body.owner == owner && r.body.through >= now)
                .map(|r| r.body.bytes)
                .sum();
            ensure!(
                bytes <= capacity.saturating_sub(held),
                "retention capacity exceeded"
            );
            fs::create_dir_all(&self.blobs)?;
            for blob in &parcel.blocks {
                let path = self.blobs.join(Address::of(blob).to_string());
                if path.exists() {
                    ensure!(fs::read(path)? == *blob, "stored block digest mismatch");
                } else {
                    atomic_write(&path, blob)?;
                }
            }
            let receipt = self.signer.sign(inv)?;
            Ok((
                Some(ArchiveEvent::InventoryRetained(receipt.clone())),
                receipt,
            ))
        })
    }
    pub fn authorize(&self, caller: &Caller, grant: DeliveryGrant) -> Result<()> {
        self.authorize_for(caller, grant, None)
    }
    pub(crate) fn authorize_for(
        &self,
        caller: &Caller,
        grant: DeliveryGrant,
        authorization: Option<Address>,
    ) -> Result<()> {
        let identity = caller
            .for_service(self.signer.credential(), Pattern::Command)?
            .id;
        self.stream.decide(|state, _| {
            let inventory = state
                .inventory
                .get(&grant.root)
                .context("unknown inventory")?;
            ensure!(inventory.body.owner == identity, "inventory owner required");
            ensure!(
                grant.through <= inventory.body.through,
                "delivery exceeds retention term"
            );
            let key = (grant.root, grant.reader, grant.purpose);
            if state
                .deliveries
                .get(&key)
                .is_some_and(|(old, _)| old == &grant)
            {
                ensure!(
                    state.metered.get(&key).copied() == authorization,
                    "different grant accounting terms"
                );
                return Ok((None, ()));
            }
            ensure!(
                !state.issued.contains(&(key, grant.reference)),
                "delivery grant revoked, replaced or conflicting"
            );
            let event = match authorization {
                Some(authorization) => ArchiveEvent::MeteredDeliveryAuthorized {
                    grant,
                    authorization,
                },
                None => ArchiveEvent::DeliveryAuthorized(grant),
            };
            Ok((Some(event), ()))
        })
    }
    pub fn revoke(&self, caller: &Caller, grant: &DeliveryGrant) -> Result<()> {
        let owner = caller
            .for_service(self.signer.credential(), Pattern::Command)?
            .id;
        self.stream.decide(|state, _| {
            ensure!(
                state
                    .inventory
                    .get(&grant.root)
                    .is_some_and(|r| r.body.owner == owner),
                "inventory owner required"
            );
            let key = (grant.root, grant.reader, grant.purpose);
            ensure!(
                state.issued.contains(&(key, grant.reference)),
                "unknown delivery grant"
            );
            if !state
                .deliveries
                .get(&key)
                .is_some_and(|(current, _)| current == grant)
            {
                return Ok((None, ()));
            }
            Ok((
                Some(ArchiveEvent::DeliveryRevoked {
                    root: grant.root,
                    reader: grant.reader,
                    purpose: grant.purpose,
                }),
                (),
            ))
        })
    }
    pub fn fetch(
        &self,
        caller: &Caller,
        root: Address,
        address: Address,
        purpose: Purpose,
        now: u64,
    ) -> Result<Vec<u8>> {
        Ok(self
            .dispatch(caller, root, address, purpose, || Ok(now))?
            .block)
    }

    pub fn dispatch(
        &self,
        caller: &Caller,
        root: Address,
        address: Address,
        purpose: Purpose,
        clock: impl FnOnce() -> Result<u64>,
    ) -> Result<MeasuredBlock> {
        let reader = caller
            .for_service(self.signer.credential(), Pattern::Command)?
            .id;
        self.stream.decide(|state, history_length| {
            let key = (root, reader, purpose);
            let (grant, used) = state.delivery(key, None, clock()?)?;
            let block = self.read_retained(state, root, address)?;
            let bytes = block.len() as u64;
            ensure!(
                bytes <= grant.byte_limit.saturating_sub(*used),
                "delivery byte limit exceeded"
            );
            Ok((
                Some(ArchiveEvent::BlockDispatched {
                    address: Some(address),
                    grant_reference: grant.reference,
                    root,
                    reader,
                    purpose,
                    bytes,
                }),
                MeasuredBlock {
                    block,
                    events_read: history_length,
                    events_written: 1,
                },
            ))
        })
    }
    fn read_retained(
        &self,
        state: &ArchiveState,
        root: Address,
        address: Address,
    ) -> Result<Vec<u8>> {
        let receipt = state.inventory.get(&root).context("inventory missing")?;
        ensure!(
            receipt.body.blocks.contains(&address),
            "address outside grant"
        );
        let block = fs::read(self.blobs.join(address.to_string()))?;
        ensure!(
            Address::of(&block) == address,
            "stored block digest mismatch"
        );
        Ok(block)
    }
    /// Each signed request can consume allowance once. The complete batch commits under the archive lock.
    pub(crate) fn dispatch_batch(
        &self,
        caller: &Caller,
        root: Address,
        order: Signed<crate::screening::Batch>,
        addresses: &[Address],
        clock: impl FnOnce() -> Result<u64>,
    ) -> Result<(Vec<Vec<u8>>, u64)> {
        let authorization = order.body.authorization;
        let request = order.reference()?;
        let reader = caller
            .for_service(self.signer.credential(), Pattern::Command)?
            .id;
        self.stream.decide(|state, revision| {
            let (grant, used) = state.delivery(
                (root, reader, Purpose::Retrieval),
                Some(authorization),
                clock()?,
            )?;
            ensure!(
                !state.requests.contains(&request),
                "batch was already dispatched"
            );
            let mut blocks = Vec::with_capacity(addresses.len());
            let mut items = Vec::with_capacity(addresses.len());
            let mut bytes = 0;
            for address in addresses {
                let block = self.read_retained(state, root, *address)?;
                bytes += block.len() as u64;
                ensure!(
                    bytes <= grant.byte_limit.saturating_sub(*used),
                    "delivery byte limit exceeded"
                );
                items.push((*address, block.len() as u64));
                blocks.push(block);
            }
            Ok((
                Some(ArchiveEvent::BatchDispatched {
                    root,
                    reader,
                    authorization,
                    request,
                    items,
                    order: Some(Box::new(order)),
                }),
                (blocks, revision),
            ))
        })
    }
    /// The owner can recover its signed custody terms when issuing a delivery grant.
    pub fn inventory(&self, caller: &Caller, root: Address) -> Result<Signed<Inventory>> {
        let actor = caller.for_service(self.signer.credential(), Pattern::Query)?;
        self.stream
            .state()?
            .inventory
            .remove(&root)
            .filter(|r| r.body.owner == actor.id)
            .context("no retained inventory for caller")
    }
    pub fn balance(
        &self,
        caller: &Caller,
        root: Address,
        authorization: Address,
        authorized: crypto::Credential,
        clock: impl FnOnce() -> Result<u64>,
    ) -> Result<Signed<DeliveryBalance>> {
        let actor = caller.for_service(self.signer.credential(), Pattern::Query)?;
        let viewer = actor.id;
        ensure!(viewer == authorized.id, "viewer required");
        let state = self.stream.state()?;
        let observed_at = clock()?;
        let key = (root, viewer, Purpose::Retrieval);
        let spendable_bytes = if actor == authorized {
            state
                .delivery(key, Some(authorization), observed_at)
                .map_or(0, |(grant, used)| grant.byte_limit - used)
        } else {
            0
        };
        self.signer.sign(DeliveryBalance {
            root,
            viewer,
            authorization,
            observed_at,
            spendable_bytes,
            dispatched_bytes: state
                .dispatched
                .get(&(root, viewer, authorization))
                .copied()
                .unwrap_or(0),
        })
    }

    /// Recover the viewer's signed order and the quantities the archive committed together.
    pub(crate) fn dispatch_reports(
        &self,
        authorization: Option<Address>,
    ) -> Result<ArchiveReports> {
        use crate::screening::{Entry, Report, Side};
        let records = self.stream.project(Vec::new(), |rows, event| {
            if let ArchiveEvent::BatchDispatched {
                request,
                authorization: auth,
                items,
                order,
                ..
            } = event
                && authorization.is_none_or(|a| a == *auth)
            {
                rows.push((
                    *request,
                    order.clone(),
                    items.iter().map(|(_, bytes)| *bytes).collect::<Vec<_>>(),
                ));
            }
        })?;
        let mut evidence = ArchiveReports::default();
        for (request, order, sizes) in records {
            let Some(order) = order else {
                evidence.missing_orders.push(request);
                continue;
            };
            ensure!(
                order.reference()? == request,
                "stored order reference differs"
            );
            let entries = sizes
                .into_iter()
                .enumerate()
                .map(|(position, bytes)| -> Result<Entry> {
                    Ok(Entry {
                        position: u32::try_from(position)?,
                        bytes: u32::try_from(bytes)?,
                        coverage: None,
                    })
                })
                .collect::<Result<_>>()?;
            evidence.reports.push((
                *order,
                self.signer.sign(Report {
                    request,
                    side: Side::Sent,
                    entries,
                })?,
            ));
        }
        Ok(evidence)
    }

    pub fn traffic(&self) -> Result<Traffic> {
        self.stream.project(Traffic::default(), |view, event| {
            if let ArchiveEvent::BatchDispatched { items, .. } = event {
                view.retrieval_bytes += items.iter().map(|(_, bytes)| bytes).sum::<u64>();
            }
            if let ArchiveEvent::BlockDispatched { purpose, bytes, .. } = event {
                match purpose {
                    Purpose::Audit => view.audit_bytes += bytes,
                    Purpose::Retrieval => view.retrieval_bytes += bytes,
                }
            }
        })
    }
}
