//! Start with exact pins already known to the host. Reconcile only on
//! explicit navigation or storage changes. The redraw path copies counters.
use super::{Desktop, bytes};
use crate::desktop::{Pin, installed::State, policy::Principal, sandbox::Inspected, work::Work};
use local_storage::allocation::{Meter, Scope};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    time::Instant,
};
use trust_network::{Address, Id, Signer};

#[derive(Default)]
pub(in crate::desktop) struct Storage {
    starters: Vec<Pin>,
    installed: HashMap<Pin, Installed>,
    rows: HashMap<Address, Allocation>,
}

struct Installed {
    package: Option<Id>,
    rollback: Option<Id>,
    logical: Option<usize>,
}

#[derive(Clone, Default)]
pub(super) struct Allocation {
    sampled: Option<Instant>,
    package: Option<u64>,
    rollback: Option<u64>,
    private: Option<u64>,
    drafts: Option<u64>,
    cache: Option<u64>,
    shared: Option<u64>,
    logical: Option<usize>,
}

impl Allocation {
    fn new() -> Self {
        Self {
            sampled: Some(Instant::now()),
            package: Some(0),
            private: Some(0),
            drafts: Some(0),
            cache: Some(0),
            ..Default::default()
        }
    }

    fn amounts(&self) -> [Option<u64>; 4] {
        [self.package, self.private, self.drafts, self.cache]
    }

    pub(super) fn total(&self) -> Option<u64> {
        let mut known = self.amounts().into_iter().flatten();
        let first = known.next()?;
        known
            .try_fold(first, u64::checked_add)?
            .checked_add(self.rollback.unwrap_or(0))
    }

    pub(super) fn partial(&self) -> bool {
        self.total().is_some() && (self.amounts().contains(&None) || self.logical.is_some())
    }

    pub(super) fn age(&self) -> String {
        self.sampled.map_or_else(
            || "Local disk sample unavailable".into(),
            |at| format!("Local disk sampled {} s ago", at.elapsed().as_secs()),
        )
    }

    pub(super) fn describe(&self) -> Vec<String> {
        let mut rows = vec![
            format!(
                "Local disk · {} allocated{} · file blocks only",
                bytes(self.total()),
                if self.partial() { " (partial)" } else { "" }
            ),
            self.age(),
            format!(
                "Installed package · {} · private data · {}",
                bytes(self.package),
                bytes(self.private)
            ),
            format!(
                "Drafts · {} · offline cache · {}",
                bytes(self.drafts),
                bytes(self.cache)
            ),
            format!(
                "Shared files and cache blocks · {} across this selection · excluded from release totals",
                bytes(self.shared)
            ),
        ];
        if let Some(size) = self.rollback {
            rows.push(format!("Retained rollback package · {}", bytes(Some(size))));
        }
        if let Some(logical) = self.logical {
            rows.push(format!("Participant drafts and title hints · {logical} B logical. The profile stores several apps and personas in one file. Allocation per app is unavailable."));
        }
        rows
    }
}

fn add(total: &mut Option<u64>, value: Option<u64>) {
    *total = total.zip(value).and_then(|(a, b)| a.checked_add(b));
}

impl Storage {
    /// A single atomic replacement changes only one slot. Carry the
    /// difference into the last metadata scan without walking the directory.
    pub(in crate::desktop) fn replace(
        &mut self,
        pin: &Pin,
        title: bool,
        before: Option<u64>,
        after: Option<u64>,
    ) {
        if let Some(row) = self.rows.get_mut(&pin.release_digest()) {
            let slot = if title {
                &mut row.private
            } else {
                &mut row.drafts
            };
            *slot = slot.and_then(|n| n.checked_sub(before?)?.checked_add(after?));
        }
    }

    pub(in crate::desktop) fn installations(&mut self, state: &State, owner: &Principal) {
        self.installed.clear();
        for entry in &state.entries {
            let copy = &entry.active;
            self.installed.insert(
                copy.pin.clone(),
                Installed {
                    package: copy.local,
                    rollback: entry.previous.as_ref().and_then(|p| p.local),
                    logical: copy.usage(owner).ok(),
                },
            );
        }
    }

    pub(in crate::desktop) fn participant(&mut self, pin: &Pin, bytes: usize) {
        if let Some(installation) = self.installed.get_mut(pin) {
            installation.logical = Some(bytes);
        }
        if let Some(row) = self.rows.get_mut(&pin.release_digest()) {
            row.logical = Some(bytes);
        }
    }
}

impl Desktop {
    fn storage(&self) -> &RefCell<Storage> {
        self.library
            .work
            .as_ref()
            .map_or(&self.capacity.samples.storage, |work| &work.usage.storage)
    }

    pub(in crate::desktop) fn remember_starters(&self, apps: &[Inspected]) {
        self.storage().borrow_mut().starters = apps.iter().map(|app| app.pin.clone()).collect();
    }

