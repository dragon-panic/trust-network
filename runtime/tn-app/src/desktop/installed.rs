//! One profile selection, one previous snapshot and separately scoped drafts.
//! A worker holds a shared lock. Replacing the selection needs exclusive use.
use super::{
    Desktop, Pin,
    policy::Principal,
    sandbox::{self, Inspected},
    work::Work,
};
use anyhow::{Context, Result, ensure};
use app_runtime::admission::{Approval, Declaration, Inventory, digest};
use local_storage::{
    Installation, Space,
    cache::{Local, Saved},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io, path::Path};
use tn_app::releases::{Application, Candidate, Evidence};
use trust_network::{Address, Credential, Id, Signer, public::Proof};

#[derive(Default, Serialize, Deserialize)]
pub(super) struct State {
    pub entries: Vec<Installed>,
    pub generation: Option<Id>,
    histories: Vec<History>,
}

#[derive(Serialize, Deserialize)]
struct History {
    numbers: BTreeMap<u64, Address>,
    conflict: bool,
    application: Application,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Installed {
    pub active: Copy,
    pub previous: Option<Copy>,
    pub automatic: Option<Automatic>,
}

#[derive(Serialize, Deserialize, PartialEq)]
pub(super) struct Automatic {
    pub principal: Principal,
    pub supplier: Credential,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Copy {
    pub pin: Pin,
    pub evidence: Evidence,
    pub local: Option<Id>,
    drafts: BTreeMap<String, BTreeMap<String, Vec<u8>>>,
}

impl Copy {
    pub fn candidate(&self) -> Result<Candidate> {
        let c = self.evidence.inspect(self.evidence.network)?;
        ensure!(
            self.pin == participant(&c, self.pin.lineage.context("missing installation")?),
            "wrong offline evidence"
        );
        Ok(c)
    }

    pub fn usage(&self, principal: &Principal) -> Result<usize> {
        Ok(self
            .drafts
            .get(&owner(principal)?)
            .into_iter()
            .flat_map(|d| d.values())
            .map(Vec::len)
            .sum())
    }
}

fn owner(principal: &Principal) -> Result<String> {
    Ok(Address::of(&serde_json::to_vec(principal)?).to_string())
}

pub fn identity(pin: &Pin) -> Application {
    Application {
        network: pin.network,
        subject: pin.subject,
    }
}

pub fn participant(candidate: &Candidate, lineage: Id) -> Pin {
    Pin::new(
        &candidate.declaration,
        *candidate.envelope.bundle.sha256.as_bytes(),
    )
    .participant(lineage)
}

fn approval(hash: &str) -> Result<Approval> {
    let reviews =
        Inventory::reviews(&Inventory::reviewed_bytes().context("operator review required")?)?;
    reviews
        .0
        .into_iter()
        .find(|a| a.sha256 == hash)
        .context("operator review required")
}

pub fn eligible(candidate: &Candidate) -> Result<()> {
    let approval = approval(&candidate.envelope.bundle.sha256.to_string())?;
    ensure!(
        approval.app == candidate.declaration.app,
        "operator review mismatch"
    );
    Ok(())
}

pub fn reviewed(bytes: Vec<u8>) -> Result<Inspected> {
    let approval = approval(&digest(&bytes))?;
    Ok(sandbox::checked(bytes, &approval)?)
}

pub fn expands(old: &Declaration, next: &Declaration) -> bool {
    let additions = next.features.iter().any(|f| !old.features.contains(f))
        || next
            .optional
            .iter()
            .any(|f| !old.features.contains(f) && !old.optional.contains(f))
        || next.offers.iter().any(|o| !old.offers.contains(o));
    additions
        || next.permissions.as_ref().is_some_and(|new| {
            let Some(old) = &old.permissions else {
                return true;
            };
            old.profile != new.profile
                || new.required.iter().any(|op| !old.required.contains(op))
                || new
                    .optional
                    .iter()
                    .any(|op| !old.required.contains(op) && !old.optional.contains(op))
        })
}

impl State {
    pub fn find(&self, app: Application) -> Option<&Installed> {
        self.entries.iter().find(|s| identity(&s.active.pin) == app)
    }

    pub fn active(&mut self, pin: &Pin) -> Result<&mut Installed> {
        self.entries
            .iter_mut()
            .find(|s| s.active.pin == *pin)
            .context("selection changed")
    }

    fn history(&self, app: Application) -> Option<&History> {
        self.histories.iter().find(|h| h.application == app)
    }

    pub fn conflict(&self, app: Application) -> bool {
        self.history(app).is_some_and(|h| h.conflict)
    }

