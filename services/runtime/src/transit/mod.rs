//! Live transit is independent of queued delivery and content entitlement.
//! A provider registers one resource pool. Each buying workshop serializes
//! commitments in a separate stream under its own signed delegation.
pub mod budget;
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use serde::{Deserialize, Serialize};

/// Count bytes once at relay admission after link authentication, sequence,
/// lease and quota checks. This includes the service TLS envelope, excluding
/// link headers, QUIC overhead, transport retransmissions and control streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Meter {
    DownstreamAcceptedBytes,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Share {
    pub floor_bps: u64,
    pub ceiling_bps: u64,
    pub weight: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub pool: Id,
    pub version: u64,
    pub share: Share,
    pub meter: Meter,
    /// One cent per decimal GB equals one nanocent per accepted byte.
    pub cents_per_gb: u64,
    pub max_bytes: u64,
    pub from: u64,
    pub until: u64,
}
impl Statement for Offer {
    const SCHEMA: &'static str = "tn/transit-offer/1";
}
impl Offer {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.version > 0
                && self.share.weight > 0
                && self.share.ceiling_bps > 0
                && self.share.floor_bps <= self.share.ceiling_bps
                && self.max_bytes > 0
                && self.from < self.until,
            "invalid transit terms"
        );
        Ok(())
    }

    pub fn charge(&self, bytes: u64) -> Result<u64> {
        ensure!(bytes <= self.max_bytes, "transit quota exceeded");
        bytes
            .checked_mul(self.cents_per_gb)
            .context("price overflow")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Acceptance {
    pub request: Id,
    pub offer: Address,
    pub delegation: Address,
    pub beneficiary: Credential,
    pub bytes: u64,
    pub until: u64,
}
impl Statement for Acceptance {
    const SCHEMA: &'static str = "tn/transit-acceptance/1";
}

/// The carrier signs the cumulative final accepted count for one commitment.
/// A closing reading of zero also releases an unused reservation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FinalUsage {
    pub acceptance: Address,
    pub bytes: u64,
    pub at: u64,
}
impl Statement for FinalUsage {
    const SCHEMA: &'static str = "tn/transit-final-usage/1";
}

pub mod capacity;
pub mod carrier;
pub mod management;
pub mod path;
