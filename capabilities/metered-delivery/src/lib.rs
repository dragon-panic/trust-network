//! Signed screening terms, batch commitments, delivery reports and catalog lookup evidence.
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
/// Signed terms omit the default fixed-block profile. Including it changes the claim reference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlockProfile {
    #[default]
    KeruxFixed,
    LabArchive,
}
impl BlockProfile {
    fn is_default(&self) -> bool {
        *self == Self::KeruxFixed
    }
    pub fn accepts(self, bytes: u32) -> bool {
        match self {
            Self::KeruxFixed => matches!(bytes, 4096 | 262144),
            Self::LabArchive => (40..=objects::BLOCK as u32 + 40).contains(&bytes),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Terms {
    #[serde(default, skip_serializing_if = "BlockProfile::is_default")]
    pub block_profile: BlockProfile,
    pub session: Id,
    pub release: Address,
    pub viewer: Credential,
    pub payee: Id,
    pub delivery_picodollars_per_byte: u32,
    pub providers: Vec<Credential>,
    pub catalogs: Vec<Credential>,
    /// Maximum matched stored bytes across all authorized requests.
    pub allowance: u64,
    /// End of the logical file or timeline, in the offer's units.
    pub extent: u64,
    /// Units payable to the creator for complete coverage, in integer minor units.
    pub royalty: u64,
    pub referral_bps: u16,
}
impl Statement for Terms {
    const SCHEMA: &'static str = "screening/authorization/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Batch {
    pub authorization: Address,
    pub provider: Credential,
    pub nonce: Id,
    pub count: u32,
    pub list_digest: Address,
    /// Supplied only for a claim to the qualifying introduction.
    pub introduction: Option<Address>,
}
impl Statement for Batch {
    const SCHEMA: &'static str = "screening/batch/1";
}

impl Batch {
    /// Called by the selected host before dispatch. Only the digest goes to clearing.
    pub fn check_list(
        &self,
        host: Credential,
        salt: [u8; 32],
        addresses: &[Address],
    ) -> Result<()> {
        ensure!(
            self.provider == host
                && addresses.len() == self.count as usize
                && list_digest(salt, addresses)? == self.list_digest,
            "private block list differs from the order"
        );
        Ok(())
    }
}

pub fn list_digest(salt: [u8; 32], addresses: &[Address]) -> Result<Address> {
    ensure!(
        !addresses.is_empty() && addresses.len() <= 1024,
        "invalid batch count"
    );
    ensure!(
        addresses.iter().collect::<BTreeSet<_>>().len() == addresses.len(),
        "duplicate address"
    );
    let mut bytes = salt.to_vec();
    bytes.extend_from_slice(&(addresses.len() as u32).to_be_bytes());
    for address in addresses {
        bytes.extend_from_slice(address.as_bytes());
    }
    Ok(Address::of(&bytes))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub position: u32,
    pub bytes: u32,
    /// Reader-attested half-open logical range. Metadata carries no creator weight.
    pub coverage: Option<(u64, u64)>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Sent,
    Received,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub request: Address,
    pub side: Side,
    pub entries: Vec<Entry>,
}
impl Statement for Report {
    const SCHEMA: &'static str = "screening/report/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lookup {
    pub authorization: Address,
    pub tracker: Credential,
    pub nonce: Id,
}
impl Statement for Lookup {
    const SCHEMA: &'static str = "screening/lookup/1";
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub lookup: Address,
    pub providers: Vec<Credential>,
}
impl Statement for Answer {
    const SCHEMA: &'static str = "screening/answer/1";
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LookupReceipt {
    pub lookup: Address,
    pub answer: Address,
}
impl Statement for LookupReceipt {
    const SCHEMA: &'static str = "screening/lookup-received/1";
}

#[derive(Serialize, Deserialize)]
pub enum DiscoveryReport {
    Answer(Signed<Answer>),
    Received(Signed<LookupReceipt>),
}
