//! Household storage offers, agreements and receipts for sorted inventories of ciphertext blocks.
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Statement};
use crypto::{Signed, Wallet};
use inventory::market::{Block, DeliveryQuote, Terms};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provider {
    pub endpoint: PathBuf,
    pub payout: Credential,
    pub capacity: u64,
    pub period_seconds: u64,
    /// Whole lab credits per accepted inventory and period.
    pub installment: u64,
    /// Whole lab credits per started KiB on a verified delivery.
    pub credits_per_kib: u64,
}
impl Statement for Provider {
    const SCHEMA: &'static str = "swarm/provider-offer/1";
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stored {
    pub address: Address,
    pub bytes: u32,
}
/// The publisher signs its chosen provider, exact subset and interval. The immutable
/// offer supplies price, payout account and period duration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agreement {
    pub id: Id,
    pub offer: Address,
    pub start: u64,
    pub end: u64,
    pub inventory: Vec<Stored>,
}
impl Statement for Agreement {
    const SCHEMA: &'static str = "swarm/retention-agreement/2";
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadReceipt {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prepayment: Option<Address>,
    pub agreement: Address,
    pub inventory: Address,
    pub block_count: u64,
    pub stored_bytes: u64,
}
impl Statement for UploadReceipt {
    const SCHEMA: &'static str = "swarm/upload-receipt/1";
}

pub fn inventory(items: &[Stored]) -> Result<(Address, u64)> {
    ensure!(
        !items.is_empty() && items.len() <= 4096,
        "inventory outside participant limits"
    );
    ensure!(
        items.windows(2).all(|p| p[0].address < p[1].address),
        "inventory must be sorted and distinct"
    );
    let mut hash = Sha256::new();
    hash.update((items.len() as u64).to_be_bytes());
    let mut bytes = 0;
    for item in items {
        ensure!(
            matches!(item.bytes, 4096 | 262144),
            "unsupported stored block size"
        );
        hash.update(item.address.as_bytes());
        bytes += u64::from(item.bytes);
    }
    Ok((Address::from_bytes(hash.finalize().into()), bytes))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quote(pub Signed<DeliveryQuote>);
impl Quote {
    pub fn issue(
        host: &Wallet,
        profile: &Signed<Provider>,
        item: Stored,
        expires: u64,
    ) -> Result<Self> {
        let price = (u64::from(item.bytes).div_ceil(1024))
            .checked_mul(profile.body.credits_per_kib)
            .context("delivery fee overflow")?;
        Ok(Self(host.sign(DeliveryQuote {
            block: Block {
                hash: item.address,
                bytes: item.bytes,
            },
            terms: Terms {
                offer: profile.reference()?,
                payout: profile.body.payout,
                price,
                expires,
            },
        })?))
    }
    pub fn item(&self) -> Stored {
        Stored {
            address: self.0.body.block.hash,
            bytes: self.0.body.block.bytes,
        }
    }
    pub fn expires(&self) -> u64 {
        self.0.body.terms.expires
    }
    pub fn price(&self, profile: &Signed<Provider>) -> Result<u64> {
        self.0.verify(profile.issuer)?;
        let t = &self.0.body.terms;
        let bytes = self.0.body.block.bytes;
        ensure!(
            t.offer == profile.reference()?
                && t.payout == profile.body.payout
                && matches!(bytes, 4096 | 262144)
                && u64::from(bytes)
                    .div_ceil(1024)
                    .checked_mul(profile.body.credits_per_kib)
                    == Some(t.price),
            "invalid provider quote"
        );
        Ok(t.price)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub session: Id,
    pub ceiling: u64,
    pub quote: Quote,
}
impl Statement for Order {
    const SCHEMA: &'static str = "swarm/block-order/2";
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ack {
    pub dispatch: Address,
    pub item: Stored,
}
impl Statement for Ack {
    const SCHEMA: &'static str = "swarm/block-verified/1";
}
