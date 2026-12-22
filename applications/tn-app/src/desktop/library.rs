//! The host resolves one-use permissions against the current adapter.
use super::{Context, policy::Pin};
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Revision {
    pub owner: Context,
    pub id: u64,
    pub version: u64,
    pub schema: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    pub instance: u64,
    pub package: Pin,
    pub context: Context,
    pub resource: Revision,
    pub verb: &'static str,
}

// A successful check moves this authorization into the single dispatch.
pub struct Permit(Operation);
impl Operation {
    pub fn decide(self, yes: bool) -> Option<Permit> {
        yes.then_some(Permit(self))
    }
}

#[derive(Default)]
pub struct Library {
    pub work: Option<super::work::Work>,
    text: HashMap<Revision, String>,
    pub reads: u64,
    pub writes: u64,
    pub lists: u64,
    pub lose_reply: bool,
    pub unknown: Option<Revision>,
}

impl Library {
    pub fn open(work: Option<super::work::Work>) -> Self {
        Self {
            work,
            ..Self::default()
        }
    }
    pub fn notes(&mut self, owner: Context) -> Option<Vec<Revision>> {
        self.lists += 1;
        if let Some(work) = &mut self.work {
            return work.notes.as_mut().and_then(|notes| notes.list().ok());
        }
        {
            for (id, value) in [(1, "Friday at six"), (2, "Sunday rehearsal")] {
                let item = Revision {
                    owner,
                    id,
                    version: 1,
                    schema: "text/plain".into(),
                };
                self.text.entry(item).or_insert_with(|| value.into());
            }
        }
        let mut items: Vec<_> = self
            .text
            .keys()
            .filter(|r| r.owner == owner)
            .cloned()
            .collect();
        items.sort_by_key(|r| (r.id, std::cmp::Reverse(r.version)));
        items.dedup_by_key(|r| r.id);
        Some(items)
    }

    pub fn save(
        &mut self,
        permit: Permit,
        current: &Operation,
        value: String,
    ) -> Result<Revision, &'static str> {
        if &permit.0 != current
            || current.context != current.resource.owner
            || current.verb != "write"
            || current.resource.schema != "text/plain"
        {
            return Err("Denied");
        }
        if let Some(work) = &mut self.work {
            let notes = work.notes.as_mut().ok_or("Unavailable")?;
            let saved = notes.write(current, &value).map_err(|_| {
                if notes.pending() {
                    "Indeterminate"
                } else {
                    "Failed"
                }
            })?;
            self.writes += 1;
            return Ok(saved);
        }
        if self
            .unknown
            .as_ref()
            .is_some_and(|r| r.owner == current.context)
        {
            return Err("Indeterminate");
        }
        let mut next = current.resource.clone();
        if next.id == 0 {
            next.id = self
                .text
                .keys()
                .filter(|r| r.owner == current.context)
                .map(|r| r.id)
                .max()
                .unwrap_or(2)
                .max(2)
                + 1;
        } else if !self.text.contains_key(&next) {
            return Err("Conflict");
        }
        next.version += 1;
        if self.text.contains_key(&next) {
            return Err("Conflict");
        }
        self.writes += 1;
        self.text.insert(next.clone(), value);
        if std::mem::take(&mut self.lose_reply) {
            self.unknown = Some(next);
            return Err("Indeterminate");
        }
        Ok(next)
    }

    pub fn reconcile(&mut self, owner: Context) -> Option<Revision> {
        let r = self.unknown.as_ref()?;
        if r.owner != owner || !self.contains(r) {
            return None;
        }
        self.unknown.take()
    }
    pub fn contains(&self, r: &Revision) -> bool {
        if let Some(work) = &self.work {
            if r.schema == super::files::SCHEMA {
                return work
                    .files
                    .as_ref()
                    .is_some_and(|files| files.resolve(r).is_some());
            }
            return work.notes.as_ref().is_some_and(|notes| notes.contains(r));
        }
        self.text.contains_key(r)
    }

    pub fn read(&mut self, permit: Permit, current: &Operation) -> Option<String> {
        if &permit.0 != current
            || current.context != current.resource.owner
            || current.verb != "read"
        {
            return None;
        }
        self.reads += 1;
        if let Some(work) = &self.work {
            return work.notes.as_ref()?.read(&current.resource).ok();
        }
        self.text.get(&current.resource).cloned()
    }
}
