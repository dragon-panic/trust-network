//! The host resolves one-use permissions against the current adapter.
use super::{Context, policy::Pin, rules::Ticket};
use std::collections::HashMap;
use trust_network::activity::{Capture, Trace};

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
pub struct Permit(Operation, Option<Ticket>);
impl Operation {
    pub fn decide(self, yes: bool) -> Option<Permit> {
        yes.then_some(Permit(self, None))
    }
    pub fn automatic(self, ticket: Ticket) -> Permit {
        Permit(self, Some(ticket))
    }
}

impl Permit {
    fn ticket(self, library: &Library) -> anyhow::Result<Ticket> {
        let key = library.key(&self.0)?;
        if let Some(ticket) = self.1 {
            ticket.validate(&key)?;
            Ok(ticket)
        } else {
            library.rules.ticket(key)
        }
    }
}

#[derive(Default)]
pub struct Library {
    pub(super) rules: super::rules::Rules,
    pub(super) capture: Option<Capture>,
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
            rules: super::rules::Rules::open(work.as_ref()),
            work,
            capture: Some(super::observe::session()),
            ..Self::default()
        }
    }
    #[cfg(test)]
    pub fn notes(&mut self, owner: Context, trace: &Trace) -> Option<Vec<Revision>> {
        self.list_for(owner, trace, None)
    }
    pub fn list_for(
        &mut self,
        owner: Context,
        trace: &Trace,
        ticket: Option<&super::rules::Ticket>,
    ) -> Option<Vec<Revision>> {
        self.lists += 1;
        if let Some(work) = &mut self.work {
            return work
                .notes
                .as_mut()
                .and_then(|notes| notes.list(trace, ticket).ok());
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
        trace: &Trace,
    ) -> Result<Revision, &'static str> {
        if &permit.0 != current
            || current.context != current.resource.owner
            || current.verb != "write"
            || current.resource.schema != "text/plain"
        {
            return Err("Denied");
        }
        let ticket = permit.ticket(self).map_err(|_| "Denied")?;
        if let Some(work) = &mut self.work {
            let notes = work.notes.as_mut().ok_or("Unavailable")?;
            let saved = notes.write(current, &value, trace, &ticket).map_err(|_| {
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
    pub fn revises(&self, old: &Revision, new: &Revision) -> bool {
        if old.owner != new.owner || old.schema != new.schema || old.version >= new.version {
            return false;
        }
        // The live journal indexes exact revisions, so saving a note
        // allocates a second local reference to the same IDS item.
        if old.schema == "text/plain"
            && let Some(work) = &self.work
        {
            return work.notes.as_ref().is_some_and(|notes| {
                matches!((notes.target(old),notes.target(new)),(Ok(a),Ok(b)) if a.item==b.item)
            });
        }
        old.id == new.id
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

    pub fn read(&mut self, permit: Permit, current: &Operation, trace: &Trace) -> Option<String> {
        if &permit.0 != current
            || current.context != current.resource.owner
            || current.verb != "read"
        {
            return None;
        }
        let ticket = permit.ticket(self).ok()?;
        self.reads += 1;
        if let Some(work) = &self.work {
            return work
                .notes
                .as_ref()?
                .read(&current.package, &current.resource, trace, &ticket)
                .ok();
        }
        self.text.get(&current.resource).cloned()
    }
}
