use super::{Provider, Stored};
use crate::{
    cas::Blocks,
    circuit::{Caller, Pattern},
    crypto::{Address, Credential, Id, Signed, Statement, Wallet},
    store::{Aggregate, Stream},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

/// The publisher signs its chosen provider, exact subset and interval. The immutable
/// offer supplies price, payout account and period duration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agreement {
    pub id: Id,
    pub offer: Address,
    pub root: Address,
    pub start: u64,
    pub end: u64,
    pub inventory: Vec<Stored>,
}
impl Statement for Agreement {
    const SCHEMA: &'static str = "swarm/retention-agreement/1";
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

pub(crate) fn inventory(items: &[Stored]) -> Result<(Address, u64)> {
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

#[derive(Serialize, Deserialize)]
enum Event {
    DeliveryPermitted(Signed<super::delivery::Permit>),
    Renewable(Address, Id),
    Dispatched(Address),
    ExposureLimit(u64),
    Sent {
        request: Address,
        dispatch: Address,
        viewer: Credential,
        item: Stored,
    },
    Acknowledged(Signed<super::delivery::Ack>),
    Accepted(Signed<Agreement>),
    FundingAttached {
        agreement: Signed<Agreement>,
        prepayment: Address,
    },
    Retained(Signed<UploadReceipt>),
    AuditSampled {
        agreement: Address,
        period: u64,
    },
    Ended(Address),
}
#[derive(Default, Serialize, Deserialize)]
struct State {
    renewable: std::collections::BTreeSet<(Address, Id)>,
    limit: Option<u64>,
    #[serde(with = "crate::store::pairs")]
    awaiting: BTreeMap<Address, (Credential, Stored)>,
    #[serde(with = "crate::store::pairs")]
    grants: BTreeMap<(Address, Id), Signed<super::delivery::Permit>>,
    dispatched: std::collections::BTreeSet<Address>,
    #[serde(with = "crate::store::pairs")]
    agreements: BTreeMap<Address, Signed<Agreement>>,
    #[serde(with = "crate::store::pairs")]
    ids: BTreeMap<Id, Address>,
    #[serde(with = "crate::store::pairs")]
    funded: BTreeMap<Address, Address>,
    #[serde(with = "crate::store::pairs")]
    receipts: BTreeMap<Address, Signed<UploadReceipt>>,
    sampled: std::collections::BTreeSet<(Address, u64)>,
    ended: std::collections::BTreeSet<Address>,
}
impl Aggregate for State {
    const PROJECT: bool = true;
    fn encode(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec(self)?)
    }
    fn restore(bytes: &[u8]) -> Result<Self> {
        Ok(serde_json::from_slice(bytes)?)
    }
    type Event = Event;
    fn apply(&mut self, e: &Event) {
        match e {
            Event::Renewable(agreement, viewer) => {
                self.renewable.insert((*agreement, *viewer));
            }
            Event::DeliveryPermitted(p) => {
                self.grants
                    .insert((p.body.agreement, p.body.viewer.id), p.clone());
            }
            Event::ExposureLimit(limit) => self.limit = Some(*limit),
            Event::Sent {
                request,
                dispatch,
                viewer,
                item,
            } => {
                self.dispatched.insert(*request);
                self.awaiting.insert(*dispatch, (*viewer, *item));
            }
            Event::Acknowledged(ack) => {
                self.awaiting.remove(&ack.body.dispatch);
            }
            Event::Dispatched(r) => {
                self.dispatched.insert(*r);
            }
            Event::Accepted(a) | Event::FundingAttached { agreement: a, .. } => {
                let reference = a.reference().expect("serializable agreement");
                if let Event::FundingAttached { prepayment, .. } = e {
                    self.funded.insert(reference, *prepayment);
                }
                self.ids.insert(a.body.id, reference);
                self.agreements.insert(reference, a.clone());
            }
            Event::Retained(r) => {
                self.receipts.insert(r.body.agreement, r.clone());
            }
            Event::AuditSampled { agreement, period } => {
                self.sampled.insert((*agreement, *period));
            }
            Event::Ended(r) => {
                self.ended.insert(*r);
            }
        }
    }
}
impl State {
    fn live(&self, now: u64) -> BTreeMap<Address, u32> {
        self.agreements
            .iter()
            .filter(|(r, a)| !self.ended.contains(r) && now < a.body.end)
            .flat_map(|(_, a)| a.body.inventory.iter().map(|b| (b.address, b.bytes)))
            .collect()
    }
    fn active_owner(&self, r: Address, actor: Credential, now: u64) -> Result<&Agreement> {
        let a = self
            .agreements
            .get(&r)
            .context("unknown custody agreement")?;
        ensure!(
            a.issuer == actor && !self.ended.contains(&r) && now < a.body.end,
            "inactive or unauthorized custody agreement"
        );
        Ok(&a.body)
    }
}

pub(super) type CustodyStatus = (Option<Address>, Option<Signed<UploadReceipt>>);

pub struct Custody<'a> {
    wallet: &'a Wallet,
    profile: &'a Signed<Provider>,
    stream: Stream<State>,
    directory: PathBuf,
}
impl<'a> Custody<'a> {
    pub fn at(dir: &Path, wallet: &'a Wallet, profile: &'a Signed<Provider>) -> Result<Self> {
        profile.verify(wallet.credential())?;
        Ok(Self {
            wallet,
            profile,
            stream: Stream::new(dir.join("custody")),
            directory: dir.join("blocks"),
        })
    }
    pub fn rebuild(&self) -> Result<Address> {
        self.stream.rebuild()
    }
    pub(super) fn accept(
        &self,
        caller: &Caller,
        agreement: Signed<Agreement>,
        prepayment: Option<Address>,
        now: u64,
    ) -> Result<Address> {
        let actor = caller.for_service(self.wallet.credential(), Pattern::Command)?;
        agreement.verify(actor)?;
        ensure!(
            self.profile.body.installment == 0 || prepayment.is_some(),
            "priced custody requires a funded installment"
        );
        let a = &agreement.body;
        let r = agreement.reference()?;
        inventory(&a.inventory)?;
        ensure!(
            a.offer == self.profile.reference()?
                && a.end > a.start
                && a.end > now
                && (a.end - a.start).is_multiple_of(self.profile.body.period_seconds),
            "invalid storage offer or period"
        );
        self.stream.decide(|state, _| {
            let a = &agreement.body;
            if let Some(old) = state.ids.get(&a.id) {
                ensure!(
                    *old == r && !state.ended.contains(&r),
                    "agreement identity conflict or ended"
                );
                ensure!(
                    state.funded.get(&r).copied() == prepayment,
                    "custody funding conflict"
                );
                return Ok((None, r));
            }
            let mut allocated = state.live(now);
            self.reclaim(&allocated)?;
            for b in &a.inventory {
                ensure!(
                    allocated
                        .insert(b.address, b.bytes)
                        .is_none_or(|prior| prior == b.bytes),
                    "conflicting block length"
                );
            }
            ensure!(
                allocated.values().map(|n| u64::from(*n)).sum::<u64>()
                    <= self.profile.body.capacity,
                "insufficient provider capacity"
            );
            Ok((
                Some(match prepayment {
                    Some(prepayment) => Event::FundingAttached {
                        agreement,
                        prepayment,
                    },
                    None => Event::Accepted(agreement),
                }),
                r,
            ))
        })
    }
    pub(super) fn status(&self, caller: &Caller, r: Address) -> Result<Option<CustodyStatus>> {
        let actor = caller.for_service(self.wallet.credential(), Pattern::Query)?;
        let state = self.stream.state()?;
        let Some(a) = state.agreements.get(&r) else {
            return Ok(None);
        };
        ensure!(a.issuer == actor, "inventory owner required");
        Ok(Some((
            state.funded.get(&r).copied(),
            state.receipts.get(&r).cloned(),
        )))
    }
    pub(super) fn audit(
        &self,
        caller: &Caller,
        auditor: Credential,
        challenge: &Signed<super::retention::Challenge>,
        now: u64,
    ) -> Result<super::retention::Sample> {
        use super::retention::{Observation, Sample};
        let actor = caller.for_service(self.wallet.credential(), Pattern::Command)?;
        ensure!(actor == auditor, "named observer required");
        challenge.verify(actor)?;
        let c = &challenge.body;
        self.stream.decide(|s, _| {
            let a = s
                .agreements
                .get(&c.agreement)
                .context("unknown agreement")?;
            ensure!(
                s.funded.contains_key(&c.agreement)
                    && s.receipts.contains_key(&c.agreement)
                    && !s.ended.contains(&c.agreement),
                "funded live custody required"
            );
            let (start, end) = super::settlement::interval(&self.profile.body, &a.body, c.period)?;
            ensure!(
                start <= c.issued && c.issued <= now && now < end,
                "outside audit window"
            );
            ensure!(
                !s.sampled.contains(&(c.agreement, c.period)),
                "period audit already served"
            );
            let item = c.item(&a.body)?;
            let bytes = Blocks::at(&self.directory)
                .get(item.address)
                .ok()
                .filter(|b| b.len() == item.bytes as usize);
            let attestation = self.wallet.sign(Observation {
                challenge: challenge.reference()?,
                address: item.address,
                served: now,
                present: bytes.is_some(),
            })?;
            Ok((
                Some(Event::AuditSampled {
                    agreement: c.agreement,
                    period: c.period,
                }),
                Sample { attestation, bytes },
            ))
        })
    }
    pub fn put(
        &self,
        caller: &Caller,
        r: Address,
        address: Address,
        block: &[u8],
        now: u64,
    ) -> Result<()> {
        let actor = caller.for_service(self.wallet.credential(), Pattern::Command)?;
        self.stream.decide(|s, _| {
            let items = &s.active_owner(r, actor, now)?.inventory;
            let i = items
                .binary_search_by_key(&address, |b| b.address)
                .ok()
                .context("block outside inventory")?;
            ensure!(
                block.len() == items[i].bytes as usize,
                "wrong contracted length"
            );
            Blocks::at(&self.directory).put(address, block)?;
            Ok((None, ()))
        })
    }
    pub fn finish(&self, caller: &Caller, r: Address, now: u64) -> Result<Signed<UploadReceipt>> {
        let actor = caller.for_service(self.wallet.credential(), Pattern::Command)?;
        self.stream.decide(|s, _| {
            let a = s.active_owner(r, actor, now)?;
            if let Some(old) = s.receipts.get(&r) {
                return Ok((None, old.clone()));
            }
            let store = Blocks::at(&self.directory);
            for b in &a.inventory {
                ensure!(
                    store.get(b.address)?.len() == b.bytes as usize,
                    "stored length differs"
                );
            }
            let (inventory, stored_bytes) = inventory(&a.inventory)?;
            let receipt = self.wallet.sign(UploadReceipt {
                prepayment: s.funded.get(&r).copied(),
                agreement: r,
                inventory,
                block_count: a.inventory.len() as u64,
                stored_bytes,
            })?;
            Ok((Some(Event::Retained(receipt.clone())), receipt))
        })
    }
    pub fn end(&self, caller: &Caller, r: Address) -> Result<()> {
        let actor = caller.for_service(self.wallet.credential(), Pattern::Command)?;
        self.stream.decide(|s, _| {
            ensure!(
                s.agreements.get(&r).is_some_and(|a| a.issuer == actor),
                "inventory owner required"
            );
            Ok(((!s.ended.contains(&r)).then_some(Event::Ended(r)), ()))
        })
    }
    /// Operator maintenance under the same lock as reserving space and installing blocks.
    pub fn sweep(&self, now: u64) -> Result<u64> {
        self.stream
            .decide(|s, _| Ok((None, self.reclaim(&s.live(now))?)))
    }
    fn reclaim(&self, refs: &BTreeMap<Address, u32>) -> Result<u64> {
        let mut freed = 0;
        if self.directory.try_exists()? {
            for file in self.directory.read_dir()? {
                let file = file?;
                if let Some(a) = file
                    .file_name()
                    .to_str()
                    .and_then(|s| s.parse::<Address>().ok())
                    && !refs.contains_key(&a)
                {
                    let n = file.metadata()?.len();
                    std::fs::remove_file(file.path())?;
                    freed += n;
                }
            }
        }
        Ok(freed)
    }
    pub fn have(
        &self,
        caller: &Caller,
        root: Address,
        addresses: &[Address],
        now: u64,
    ) -> Result<Vec<bool>> {
        caller.for_service(self.wallet.credential(), Pattern::Query)?;
        self.available(Some(root), addresses, now)
    }
    pub(crate) fn available(
        &self,
        root: Option<Address>,
        addresses: &[Address],
        now: u64,
    ) -> Result<Vec<bool>> {
        ensure!(
            !addresses.is_empty()
                && addresses.len() <= 1024
                && addresses
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    == addresses.len(),
            "invalid Have list"
        );
        let s = self.stream.state()?;
        let active = s
            .agreements
            .iter()
            .filter(|(r, a)| {
                s.receipts.contains_key(r)
                    && !s.ended.contains(r)
                    && root.is_none_or(|root| a.body.root == root)
                    && a.body.start <= now
                    && now < a.body.end
            })
            .map(|(_, a)| &a.body.inventory)
            .collect::<Vec<_>>();
        addresses
            .iter()
            .map(|address| {
                Ok(active
                    .iter()
                    .any(|items| items.binary_search_by_key(address, |b| b.address).is_ok())
                    && self.directory.join(address.to_string()).try_exists()?)
            })
            .collect()
    }
}

mod transfer;