    pub fn newest(&self, app: Application) -> u64 {
        self.history(app)
            .and_then(|h| h.numbers.last_key_value())
            .map_or(0, |(n, _)| *n)
    }

    pub fn contradicts(&self, app: Application, sequence: u64, digest: Address) -> bool {
        self.history(app)
            .and_then(|h| h.numbers.get(&sequence))
            .is_some_and(|previous| *previous != digest)
    }

    pub fn observe(&mut self, candidate: &Candidate) {
        let app = candidate.application();
        if self.history(app).is_none() {
            self.histories.push(History {
                application: app,
                numbers: BTreeMap::new(),
                conflict: false,
            });
        }
        let history = self
            .histories
            .iter_mut()
            .find(|h| h.application == app)
            .unwrap();
        let hash = candidate.envelope.bundle.sha256;
        let existing = history
            .numbers
            .entry(candidate.declaration.sequence)
            .or_insert(hash);
        history.conflict |= *existing != hash;
    }
}

pub(super) struct Store {
    pub space: Space,
    pub cache: Local,
    pub state: State,
    profile: Address,
    installation: Installation,
    _lock: std::fs::File,
}

impl Work {
    pub(super) fn has_installations(&self) -> bool {
        self.home.join("app-host/installation").is_file()
    }

    pub(super) fn installations(&self) -> Result<Store> {
        ensure!(
            self.files.as_ref().is_none_or(|s| s.signer.is_some()),
            "no visitor inventory"
        );
        let installation = Installation::open(&self.home.join("app-host"))?;
        let profile = self.store.profile_id();
        let space = installation.release_scope(profile)?;
        let lock = space.lock()?;
        let state = space.load("selection")?.unwrap_or_default();
        let quota = self
            .files
            .as_ref()
            .and_then(|s| s.options.quota)
            .unwrap_or(512 << 20);
        let cache = installation.cache(quota)?;
        Ok(Store {
            space,
            state,
            cache,
            profile,
            installation,
            _lock: lock,
        })
    }

    pub(super) fn principal(&self) -> Result<Principal> {
        match &self.files {
            Some(f) => Ok(Principal::new(
                f.network.issuer,
                f.signer.as_ref().context("no persona")?.id(),
            )),
            None => Ok(Principal {
                network: [0; 32],
                subject: [0; 16],
            }),
        }
    }

    pub(super) fn managed_draft(
        &self,
        pin: &Pin,
        name: String,
        data: Option<&[u8]>,
    ) -> Result<Vec<u8>> {
        let mut store = self.installations()?;
        let copy = &mut store.state.active(pin)?.active;
        ensure!(copy.local.is_some(), "application offloaded");
        let drafts = copy.drafts.entry(owner(&self.principal()?)?).or_default();
        if let Some(bytes) = data {
            ensure!(
                bytes.len() <= 16384 && (drafts.len() < 256 || drafts.contains_key(&name)),
                "draft quota exceeded"
            );
            drafts.insert(name.clone(), bytes.to_vec());
        }
        let count = drafts.len();
        let bytes = drafts.values().map(Vec::len).sum();
        let state = if data.is_some() {
            store.save()?;
            vec![]
        } else {
            drafts.get(&name).cloned().unwrap_or_default()
        };
        self.usage.participant(pin, count, bytes);
        Ok(state)
    }
}

impl Store {
    pub fn lease(&self, app: Application) -> Result<Space> {
        self.installation
            .release_scope(Address::of(&serde_json::to_vec(&(self.profile, app))?))
    }

    // Updating a recommendation while a review is open does not change
    // the installation. Any local switch or draft write invalidates it.
    pub fn save(&mut self) -> Result<()> {
        self.state.generation = Some(Id::new()?);
        self.save_observations()
    }

    pub fn save_observations(&self) -> Result<()> {
        self.space.save("selection", &self.state)
    }

    pub fn collect(&self) -> Result<()> {
        let pins = self
            .state
            .entries
            .iter()
            .flat_map(|s| {
                std::iter::once(&s.active)
                    .chain(&s.previous)
                    .filter_map(|c| c.local)
            })
            .collect();
        self.cache.retain_pins(&self.space, &pins)
    }

    pub fn open(&self, copy: &Copy) -> Result<Inspected> {
        let candidate = copy.candidate()?;
        let session = self.lease(candidate.application())?.shared_lock()?;
        let (saved, bytes) = self
            .cache
            .open::<Proof>(&self.space, copy.local.context("offloaded")?)?;
        ensure!(
            saved.revision == candidate.evidence.pin && saved.payload == candidate.envelope.bundle,
            "pin changed"
        );
        candidate.reader(&saved.details)?;
        candidate.envelope.verify(&bytes)?;
        let mut app = reviewed(bytes)?;
        app.session = Some(session);
        app.pin = copy.pin.clone();
        Ok(app)
    }

