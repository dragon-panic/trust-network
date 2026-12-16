//! Untrusted group descriptions live on one circuit. The per-operator
//! admission window is independent of circuit count and inventory.
use crate::distribution::{Buyer, Lead};
use anyhow::{Result, ensure};
use crypto::{Address, Id};
use market::{Group, GroupOffer};
use protocol::profiles::DIRECTORY;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
    time::Duration,
};

#[derive(Default)]
pub struct Admissions {
    minute: u64,
    total: usize,
    callers: BTreeMap<Id, usize>,
    overlaps: BTreeMap<Address, BTreeSet<Address>>,
}

impl Admissions {
    pub fn accept(&mut self, actor: Id, group: &Group, now: u64) -> Result<()> {
        if now / 60 > self.minute {
            *self = Self {
                minute: now / 60,
                ..Self::default()
            };
        }
        ensure!(
            self.total < 4096 && self.callers.get(&actor).copied().unwrap_or(0) < 256,
            "group allowance exhausted"
        );
        ensure!(
            group.hashes.iter().all(|h| self
                .overlaps
                .get(h)
                .is_none_or(|ids| ids.len() < 8 || ids.contains(&group.id))),
            "too many groups per hash"
        );
        for hash in &group.hashes {
            self.overlaps.entry(*hash).or_default().insert(group.id);
        }
        *self.callers.entry(actor).or_default() += 1;
        self.total += 1;
        Ok(())
    }
}

struct Current {
    group: Group,
    offers: Vec<GroupOffer>,
    missed: BTreeSet<Address>,
    refresh: u64,
}

#[derive(Default)]
pub struct Session(Mutex<Option<Current>>);

impl Session {
    pub fn replace(&self, group: Group) {
        *self.0.lock().unwrap() = Some(Current {
            group,
            offers: vec![],
            missed: BTreeSet::new(),
            refresh: 0,
        });
    }

    pub fn membership(&self, hash: Address) -> Option<Group> {
        self.0
            .lock()
            .unwrap()
            .as_ref()
            .filter(|c| c.group.hashes.contains(&hash))
            .map(|c| c.group.clone())
    }

    /// Do not keep a dishonest mask in front of a working individual listing.
    pub fn discard_leads(&self, hash: Address) -> bool {
        let mut current = self.0.lock().unwrap();
        let Some(c) = current.as_mut() else {
            return false;
        };
        let Some(i) = c.group.hashes.iter().position(|&h| h == hash) else {
            return false;
        };
        c.offers.iter().any(|ad| ad.coverage.includes(i)) && c.missed.insert(hash)
    }

    // The circuit serves one request at a time. Cache verified responses
    // only within this description, never past the earliest record expiry.
    pub fn candidates(&self, buyer: &Buyer<'_>, hash: Address, lookup: &[Id]) -> Vec<Lead> {
        let mut current = self.0.lock().unwrap();
        let Some(c) = current.as_mut() else {
            return vec![];
        };
        let Some(pos) = c.group.hashes.iter().position(|&h| h == hash) else {
            return vec![];
        };
        let Ok(now) = types::now() else { return vec![] };
        if now >= c.refresh {
            c.offers.clear();
            c.missed.clear();
            c.refresh = now + 15;
            for &id in lookup {
                let query = || -> Result<_> {
                    let peer = buyer.network.locate(id, DIRECTORY)?.credential;
                    let mut client = buyer.network.directory(buyer.owner, peer)?;
                    market::discover_group(&mut client, &c.group, 2)
                };
                if let Ok((offers, complete)) =
                    transport::pipe::with_timeout(Duration::from_secs(5), query)
                {
                    for ad in offers {
                        if ad.provider != buyer.owner.id() {
                            c.refresh = c.refresh.min(ad.expires);
                            c.offers.push(ad);
                        }
                    }
                    if !complete {
                        c.refresh = c.refresh.min(now + 2);
                    }
                } else {
                    c.refresh = c.refresh.min(now + 2);
                }
            }
        }
        let Ok(now) = types::now() else { return vec![] };
        if c.missed.contains(&hash) {
            return vec![];
        }
        let mut leads = Vec::new();
        for ad in &c.offers {
            if ad.expires > now && ad.coverage.includes(pos) {
                let count = ad.coverage.mask.iter().map(|b| b.count_ones()).sum::<u32>();
                leads.push((
                    std::cmp::Reverse(count),
                    Lead {
                        id: ad.provider,
                        offer: Some(ad.coverage.offer),
                    },
                ));
            }
        }
        leads.sort_by_key(|(n, _)| *n);
        leads.into_iter().map(|(_, lead)| lead).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlapping_hints_are_bounded_across_clients_and_do_not_query_stock() -> Result<()> {
        let mut admissions = Admissions::default();
        let hash = Address::of(b"overlap");
        let actor = Id::new()?;
        let mut accepted = 0;
        for i in 0..3000u32 {
            let group = Group::new(64, &[hash, Address::of(&i.to_be_bytes())])?;
            if admissions.accept(actor, &group, 1).is_ok() {
                accepted += 1;
            }
        }
        assert_eq!(accepted, 8);
        assert_eq!(admissions.overlaps.len(), 9);
        let next = Group::new(64, &[hash])?;
        assert!(admissions.accept(Id::new()?, &next, 2).is_err());
        for _ in 0..256 {
            admissions.accept(actor, &next, 60)?;
        }
        assert!(admissions.accept(actor, &next, 60).is_err());
        Ok(())
    }
}