    pub(super) fn storage_reading(&self, release: Address) -> Allocation {
        self.storage()
            .borrow()
            .rows
            .get(&release)
            .cloned()
            .unwrap_or_default()
    }

    pub(in crate::desktop) fn reconcile_storage(&self) {
        let work = self.library.work.as_ref();
        let mut storage = self.storage().borrow_mut();
        let mut pins: HashSet<_> = storage
            .starters
            .iter()
            .chain(storage.installed.keys())
            .cloned()
            .collect();
        pins.extend(
            self.workers()
                .filter(|(p, _)| p.context == self.context)
                .map(|(_, g)| g.pin.clone()),
        );
        if let Some(work) = work {
            pins.extend(
                work.usage
                    .totals()
                    .into_iter()
                    .map(|(pin, ..)| pin)
                    .filter(|pin| pin.lineage.is_none()),
            );
        }
        let mut meter = Meter::default();
        let mut rows = HashMap::new();
        let mut files = HashMap::new();
        let mut packages = HashMap::new();
        for pin in pins.iter().filter(|p| !p.is_run_once()) {
            let id = pin.release_digest();
            let row = rows.entry(id).or_insert_with(Allocation::new);
            if pin.lineage.is_none() {
                let size = self.packages.as_ref().and_then(|dir| {
                    // An old logical sample may name an earlier starter.
                    // Only the current exact pin owns that filename.
                    if storage
                        .starters
                        .iter()
                        .any(|p| p.app == pin.app && p != pin)
                    {
                        return None;
                    }
                    meter
                        .file(&dir.join(format!("{}.tnapp", pin.app.to_ascii_lowercase())))
                        .ok()
                });
                add(&mut row.package, size);
            } else {
                match storage.installed.get(pin) {
                    Some(installed) => {
                        row.logical = installed.logical;
                        if let Some(local) = installed.package {
                            packages.insert(local, (id, false));
                        }
                        if let Some(rollback) = installed.rollback {
                            packages.insert(rollback, (id, true));
                        }
                        if !storage.starters.iter().any(|p| p.release_digest() == id) {
                            row.drafts = None;
                        }
                    }
                    None => row.package = None,
                }
            }
            let Some(work) = work else { continue };
            let hash = Address::of(&serde_json::to_vec(pin).unwrap());
            if let Some(config) = &work.files
                && let Some(persona) = &config.signer
            {
                let scope = Scope::private(
                    config.network.issuer,
                    persona.id(),
                    &format!("files/{hash}"),
                );
                files.insert(scope, id);
                let size = meter
                    .scope(&work.home.join("app-host"), scope, &[])
                    .ok()
                    .map(|(_, n)| n);
                add(&mut row.private, size);
            }
            if pin.lineage.is_none()
                && let Some(scope) = draft_scope(work, hash)
            {
                let scanned = work.store.measure(&mut meter, scope, &["titles"]).ok();
                add(&mut row.private, scanned.map(|(n, _)| n));
                add(&mut row.drafts, scanned.map(|(_, n)| n));
            }
        }
        let mut shared = Some(0);
        if let Some(work) = work
            && !(files.is_empty() && packages.is_empty())
        {
            let installed = Scope::releases(work.store.profile_id());
            let measured = meter.pins(&work.home.join("app-host"), |scope, key| {
                files.contains_key(&scope) || scope == installed && packages.contains_key(&key)
            });
            match measured {
                Ok(pins) => {
                    shared = Some(pins.shared);
                    for (scope, key, n) in pins.exclusive {
                        if scope == installed
                            && let Some((id, rollback)) = packages.remove(&key)
                        {
                            let row = rows.get_mut(&id).unwrap();
                            if rollback {
                                row.rollback = Some(n);
                            } else {
                                add(&mut row.package, Some(n));
                            }
                        } else if let Some(id) = files.get(&scope) {
                            add(&mut rows.get_mut(id).unwrap().cache, Some(n));
                        }
                    }
                }
                Err(_) => {
                    shared = None;
                    for id in files.values() {
                        rows.get_mut(id).unwrap().cache = None;
                    }
                }
            }
            for (id, rollback) in packages.values() {
                if !rollback {
                    rows.get_mut(id).unwrap().package = None;
                }
            }
        }
        for row in rows.values_mut() {
            row.shared = shared.and_then(|n| n.checked_add(meter.shared()));
        }
        storage.rows = rows;
    }
}

fn draft_scope(work: &Work, hash: Address) -> Option<Scope> {
    let domain = format!("desktop/guest/{hash}");
    Some(match &work.files {
        None => Scope::local(&domain),
        Some(config) => {
            Scope::private(config.network.issuer, config.signer.as_ref()?.id(), &domain)
        }
    })
}
