//! Match dispatch and receipt positions once per request and project delivery fees,
//! creator earnings and catalog referrals from the signed evidence.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
use {
    crypto::{Address, Credential, Id, Signed},
    store::{Aggregate, Stream},
};

pub use keydesk as access;
pub use metering::*;
#[derive(Serialize, Deserialize)]
pub enum Event {
    Opened(Signed<Terms>),
    Requested(Signed<Batch>),
    Reported(Signed<Report>),
    LookupFiled(Box<(Signed<Lookup>, DiscoveryReport)>),
}

#[derive(Default, Copy, Clone)]
struct Position {
    sent: Option<Entry>,
    received: Option<Entry>,
    disputed: bool,
    credited: bool,
}
impl Position {
    fn record(&mut self, side: Side, entry: Entry) -> Option<Entry> {
        let slot = match side {
            Side::Sent => &mut self.sent,
            Side::Received => &mut self.received,
        };
        if slot.is_some_and(|prior| prior != entry) {
            self.disputed = true;
        } else {
            *slot = Some(entry);
        }
        let (sent, received) = (self.sent?, self.received?);
        self.disputed |= sent.bytes != received.bytes;
        if self.credited || self.disputed {
            return None;
        }
        self.credited = true;
        Some(received)
    }
}
#[derive(Default)]
pub struct State {
    terms: Option<Signed<Terms>>,
    batches: BTreeMap<Address, Signed<Batch>>,
    positions: BTreeMap<(Address, u32), Position>,
    evidence: BTreeSet<Address>,
    answers: BTreeMap<Address, Signed<Answer>>,
    lookup_receipts: BTreeSet<(Address, Address)>,
    selections: BTreeSet<(Address, Id)>,
    ranges: Vec<(u64, u64)>,
    pub delivered: BTreeMap<Id, u64>,
}
impl State {
    fn observe(&mut self, report: &Report) {
        let batch = &self.batches[&report.request].body;
        for entry in &report.entries {
            let p = self
                .positions
                .entry((report.request, entry.position))
                .or_default();
            if let Some(received) = p.record(report.side, *entry) {
                *self.delivered.entry(batch.provider.id).or_default() += u64::from(received.bytes);
                if let Some(range) = received.coverage {
                    self.ranges.push(range);
                    if let Some(answer) = batch.introduction {
                        self.selections.insert((answer, batch.provider.id));
                    }
                }
            }
        }
    }
    pub fn statement(&self) -> Result<Allocation> {
        let terms = &self.terms.as_ref().context("unknown screening")?.body;
        let mut intervals = self.ranges.clone();
        intervals.sort_unstable();
        let mut end = 0;
        let mut covered = 0;
        for (a, b) in intervals {
            covered += b.saturating_sub(end.max(a));
            end = end.max(b);
        }
        let gross =
            (u128::from(terms.royalty) * u128::from(covered) / u128::from(terms.extent)) as u64;
        let fee = if self.selections.is_empty() {
            0
        } else {
            (u128::from(gross) * u128::from(terms.referral_bps) / 10_000) as u64
        };
        let mut trackers = BTreeSet::new();
        let mut pending = false;
        for (reference, host) in &self.selections {
            match self.answers.get(reference) {
                Some(answer)
                    if self
                        .lookup_receipts
                        .contains(&(answer.body.lookup, *reference))
                        && answer.body.providers.iter().any(|h| h.id == *host) =>
                {
                    trackers.insert(answer.issuer.id);
                }
                _ => pending = true,
            }
        }
        let referral = if trackers.len() == 1 && !pending {
            trackers.first().copied()
        } else {
            None
        };
        let provider_picodollars = self
            .delivered
            .iter()
            .map(|(id, bytes)| {
                (
                    *id,
                    u128::from(*bytes) * u128::from(terms.delivery_picodollars_per_byte),
                )
            })
            .collect();
        Ok(Allocation {
            payee: terms.payee,
            provider_picodollars,
            covered,
            author: gross - fee,
            referral: referral.map(|id| (id, fee)),
            held: if referral.is_none() { fee } else { 0 },
            disputes: self.positions.values().filter(|p| p.disputed).count(),
            remaining: terms
                .allowance
                .checked_sub(self.delivered.values().sum())
                .context("shared delivery allowance exceeded")?,
        })
    }
}
#[derive(Debug, PartialEq, Eq)]
pub struct Allocation {
    pub payee: Id,
    pub provider_picodollars: BTreeMap<Id, u128>,
    pub covered: u64,
    pub author: u64,
    pub referral: Option<(Id, u64)>,
    pub held: u64,
    pub remaining: u64,
    pub disputes: usize,
}

impl Aggregate for State {
    type Event = Event;
    fn apply(&mut self, event: &Event) {
        match event {
            Event::Opened(t) => self.terms = Some(t.clone()),
            Event::Requested(b) => {
                self.batches
                    .insert(b.reference().expect("serializable batch"), b.clone());
            }
            Event::Reported(r) => {
                self.evidence
                    .insert(r.reference().expect("serializable report"));
                self.observe(&r.body);
            }
            Event::LookupFiled(e) => match &e.1 {
                DiscoveryReport::Answer(a) => {
                    self.answers
                        .insert(a.reference().expect("serializable answer"), a.clone());
                }
                DiscoveryReport::Received(r) => {
                    self.lookup_receipts.insert((r.body.lookup, r.body.answer));
                }
            },
        }
    }
}

