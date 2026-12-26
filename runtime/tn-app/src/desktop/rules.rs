//! Participant decisions are private host state. A rule can remove a
//! routine question or deny an operation, never add a declared operation.
use super::{
    library::{Library, Operation},
    policy::{Pin, Principal},
};
use crate::storage::Space;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    cell::Cell,
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};
use trust_network::{
    Address, Credential, Id,
    activity::{Operation as Step, Rule as Basis, Scope},
    profiles,
    resources::Collection,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Answer {
    Session,
    Remember,
    Block,
    Provider,
    Application,
    NotesRead,
    NotesWrite,
    NotesBoth,
    NotesBlock,
}

impl Answer {
    pub fn notes(self) -> bool {
        matches!(
            self,
            Self::NotesRead | Self::NotesWrite | Self::NotesBoth | Self::NotesBlock
        )
    }

    pub fn basis(self) -> Basis {
        match self {
            Self::Session => Basis::SessionAllow,
            Self::Remember | Self::NotesRead | Self::NotesWrite | Self::NotesBoth => {
                Basis::RememberedAllow
            }
            Self::Block | Self::NotesBlock => Basis::BlockOperation,
            Self::Provider => Basis::BlockProvider,
            Self::Application => Basis::BlockRelease,
        }
    }
}

#[derive(Debug)]
struct Blocked(Basis);
impl std::fmt::Display for Blocked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "blocked by {:?}", self.0)
    }
}
impl std::error::Error for Blocked {}

pub(super) fn refusal(error: &anyhow::Error) -> Basis {
    error
        .downcast_ref::<Blocked>()
        .map_or(Basis::HostPolicy, |b| b.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Ord, PartialOrd)]
