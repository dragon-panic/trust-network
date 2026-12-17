//! Untrusted group descriptions live on one circuit. The per-operator
//! admission window is independent of circuit count and inventory.
use anyhow::{Result, ensure};
use crypto::{Address, Id};
use market::{Description, Group};

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
    sync::OnceLock,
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

#[derive(Default)]
pub struct Session {
    pub primary: OnceLock<Option<Id>>,
    pub root: OnceLock<Address>,
    group: Mutex<Option<Description>>,
    pub quote: Mutex<Option<(Address, Vec<crate::distribution::Lead>)>>,
}

impl Session {
    pub fn context(&self) -> Option<Id> {
        *self.primary.get_or_init(|| None)
    }
    pub fn replace(&self, group: Description) {
        *self.group.lock().unwrap() = Some(group);
        self.quote.lock().unwrap().take();
    }

    pub fn membership(&self, hash: Address) -> Option<Description> {
        self.group
            .lock()
            .unwrap()
            .as_ref()
            .filter(|g| g.hashes().contains(&hash))
            .cloned()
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
