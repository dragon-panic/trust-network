//! Sizes from completed private reads, writes and inventory changes. Work is opened
//! afresh for each network and persona. No guest values or filenames survive.
use super::Pin;
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
};
use trust_network::Address;

const MAX_SAMPLES: usize = 512;

struct Sample {
    pin: Pin,
    // Participant installations supply one complete total. A starter has
    // separate encrypted slots, so keep each observed size only once.
    slot: Option<Address>,
    count: usize,
    bytes: usize,
}

#[derive(Default)]
pub(in crate::desktop) struct Usage {
    pub(in crate::desktop) storage: RefCell<crate::desktop::measurements::Storage>,
    samples: RefCell<VecDeque<Sample>>,
}

impl Usage {
    pub(in crate::desktop) fn installations(
        &self,
        state: &crate::desktop::installed::State,
        owner: &crate::desktop::policy::Principal,
    ) {
        // An offloaded release still owns its drafts. A deleted or
        // superseded installation must retire its last logical reading.
        self.samples.borrow_mut().retain(|sample| {
            sample.slot.is_some() || state.entries.iter().any(|s| s.active.pin == sample.pin)
        });
        self.storage.borrow_mut().installations(state, owner);
    }

    pub(super) fn save<T: serde::Serialize>(
        &self,
        space: &local_storage::Space,
        pin: &Pin,
        name: &str,
        value: &T,
    ) -> anyhow::Result<()> {
        let before = space.allocated(name).ok();
        space.save(name, value)?;
        self.storage.borrow_mut().replace(
            pin,
            name == "titles",
            before,
            space.allocated(name).ok(),
        );
        Ok(())
    }

    pub(super) fn starter(&self, pin: &Pin, name: &str, length: Option<usize>) {
        self.observe(
            pin,
            Some(Address::of(name.as_bytes())),
            usize::from(length.is_some()),
            length.unwrap_or_default(),
        );
    }

    pub(in crate::desktop) fn participant(&self, pin: &Pin, count: usize, bytes: usize) {
        self.observe(pin, None, count, bytes);
        self.storage.borrow_mut().participant(pin, bytes);
    }

    fn observe(&self, pin: &Pin, slot: Option<Address>, count: usize, bytes: usize) {
        let mut samples = self.samples.borrow_mut();
        if let Some(i) = samples
            .iter()
            .rposition(|s| s.slot == slot && s.pin == *pin)
        {
            samples.remove(i);
        }
        if samples.len() == MAX_SAMPLES {
            samples.pop_front();
        }
        samples.push_back(Sample {
            pin: pin.clone(),
            slot,
            count,
            bytes,
        });
    }

    pub(in crate::desktop) fn totals(&self) -> Vec<(Pin, usize, usize)> {
        let samples = self.samples.borrow();
        let mut releases = HashMap::new();
        for sample in samples.iter() {
            let (count, bytes) = releases.entry(&sample.pin).or_insert((0, 0));
            *count += sample.count;
            *bytes += sample.bytes;
        }
        let mut totals = releases
            .into_iter()
            .map(|(pin, (count, bytes))| (pin.clone(), count, bytes))
            .collect::<Vec<_>>();
        totals.sort_unstable_by(|(a, ..), (b, ..)| {
            (a.display_name(), a.release_digest(), a.lineage).cmp(&(
                b.display_name(),
                b.release_digest(),
                b.lineage,
            ))
        });
        totals
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::sandbox;
    use trust_network::Id;

    #[test]
    fn measurements_replace_slots_and_distinguish_installations() {
        let bytes = include_bytes!("../../../../../applications/fixtures/notes.tnapp");
        let pin = Pin::new(&sandbox::verify(bytes).unwrap(), [3; 32]);
        let installed = pin.clone().participant(Id::from_bytes([2; 16]));
        let usage = Usage::default();
        usage.starter(&pin, "new", Some(12));
        usage.starter(&pin, "older", Some(7));
        usage.starter(&pin, "new", Some(3));
        usage.participant(&installed, 2, 60);
        usage.participant(&installed, 1, 42);
        assert_eq!(usage.totals(), [(pin.clone(), 2, 10), (installed, 1, 42)]);
        for i in 0..=MAX_SAMPLES {
            usage.starter(&pin, &i.to_string(), Some(1));
        }
        assert_eq!(usage.totals(), [(pin, MAX_SAMPLES, MAX_SAMPLES)]);
    }
}
