//! A provider quotes an exact retention inventory or a single block delivery.
//! Ciphertext addresses are independent of the customer's application.
pub use crate::group::{Coverage, Group};
pub use crate::merkle::{
    ManifestMask, ManifestPath, ManifestStock, PositionRange, RangeStock, RootOffer, VerifiedNode,
    VerifiedRange, merkle_key,
};
pub use crate::resource::{Layout, ResourceMask, Segment, resource_key};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use serde::{Deserialize, Serialize};

pub const BLOCK_LIMIT: usize = 256 * 1024;
pub const PART: usize = 128 * 1024;
pub const BATCH: usize = 512;
pub const QUOTE_SECONDS: u64 = 300;
pub const STAGE_SECONDS: u64 = 3600;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    pub hash: Address,
    pub bytes: u32,
}
impl Block {
    pub fn of(bytes: &[u8]) -> Result<Self> {
        ensure!(
            !bytes.is_empty() && bytes.len() <= BLOCK_LIMIT,
            "invalid block length"
        );
        Ok(Self {
            hash: Address::of(bytes),
            bytes: bytes.len() as u32,
        })
    }
    pub fn check(&self) -> Result<()> {
        ensure!(
            (1..=BLOCK_LIMIT).contains(&(self.bytes as usize)),
            "invalid block length"
        );
        Ok(())
    }
    /// Bound a standalone purchase before fetching the object. Only the
    /// hash and subsequent decoding establish that it is a valid node.
    pub fn paid_size(&self) -> bool {
        let n = self.bytes;
        matches!(n, 4096 | 262144)
            || (8..=2312).contains(&n) && (n - 8).is_multiple_of(36)
            || (112..=2344).contains(&n) && (n - 40).is_multiple_of(36)
    }
    pub fn part(&self, offset: u32) -> Result<usize> {
        self.check()?;
        ensure!(
            offset < self.bytes && (offset as usize).is_multiple_of(PART),
            "invalid part offset"
        );
        Ok(PART.min((self.bytes - offset) as usize))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Retention {
    pub agreement: Id,
    pub customer: Id,
    pub blocks: Vec<Block>,
    pub through: u64,
}
impl Retention {
    pub fn bytes(&self) -> Result<u64> {
        ensure!(
            (1..=BATCH).contains(&self.blocks.len())
                && self.blocks.windows(2).all(|p| p[0].hash < p[1].hash),
            "invalid retention inventory"
        );
        let mut sum = 0;
        for block in &self.blocks {
            block.check()?;
            sum += u64::from(block.bytes);
        }
        Ok(sum)
    }
    pub fn block(&self, hash: Address) -> Result<Block> {
        let i = self
            .blocks
            .binary_search_by_key(&hash, |b| b.hash)
            .map_err(|_| anyhow::anyhow!("block outside agreement"))?;
        Ok(self.blocks[i])
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terms {
    pub offer: Address,
    pub payout: Credential,
    pub price: u64,
    pub expires: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StorageQuote {
    pub retention: Retention,
    pub terms: Terms,
}
impl Statement for StorageQuote {
    const SCHEMA: &'static str = "archive/storage-quote/1";
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub quote: Address,
    pub inventory: Retention,
    pub bytes: u64,
}
impl Statement for Receipt {
    const SCHEMA: &'static str = "archive/inventory/1";
}
impl Receipt {
    pub fn check(signed: &Signed<Self>, provider: Credential, wanted: &Retention) -> Result<()> {
        signed.verify(provider)?;
        ensure!(
            signed.body.inventory == *wanted && signed.body.bytes == wanted.bytes()?,
            "incomplete retention coverage"
        );
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryQuote {
    pub block: Block,
    pub supply: Supply,
    pub terms: Terms,
}
/// A Stock dispatch must fail if the holding disappears. Only an OnDemand
/// quote allows the seller to source missing bytes when accepting Fetch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Supply {
    Stock,
    OnDemand,
}
impl Statement for DeliveryQuote {
    const SCHEMA: &'static str = "archive/delivery-quote/2";
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dispatch {
    pub buyer: Id,
    pub order: Id,
    pub quote: Address,
    pub block: Block,
    pub served: u64,
}
impl Statement for Dispatch {
    const SCHEMA: &'static str = "archive/dispatched/1";
}

#[derive(Serialize, Deserialize)]
pub enum Request {
    GraphQuoteV1(crate::graph::Request),
    GraphAcceptV1(Box<crate::graph::Funded>),
    GraphPartV1 {
        operation: Id,
        hash: Address,
        offset: u32,
    },
    GraphSettleV1(Box<crate::graph::Claim>),
    StorageQuote(Retention),
    Accept(Signed<StorageQuote>),
    Put {
        agreement: Id,
        hash: Address,
        offset: u32,
        bytes: Vec<u8>,
    },
    Finish(Id),
    Status(Id),
    /// Verified local inventory. Never consults another provider.
    Have(Address),
    /// Local manifest quote. Delivery still needs its own order.
    ManifestV1(Address),
    CoverageV1(ManifestPath),
    RangeV1(PositionRange),
    /// Replace the previous ordered group hint on this circuit.
    Describe(Group),
    DescribeResourceV1(Segment),
    /// Select a preapproved discovery context for this circuit.
    TrackV1(Box<protocol::directory::TrackerHint>),
    TrackRootV1(Address),
    /// Quote only verified inventory. Use for every upstream purchase.
    StockQuote(Address),
    /// May also quote an acquisition under the seller's standing policy.
    DeliveryQuote(Address),
    FundedFetch {
        funded: Box<crate::paid::Funded>,
        offset: u32,
    },
    Settle(Box<crate::paid::Claim>),
    Fetch {
        order: Id,
        quote: Signed<DeliveryQuote>,
        offset: u32,
    },
}

#[derive(Serialize, Deserialize)]
pub enum Reply {
    GraphQuoteV1(Box<Signed<crate::graph::Quote>>),
    GraphAcceptedV1(Signed<crate::graph::Receipt>),
    GraphPartV1 {
        block: Block,
        offset: u32,
        bytes: Vec<u8>,
    },
    StorageQuote(Signed<StorageQuote>),
    Staging {
        missing: Vec<Address>,
    },
    Stored,
    Inventory(Signed<Receipt>),
    Absent,
    Present(Block),
    CoverageV1(ManifestStock),
    RangeV1(RangeStock),
    Described(Address),
    TrackingV1(Id),
    TrackingRootV1(Address),
    DeliveryQuote(Signed<DeliveryQuote>),
    Settled(Box<crate::paid::Settlement>),
    Part {
        dispatch: Signed<Dispatch>,
        offset: u32,
        bytes: Vec<u8>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Description {
    Group(Group),
    Resource(Segment),
}
impl Description {
    pub fn hashes(&self) -> &[Address] {
        match self {
            Self::Group(g) => &g.hashes,
            Self::Resource(s) => &s.hashes,
        }
    }
    pub fn reference(&self) -> Result<Address> {
        match self {
            Self::Group(g) => {
                g.check()?;
                Ok(g.id)
            }
            Self::Resource(s) => s.reference(),
        }
    }
    pub fn key(&self) -> Address {
        match self {
            Self::Group(g) => g.id,
            Self::Resource(s) => resource_key(s.root),
        }
    }
}

/// Namespace the lookup separately from both the raw digest and the IRS GUID.
pub fn availability_key(hash: Address) -> Address {
    Address::of(&[b"archive/availability/1".as_slice(), hash.as_bytes()].concat())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Availability {
    pub provider: Id,
    pub hash: Address,
    pub offer: Address,
}