pub struct Screening {
    stream: Stream<State>,
    authorization: Address,
}
impl Screening {
    /// The caller selects the trusted issuer of the allowance independently.
    pub fn open(root: &Path, authority: Credential, terms: &Signed<Terms>) -> Result<Self> {
        terms.verify(authority)?;
        ensure!(
            terms.body.extent > 0
                && terms.body.referral_bps <= 10_000
                && !terms.body.providers.is_empty(),
            "invalid screening terms"
        );
        let service = Self::at(root, authority, terms)?;
        let stream = &service.stream;
        stream.decide(|s, _| {
            ensure!(
                s.terms.as_ref().is_none_or(|prior| prior == terms),
                "screening terms conflict"
            );
            Ok((s.terms.is_none().then(|| Event::Opened(terms.clone())), ()))
        })?;
        Ok(service)
    }
    fn at(root: &Path, authority: Credential, terms: &Signed<Terms>) -> Result<Self> {
        Ok(Self {
            stream: Stream::new(
                root.join(authority.id.to_string())
                    .join("screenings")
                    .join(terms.body.session.to_string()),
            ),
            authorization: terms.reference()?,
        })
    }
    pub fn existing(root: &Path, authority: Credential, terms: &Signed<Terms>) -> Result<Self> {
        terms.verify(authority)?;
        let service = Self::at(root, authority, terms)?;
        ensure!(
            service.stream.state()?.terms.as_ref() == Some(terms),
            "unknown screening authorization"
        );
        Ok(service)
    }
    pub fn request(&self, batch: Signed<Batch>) -> Result<Address> {
        let reference = batch.reference()?;
        self.stream.decide(|s, _| {
            let t = &s.terms.as_ref().context("missing authorization")?.body;
            batch.verify(t.viewer)?;
            ensure!(
                batch.body.authorization == self.authorization
                    && t.providers.contains(&batch.body.provider)
                    && (1..=1024).contains(&batch.body.count),
                "batch outside authorization"
            );
            ensure!(
                !s.batches
                    .values()
                    .any(|b| b.body.nonce == batch.body.nonce && b != &batch),
                "request nonce conflict"
            );
            Ok((
                (!s.batches.contains_key(&reference)).then_some(Event::Requested(batch)),
                reference,
            ))
        })
    }
    pub fn report(&self, report: Signed<Report>) -> Result<()> {
        self.stream.decide(|s, _| {
            let batch = &s
                .batches
                .get(&report.body.request)
                .context("unknown batch")?
                .body;
            let t = &s.terms.as_ref().context("missing authorization")?.body;
            report.verify(match report.body.side {
                Side::Sent => batch.provider,
                Side::Received => t.viewer,
            })?;
            let reference = report.reference()?;
            if s.evidence.contains(&reference) {
                return Ok((None, ()));
            }
            let mut seen = BTreeSet::new();
            let mut debit = 0u64;
            ensure!(
                !report.body.entries.is_empty()
                    && report.body.entries.len() <= batch.count as usize,
                "invalid report length"
            );
            for e in &report.body.entries {
                ensure!(
                    seen.insert(e.position)
                        && e.position < batch.count
                        && t.block_profile.accepts(e.bytes),
                    "invalid block position or size"
                );
                ensure!(
                    e.coverage
                        .is_none_or(|(a, b)| report.body.side == Side::Received
                            && a < b
                            && b <= t.extent),
                    "invalid reported coverage"
                );
                let mut position = s
                    .positions
                    .get(&(report.body.request, e.position))
                    .copied()
                    .unwrap_or_default();
                if let Some(matched) = position.record(report.body.side, *e) {
                    debit += u64::from(matched.bytes);
                }
            }
            ensure!(
                debit <= t.allowance - s.delivered.values().sum::<u64>(),
                "shared delivery allowance exceeded"
            );
            Ok((Some(Event::Reported(report)), ()))
        })
    }
    pub fn file_lookup(&self, lookup: Signed<Lookup>, report: DiscoveryReport) -> Result<()> {
        self.stream.decide(|s, _| {
            let t = &s.terms.as_ref().context("missing authorization")?.body;
            lookup.verify(t.viewer)?;
            ensure!(
                lookup.body.authorization == self.authorization
                    && t.catalogs.contains(&lookup.body.tracker),
                "unrecognized catalog or session"
            );
            let reference = lookup.reference()?;
            let duplicate = match &report {
                DiscoveryReport::Answer(a) => {
                    a.verify(lookup.body.tracker)?;
                    ensure!(
                        a.body.lookup == reference
                            && a.body
                                .providers
                                .iter()
                                .all(|host| t.providers.contains(host)),
                        "ineligible lookup or candidate"
                    );
                    s.answers.contains_key(&a.reference()?)
                }
                DiscoveryReport::Received(r) => {
                    r.verify(t.viewer)?;
                    ensure!(r.body.lookup == reference, "lookup evidence mismatch");
                    s.lookup_receipts.contains(&(reference, r.body.answer))
                }
            };
            Ok((
                (!duplicate).then(|| Event::LookupFiled(Box::new((lookup, report)))),
                (),
            ))
        })
    }
    pub fn state(&self) -> Result<State> {
        self.stream.state()
    }
}