    /// Install only after online admission and a successful worker preflight.
    pub fn install(
        &mut self,
        candidate: Candidate,
        bytes: &[u8],
        proof: Proof,
        transfer: bool,
        automatic: Option<&Automatic>,
    ) -> Result<Pin> {
        let app = candidate.application();
        let _exclusive = self.lease(app)?.lock()?;
        candidate.envelope.verify(bytes)?;
        candidate.reader(&proof)?;
        let next = &candidate.declaration;
        let digest = candidate.envelope.bundle.sha256;
        let current = self.state.find(app);
        let restore = current.is_some_and(|s| s.active.pin.release_digest() == digest);
        ensure!(
            !self.state.conflict(app) || restore,
            "conflicting release sequence"
        );
        let mut lineage = Id::new()?;
        let mut drafts = BTreeMap::new();
        if let Some(current) = current {
            let old = current.active.candidate()?;
            ensure!(
                old.evidence.network == candidate.evidence.network,
                "network pin changed"
            );
            if !restore {
                candidate
                    .evidence
                    .lineage
                    .changes_since(&old.evidence.lineage)?;
                ensure!(
                    next.sequence > old.declaration.sequence,
                    "use rollback for an older release"
                );
                if let Some(rule) = automatic {
                    ensure!(
                        current.automatic.as_ref() == Some(rule)
                            && current.active.local.is_some()
                            && next.sequence > self.state.newest(app)
                            && next.state == old.declaration.state
                            && !expands(&old.declaration, next),
                        "manual update required"
                    );
                }
            }
            lineage = current.active.pin.lineage.context("missing lineage")?;
            if transfer || restore {
                ensure!(
                    next.state == old.declaration.state,
                    "incompatible draft format"
                );
                drafts = current.active.drafts.clone();
            }
        } else {
            ensure!(automatic.is_none(), "no automatic first installation");
        }
        self.collect()?;
        let pin = participant(&candidate, lineage);
        let local = Id::new()?;
        self.cache.pin(
            &self.space,
            local,
            &Saved {
                revision: candidate.evidence.pin.clone(),
                payload: candidate.envelope.bundle,
                details: proof,
            },
            bytes,
        )?;
        #[cfg(feature = "test-interrupt")]
        if std::env::var_os("TN_INTERRUPT_APPLICATION_SWITCH").is_some() {
            anyhow::bail!("interrupted before selection");
        }
        self.state.observe(&candidate);
        let copy = Copy {
            pin: pin.clone(),
            evidence: candidate.evidence,
            local: Some(local),
            drafts,
        };
        if let Some(s) = self
            .state
            .entries
            .iter_mut()
            .find(|s| identity(&s.active.pin) == app)
        {
            let prior = std::mem::replace(&mut s.active, copy);
            if !restore {
                s.previous = Some(prior);
                // A manual switch may have introduced new requests or a different
                // state format. A new baseline requires a fresh update decision.
                if automatic.is_none() {
                    s.automatic = None;
                }
            }
        } else {
            self.state.entries.push(Installed {
                active: copy,
                previous: None,
                automatic: None,
            });
        }
        self.save()?;
        self.collect()?;
        Ok(pin)
    }

    pub fn available(&self) -> Vec<Inspected> {
        self.state
            .entries
            .iter()
            .filter_map(|s| self.open(&s.active).ok())
            .collect()
    }
}

impl Desktop {
    pub(super) fn discover(&self, dir: &Path) -> Vec<Inspected> {
        let mut apps = sandbox::discover(dir);
        self.remember_starters(&apps);
        if let Some(work) = &self.library.work
            && work.has_installations()
            && let Ok(store) = work.installations()
        {
            work.usage.installations(&store.state, &self.principal());
            apps.extend(store.available());
        }
        apps
    }

    pub(super) fn selected(&self, dir: &Path, pin: &Pin) -> io::Result<Inspected> {
        if pin.lineage.is_none() {
            return sandbox::selected(dir, pin);
        }
        let work = self
            .library
            .work
            .as_ref()
            .ok_or(io::ErrorKind::PermissionDenied)?;
        let store = work.installations().map_err(io::Error::other)?;
        work.usage.installations(&store.state, &self.principal());
        let entry = store
            .state
            .find(identity(pin))
            .filter(|s| s.active.pin == *pin)
            .ok_or(io::ErrorKind::PermissionDenied)?;
        store.open(&entry.active).map_err(io::Error::other)
    }
}