pub(super) enum Decision {
    Allow,
    Ask,
    Block,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Key {
    pub principal: Principal,
    pub network: Option<trust_network::Id>,
    pub release: Pin,
    pub profile: String,
    pub operation: Step,
    pub provider: Option<Credential>,
    pub scope: Scope,
    // Only the live text adapter can attest to the collection behind an
    // opaque item digest. Never infer it from an operation or an app name.
    #[serde(skip)]
    notes_item: Option<Id>,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Match {
    Exact,
    Notes,
    Provider,
    Application,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Rule {
    key: Key,
    pattern: Match,
    decision: Decision,
    through: Option<u64>,
    max_price: Option<u64>,
}
impl Rule {
    fn matches_release(&self, pin: &Pin, saved: bool) -> bool {
        let original = &self.key.release;
        if pin.is_run_once() {
            // A temporary run asks every time and cannot evade an existing block.
            return self.decision == Decision::Block
                && (original.release_digest() == pin.release_digest()
                    || (saved && original.same_lineage(pin)));
        }
        original == pin
            || (saved
                && original.same_lineage(pin)
                && (self.decision == Decision::Block
                    || (self.pattern != Match::Notes && original.sequence < pin.sequence)))
    }

    fn applies(&self, k: &Key) -> bool {
        let a = &self.key;
        if a.principal != k.principal || a.network != k.network || a.release != k.release {
            return false;
        }
        match self.pattern {
            Match::Application => a.profile == k.profile,
            Match::Provider => {
                a.profile == k.profile && a.provider.is_some() && a.provider == k.provider
            }
            Match::Notes => {
                (self.decision == Decision::Block || a.provider == k.provider)
                    && k.notes_access() == Some(a.operation)
            }
            Match::Exact => {
                a.profile == k.profile
                    && a.operation == k.operation
                    && a.provider == k.provider
                    && a.scope == k.scope
            }
        }
    }
    fn vote(&self, k: &Key, now: u64, price: Option<u64>) -> Option<Decision> {
        if !self.applies(k) {
            return None;
        }
        if self.through.is_some_and(|t| t < now) {
            return Some(Decision::Ask);
        }
        if self.decision == Decision::Allow
            && self.max_price.is_some_and(|p| price.is_none_or(|n| n > p))
        {
            return Some(Decision::Ask);
        }
        Some(self.decision)
    }
    pub fn details(&self) -> Vec<String> {
        let mut rows = vec![self.label(), self.key.release.label()];
        if self.key.release.lineage.is_some() {
            rows.push(format!(
                "Application {} on {}",
                self.key.release.subject, self.key.release.network
            ));
        }
        match self.pattern {
            Match::Exact | Match::Notes => rows.extend(self.key.rows()),
            Match::Provider => rows.push(format!("{} / all items", self.key.profile)),
            Match::Application => {
                rows.push(format!("{} / all providers and items", self.key.profile))
            }
        }
        if self.pattern == Match::Notes && self.decision == Decision::Block {
            rows.push("All providers of this notes collection".into());
        }
        if let Some(t) = self.through {
            rows.push(format!("Through Unix second {t}, then ask"));
        }
        rows.push("Default editor and remote grants stay unchanged".into());
        rows
    }
    pub fn label(&self) -> String {
        let scope = match self.pattern {
            Match::Exact => format!("{:?} {}", self.key.operation, self.key.label()),
            Match::Notes if self.key.operation == Step::List => "list and read all notes".into(),
            Match::Notes => "create and revise all notes".into(),
            Match::Provider => format!("all operations at {}", self.key.destination()),
            Match::Application => "all text operations".to_owned(),
        };
        let decision = if self.through.is_some_and(|end| now().is_ok_and(|t| t > end)) {
            "Ask (expired)".to_owned()
        } else {
            format!("{:?}", self.decision)
        };
        format!("{decision} {} {scope}", self.key.release.app)
    }
}
impl Key {
    fn notes_id(&self) -> Id {
        Collection::named(Id::from_bytes(self.principal.subject), "notes").collection
    }

    // Canonicalize the four adapter requests into two independently
    // revocable decisions. No other IDS operation belongs to either set.
    fn notes_access(&self) -> Option<Step> {
        if self.network.is_none() || self.profile != profiles::IDS {
            return None;
        }
        let collection = self.notes_id();
        match (self.operation, self.scope) {
            (op @ (Step::List | Step::CreateText), Scope::Collection(id)) if id == collection => {
                Some(op)
            }
            (Step::Read, Scope::Item(_)) if self.notes_item == Some(collection) => Some(Step::List),
            (Step::Submit, Scope::Item(_)) if self.notes_item == Some(collection) => {
                Some(Step::CreateText)
            }
            _ => None,
        }
    }
    pub fn notes_scope(&self) -> bool {
        !self.release.is_run_once() && self.notes_access().is_some()
    }
    pub fn notes_collection(&self) -> bool {
        self.provider.is_some() && self.notes_scope()
    }
    fn label(&self) -> String {
        match self.scope {
            Scope::Item(d) => format!("item {}", &d.to_string()[..12]),
            Scope::Collection(id) if id == self.notes_id() => format!("notes collection {id}"),
            _ => format!("{:?}", self.scope),
        }
    }
    fn destination(&self) -> String {
        self.provider
            .map_or_else(|| "local".into(), |p| p.id.to_string())
    }
    pub fn rows(&self) -> Vec<String> {
        let mut rows = vec![format!("{} / {}", self.profile, self.label())];
        if let Some(service) = self.provider {
            rows.push(format!("IDS {}", service.id));
        }
        rows
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    revision: u64,
    rules: Vec<Rule>,
}

impl Saved {
    fn id(&self, rule: &Rule) -> Result<String> {
        Ok(Address::of(&serde_json::to_vec(&(self.revision, rule))?).to_string())
    }
    fn save(mut self, space: &Space) -> Result<()> {
        self.revision = self
            .revision
            .checked_add(1)
            .context("rule counter exhausted")?;
        space.save("rules", &self)
    }
}

#[derive(Default)]
pub(super) struct Rules {
    store: Option<Rc<Space>>,
    unavailable: bool,
    session: Vec<Rule>,
    generation: Rc<Cell<u64>>,
}

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

impl Rules {
    pub fn open(work: Option<&super::work::Work>) -> Self {
        match work
            .map(|w| w.store.local_scope("desktop/rules/1"))
            .transpose()
        {
            Ok(space) => Self {
                store: space.map(Rc::new),
                ..Self::default()
            },
            Err(_) => Self {
                unavailable: true,
                ..Self::default()
            },
        }
    }
    fn load(&self) -> Result<Saved> {
        ensure!(!self.unavailable, "policy unavailable");
        let saved = match &self.store {
            Some(s) => s.load::<Saved>("rules")?.unwrap_or_default(),
            None => Saved::default(),
        };
        ensure!(
            saved.rules.iter().all(|r| match r.pattern {
                Match::Exact => true,
                Match::Notes =>
                    r.key.notes_scope()
                        && r.key.notes_access() == Some(r.key.operation)
                        && (r.key.provider.is_none() == (r.decision == Decision::Block)),
                Match::Provider | Match::Application => r.decision == Decision::Block,
            }),
            "unexpected broad allow"
        );
        Ok(saved)
    }
    pub(super) fn generation(&self) -> u64 {
        self.generation.get()
    }
    fn invalidate(&self) {
        self.generation.set(self.generation.get().wrapping_add(1));
    }
    pub fn reset(&mut self) {
        self.invalidate();
        self.session.clear();
    }
    pub fn list(&self, principal: &Principal) -> Result<Vec<Rule>> {
        Ok(self
            .load()?
            .rules
            .into_iter()
            .chain(self.session.iter().cloned())
            .filter(|r| &r.key.principal == principal)
            .collect())
    }

    /// Retain the original authorizing release for display and revocation.
    pub fn for_release(&self, principal: &Principal, pin: &Pin) -> Result<Vec<Rule>> {
        let mut saved = self.load()?;
        self.select(&mut saved.rules, principal, pin);
        Ok(saved.rules)
    }

    fn select(&self, rules: &mut Vec<Rule>, principal: &Principal, pin: &Pin) -> usize {
        rules.retain(|r| &r.key.principal == principal && r.matches_release(pin, true));
        let saved_count = rules.len();
        rules.extend(
            self.session
                .iter()
                .filter(|r| &r.key.principal == principal && r.matches_release(pin, false))
                .cloned(),
        );
        saved_count
    }

    /// Delete decisions for all personas, even across a prior break in continuity.
    /// Operator packages keep their independent, exact-release rules.
    pub fn forget_application(&mut self, pin: &Pin) -> Result<()> {
        ensure!(
            pin.lineage.is_some() && !pin.is_run_once(),
            "expected a participant installation"
        );
        self.invalidate();
        ensure!(!self.unavailable, "rules unavailable");
        let keep = |r: &Rule| !r.key.release.same_application(pin);
        if let Some(space) = &self.store {
            let _lock = space.lock()?;
            let mut saved = self.load()?;
            saved.rules.retain(keep);
            saved.save(space)?;
        }
        self.session.retain(keep);
        Ok(())
    }
    pub fn remove(&mut self, rule: Rule) -> Result<()> {
        self.invalidate();
        if let Some(i) = self.session.iter().position(|r| r == &rule) {
            self.session.remove(i);
            return Ok(());
        }
        let space = self.store.as_ref().context("no private storage")?;
        let _lock = space.lock()?;
        let mut saved = self.load()?;
        let i = saved
            .rules
            .iter()
            .position(|r| r == &rule)
            .context("stale rule")?;
        saved.rules.remove(i);
        saved.save(space)
    }
    pub fn choose(&mut self, mut key: Key, answer: Answer) -> Result<()> {
        ensure!(
            !key.release.is_run_once(),
            "temporary launch requires a one-time decision"
        );
        let (pattern, decision) = match answer {
            Answer::NotesRead | Answer::NotesWrite | Answer::NotesBoth | Answer::NotesBlock => {
                let access = key.notes_access().context("expected notes collection")?;
                ensure!(
                    (answer != Answer::NotesRead || access == Step::List)
                        && (answer != Answer::NotesWrite || access == Step::CreateText),
                    "choice does not cover this operation"
                );
                key.scope = Scope::Collection(key.notes_id());
                key.operation = access;
                (
                    Match::Notes,
                    if answer == Answer::NotesBlock {
                        key.provider = None;
                        Decision::Block
                    } else {
                        ensure!(key.notes_collection(), "unknown provider");
                        Decision::Allow
                    },
                )
            }
            Answer::Provider => {
                ensure!(key.provider.is_some(), "unknown provider");
                (Match::Provider, Decision::Block)
            }
            Answer::Application => (Match::Application, Decision::Block),
            Answer::Block => (Match::Exact, Decision::Block),
            Answer::Session | Answer::Remember => {
                ensure!(
                    !matches!(key.scope, Scope::Collection(_)),
                    "choose a collection rule explicitly"
                );
                (Match::Exact, Decision::Allow)
            }
        };
        ensure!(
            (!answer.notes() && answer != Answer::Remember) || self.store.is_some(),
            "no private storage"
        );
        ensure!(
            decision != Decision::Allow || key.network.is_none() || key.provider.is_some(),
            "unknown provider"
        );
        self.invalidate();
        ensure!(!self.unavailable, "rules unavailable");
        key.notes_item = None;
        let rule = Rule {
            key,
            pattern,
            decision,
            through: None,
            max_price: None,
        };
        let mut choices = vec![rule];
        if matches!(answer, Answer::NotesBoth | Answer::NotesBlock) {
            // One storage transaction, two independent revocation handles.
            choices[0].key.operation = Step::List;
            let mut writes = choices[0].clone();
            writes.key.operation = Step::CreateText;
            choices.push(writes);
        }
        let keep = |r: &Rule| {
            !choices
                .iter()
                .any(|c| r.key == c.key && r.pattern == c.pattern)
        };
        if let Some(space) = &self.store
            && answer != Answer::Session
        {
            let _lock = space.lock()?;
            let mut saved = self.load()?;
            saved.rules.retain(|r| {
                if r.pattern != pattern || !r.matches_release(&choices[0].key.release, true) {
                    return true;
                }
                let mut current = r.key.clone();
                current.release = choices[0].key.release.clone();
                !choices.iter().any(|c| current == c.key)
                    || (r.decision == Decision::Block && decision != Decision::Block)
            });
            saved.rules.extend(choices.iter().cloned());
            saved.save(space)?;
            self.session.retain(keep);
        } else {
            self.session.retain(keep);
            self.session.extend(choices);
        }
        Ok(())
    }

    /// A refusal fails closed. Only an automatic approval returns a ticket.
    /// Keep this same snapshot through dispatch, including its expiry.
    pub fn evaluate(&self, key: Key) -> Result<Option<Ticket>> {
        let ticket = self.ticket(key)?;
        let t = now()?;
        let vote = ticket
            .rules
            .iter()
            .filter_map(|r| r.vote(&ticket.key, t, None))
            .max()
            .unwrap_or(Decision::Ask);
        match vote {
            Decision::Block => anyhow::bail!("blocked"),
            Decision::Ask => Ok(None),
            Decision::Allow => Ok(Some(ticket)),
        }
    }
}

/// Short-lived proof of the local decision. Every boundary reads the
/// current policy generation. Removing a rule invalidates old work too.
pub(super) struct Ticket {
    key: Key,
    generation: Rc<Cell<u64>>,
    start: u64,
    store: Option<Rc<Space>>,
    revision: u64,
    until: Option<u64>,
    saved_count: usize,
    rules: Vec<Rule>,
}
impl Ticket {
    pub fn through(&self) -> Option<u64> {
        self.until
    }
    pub fn automatic_basis(&self) -> Basis {
        if self.rules[..self.saved_count]
            .iter()
            .any(|rule| rule.applies(&self.key) && rule.decision == Decision::Allow)
        {
            Basis::RememberedAllow
        } else {
            Basis::SessionAllow
        }
    }
    pub fn validate(&self, key: &Key) -> Result<()> {
        ensure!(self.key == *key, "operation changed");
        self.check(key.provider)
    }
    pub fn provider(&self) -> Option<Credential> {
        self.key.provider
    }
    pub fn check(&self, provider: Option<Credential>) -> Result<()> {
        ensure!(
            self.generation.get() == self.start,
            "context or rule changed"
        );
        if let Some(s) = &self.store {
            ensure!(
                s.load::<Saved>("rules")?.unwrap_or_default().revision == self.revision,
                "rules changed"
            );
        }
        let t = now()?;
        ensure!(self.until.is_none_or(|u| t <= u), "approval expired");
        let mut k = self.key.clone();
        if let Some(p) = provider {
            ensure!(
                k.provider.is_none_or(|known| p == known),
                "provider changed"
            );
            k.provider = Some(p);
        }
        if let Some(rule) = self
            .rules
            .iter()
            .find(|r| r.vote(&k, t, None) == Some(Decision::Block))
        {
            let basis = match rule.pattern {
                Match::Exact | Match::Notes => Basis::BlockOperation,
                Match::Provider => Basis::BlockProvider,
                Match::Application => Basis::BlockRelease,
            };
            return Err(Blocked(basis).into());
        }
        Ok(())
    }
}
impl Rules {
    pub fn ticket(&self, key: Key) -> Result<Ticket> {
        let saved = self.load()?;
        let mut rules = saved.rules;
        let saved_count = self.select(&mut rules, &key.principal, &key.release);
        // Bind the dispatch snapshot to the exact requesting release. The
        // stored rule stays anchored to the release the participant approved.
        for rule in &mut rules {
            rule.key.release = key.release.clone();
        }
        let t = now()?;
        let until = rules
            .iter()
            .filter(|r| r.applies(&key))
            .filter_map(|r| r.through)
            .filter(|u| *u >= t)
            .min();
        let check = Ticket {
            key,
            generation: self.generation.clone(),
            start: self.generation.get(),
            store: self.store.clone(),
            revision: saved.revision,
            until,
            saved_count,
            rules,
        };
        check.check(None)?;
        Ok(check)
    }
}

impl Library {
    pub fn key(&self, op: &Operation) -> Result<Key> {
        let (principal, provider, scope, notes_item) = if let Some(work) = &self.work {
            let notes = work.notes.as_ref().context("no signed in persona")?;
            ensure!(op.resource.schema == "text/plain", "expected text");
            let (scope, item) = if op.resource.id == 0 {
                let collection = Collection::named(notes.identities().1, "notes");
                (Scope::Collection(collection.collection), None)
            } else {
                let item = notes.target(&op.resource)?.item;
                (Scope::item(item), Some(item.collection.collection))
            };
            (notes.principal(), notes.provider(), scope, item)
        } else {
            (
                op.context.principal(),
                None,
                Scope::Item(Address::of(&op.resource.id.to_be_bytes())),
                None,
            )
        };
        let operation = match op.verb {
            "read" => Step::Read,
            "write" if op.resource.id != 0 => Step::Submit,
            "write" => Step::CreateText,
            _ => anyhow::bail!("unknown note operation"),
        };
        Ok(Key {
            principal,
            network: self
                .work
                .as_ref()
                .and_then(|w| w.notes.as_ref())
                .map(|n| n.identities().0),
            release: op.package.clone(),
            profile: profiles::IDS.into(),
            operation,
            provider,
            scope,
            notes_item,
        })
    }
}
impl Library {
    pub fn list_key(&self, pin: &Pin, context: super::Context) -> Key {
        let notes = self.work.as_ref().and_then(|w| w.notes.as_ref());
        let principal = notes
            .map(|n| n.principal())
            .unwrap_or_else(|| context.principal());
        Key {
            principal,
            network: notes.map(|n| n.identities().0),
            release: pin.clone(),
            profile: profiles::IDS.into(),
            operation: Step::List,
            provider: notes.and_then(|n| n.provider()),
            scope: notes.map_or(Scope::Session, |n| {
                Scope::Collection(Collection::named(n.identities().1, "notes").collection)
            }),
            notes_item: None,
        }
    }
    pub fn list_ticket(&self, pin: &Pin, context: super::Context) -> Result<Ticket> {
        // A one-time list can discover a changed assignment. Check blocks
        // against the cached and actual provider. Automatic lists stay pinned.
        let mut key = self.list_key(pin, context);
        let known = key.provider.take();
        let ticket = self.rules.ticket(key)?;
        ticket.check(known)?;
        Ok(ticket)
    }
}
impl Library {
    fn operation_key(&self, pin: &Pin, operation: Step) -> Result<Key> {
        let notes = self
            .work
            .as_ref()
            .and_then(|w| w.notes.as_ref())
            .context("no active signer")?;
        let profile = match operation {
            Step::Discover => profiles::DIRECTORY,
            Step::Purchase => tn_app::estimate::orders::SCHEMA,
            _ => anyhow::bail!("unsupported block"),
        };
        Ok(Key {
            principal: notes.principal(),
            network: Some(notes.identities().0),
            release: pin.clone(),
            profile: profile.into(),
            operation,
            provider: None,
            scope: Scope::Session,
            notes_item: None,
        })
    }
    pub fn directory_ticket(&self, pin: &Pin) -> Result<Ticket> {
        self.rules.ticket(self.operation_key(pin, Step::Discover)?)
    }
}
impl super::Desktop {
    pub(super) fn operation_key(&self, step: Step) -> Result<Key> {
        self.library
            .operation_key(&self.page.guest.as_ref().context("no guest")?.pin, step)
    }
    pub(super) fn purchase_ticket(&self) -> Result<Ticket> {
        self.library
            .rules
            .ticket(self.operation_key(Step::Purchase)?)
    }
}

/// Separate trusted terminal. Only narrow an existing approval while the
/// desktop is busy. Widening authority requires the desktop prompt.
pub fn manage(args: &[std::ffi::OsString]) -> Result<()> {
    use serde_json::json;
    use std::path::Path;
    use trust_network::activity::{Detail, Direction, Recipient, Snapshot};
    let (profile, args) = args.split_first().context("expected desktop profile")?;
    let root = Path::new(profile).join("work");
    ensure!(
        root.join(".tn-private").is_file(),
        "unknown desktop profile"
    );
    let store = crate::storage::Installation::open(&root)?;
    let space = store.local_scope("desktop/rules/1")?;
    let _lock = space.lock()?;
    let mut current = space.load::<Saved>("rules")?.unwrap_or_default();
    if args.is_empty() {
        let list = current
            .rules
            .iter()
            .map(|rule| Ok(json!({"id":current.id(rule)?,"label":rule.label(),"rule":rule})))
            .collect::<Result<Vec<_>>>()?;
        println!("{}", json!(list));
        return Ok(());
    }
    let [verb, digest, extra @ ..] = args else {
        anyhow::bail!("expected action and rule ID")
    };
    let index = current
        .rules
        .iter()
        .position(|rule| {
            current
                .id(rule)
                .is_ok_and(|d| Some(d.as_str()) == digest.to_str())
        })
        .context("unknown or stale rule")?;
    let r = &mut current.rules[index];
    let k = &r.key;
    match (verb.to_str(), extra) {
        (Some("preview"), [path]) => {
            let mut budget = 16 << 20;
            let snapshot = Snapshot::decode(&crate::activity_review::input(
                Path::new(path),
                &mut budget,
            )?)?;
            let subject: trust_network::Id = serde_json::from_value(json!(k.principal.subject))?;
            let matches=snapshot.events.iter().filter(|e|{
                if e.release!=Some(k.release.release_digest()) || e.network!=k.network || e.subject!=Some(subject)
                  || !matches!(e.detail,Detail::Sent{direction:Direction::Out,..}|Detail::Access{direction:Direction::Out,..}) {return false}
                let operation=match e.recipient {
                    Recipient::Ids(provider) if k.profile==profiles::IDS=>{
                        if r.pattern==Match::Application{return true}
                        if !(r.pattern==Match::Notes && r.decision==Decision::Block)
                            && k.provider.is_none_or(|p|p.id!=provider){return false}
                        if r.pattern==Match::Provider{return true}
                        // An item digest alone cannot establish the collection.
                        // Preview possible item requests only, never use these
                        // partial observations as authority for dispatch.
                        if r.pattern==Match::Notes && matches!(e.scope, Scope::Item(_)) {
                            return matches!((k.operation, e.operation),
                                (Step::List, Step::Read) | (Step::CreateText, Step::Submit));
                        }
                        if e.scope!=k.scope{return false}
                        e.operation
                    }
                    Recipient::Directory(_) if k.profile==profiles::DIRECTORY=>e.operation,
                    Recipient::SimulatedDesk(_) if k.profile==tn_app::estimate::orders::SCHEMA=>e.operation,
                    _=>return false
                };
                operation==k.operation
            }).map(|e|json!({"session":e.session,"action":e.action,"sequence":e.sequence,"time":e.time})).collect::<Vec<_>>();
            println!(
                "{}",
                json!({"possible_matches":matches,"gaps":snapshot.gaps,"truncated":snapshot.truncated,"provider_key":"not recorded"})
            );
            return Ok(());
        }
        (Some("block-provider"), [])
            if matches!(r.pattern, Match::Exact | Match::Notes)
                && k.provider.is_some()
                && k.profile == profiles::IDS =>
        {
            r.decision = Decision::Block;
            r.pattern = Match::Provider;
            r.through = None;
        }
        (Some("ask"), []) if r.decision == Decision::Allow => r.decision = Decision::Ask,
        (Some("until"), [time]) if r.decision == Decision::Allow => {
            let t = time.to_str().context("expected UTC seconds")?.parse()?;
            ensure!(
                r.through.is_none_or(|v| t <= v),
                "cannot extend an approval here"
            );
            r.through = Some(t);
        }
        _ => anyhow::bail!("expected preview, block-provider, ask or until for the selected rule"),
    }
    current.save(&space)
}

#[cfg(test)]
mod tests;
