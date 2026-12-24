//! One authorized view for a page, a snapshot or an ordered batch of notices.
use super::{Collections, Event, State};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Statement, Wallet};
use protocol::{
    authorization::{CircuitLimit, Grant, Permission, Revoke, Scope},
    profiles,
    resources::{
        Change, Changes, Content, Cursor, MAX_PAGE, Notice, Reply, Request, Snapshot, Stored,
        Target,
    },
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// A cursor can resume across at most this many changes to the selected target.
const WINDOW: usize = 64;

#[derive(Clone, Copy)]
pub(super) struct Session<'a> {
    pub caller: Credential,
    pub owner: Credential,
    pub limit: Option<&'a CircuitLimit>,
}

// A filter narrows the result within an authorized collection.
fn scope(target: Target) -> Result<Scope> {
    match target {
        Target::Filter { collection, .. } => collection.scope(),
        _ => target.scope(),
    }
}

impl Collections<'_> {
    /// Reject requests outside this circuit before lookup or public admission.
    /// The collection still checks current authority for each part of the reply.
    pub fn check_limit(limit: &CircuitLimit, request: &Request) -> Result<()> {
        let includes = |target, permission| -> Result<bool> {
            Ok(limit.capabilities.contains(&(permission, scope(target)?)))
        };
        let read = |target: Target| includes(target, target.read());
        let subscribe = |target: Target| includes(target, target.subscribe());
        let submit = |target: Target| includes(target, target.submit());
        let allowed = match request {
            Request::Read(item) | Request::Schema(item) => read(Target::Item(*item))?,
            Request::Part(pin, _) => read(Target::Item(pin.item))?,
            Request::List(_) | Request::Describe(_) => {
                read(Target::Collection(request.collection()))?
            }
            Request::Stage(s, ..) | Request::Submit(s) => {
                let item = s.record.body.item;
                // The reserved collection publishes service descriptors.
                item.collection.subject != item.collection.collection
                    && (submit(Target::Item(item))? || submit(Target::Collection(item.collection))?)
            }
            // A snapshot without read access still supplies a cursor.
            Request::Snapshot(target) | Request::Poll(target, _) => subscribe(*target)?,
            Request::Continue(target, ..) => subscribe(*target)? && read(*target)?,
            Request::Public(_)
            | Request::Release(_)
            | Request::Checkpoint(..)
            | Request::History(..)
            | Request::ExportData(..)
            | Request::Define(_)
            | Request::Grant(..)
            | Request::Withdraw(..) => false,
        };
        ensure!(
            allowed && limit.supported(profiles::IDS),
            "outside circuit limit"
        );
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct Access {
    live: BTreeMap<Address, Signed<Grant>>,
    withdrawn: BTreeSet<Address>,
}

impl Access {
    pub(super) fn accept(&mut self, reference: Address, grant: &Signed<Grant>) {
        self.live.insert(reference, grant.clone());
    }

    pub(super) fn revoke(&mut self, reference: Address) {
        self.live.remove(&reference);
        self.withdrawn.insert(reference);
    }

    pub(super) fn grant(
        &self,
        network: Credential,
        provider: Id,
        owner: Credential,
        target: Target,
        grant: Box<Signed<Grant>>,
    ) -> Result<(Option<Event>, Reply)> {
        profiles::find("ids/2")
            .context("missing identity profile")?
            .verify_grant(&grant, owner, network, provider, &target.scope()?)?;
        for permission in grant.body.rights.permissions() {
            ensure!(
                *permission == target.read()
                    || *permission == target.submit()
                    || *permission == target.subscribe(),
                "owner-only operation"
            );
        }
        let reference = grant.reference()?;
        ensure!(!self.withdrawn.contains(&reference), "grant withdrawn");
        ensure!(types::now()? <= grant.body.through, "grant expired");
        let event =
            (!self.live.contains_key(&reference)).then_some(Event::Granted { reference, grant });
        Ok((event, Reply::Granted(reference)))
    }

    pub(super) fn withdraw(&self, claim: Signed<Revoke>) -> Result<(Option<Event>, ())> {
        let key = claim.body.grant;
        if self.withdrawn.contains(&key) {
            return Ok((None, ()));
        }
        ensure!(self.live.contains_key(&key), "unknown grant");
        Ok((Some(Event::Withdrawn(claim)), ()))
    }

    fn permits(
        &self,
        session: Session<'_>,
        target: Target,
        permission: Permission,
        now: u64,
    ) -> Result<bool> {
        let required = (permission, scope(target)?);
        if session
            .limit
            .is_some_and(|limit| !limit.capabilities.contains(&required))
        {
            return Ok(false);
        }
        if session.caller == session.owner {
            return Ok(true);
        }
        let (permission, scope) = required;
        Ok(self.live.values().any(|grant| {
            grant.body.scope == scope && grant.body.covers(session.caller.id, &permission, now)
        }))
    }

    pub(super) fn read(&self, session: Session<'_>, target: Target) -> Result<()> {
        ensure!(
            self.permits(session, target, target.read(), types::now()?)?,
            "resource permission denied"
        );
        Ok(())
    }

    pub(super) fn submit(
        &self,
        session: Session<'_>,
        item: protocol::resources::Item,
    ) -> Result<()> {
        let now = types::now()?;
        // Both the limit and the live grant must cover the same operation.
        for target in [Target::Item(item), Target::Collection(item.collection)] {
            if self.permits(session, target, target.submit(), now)? {
                return Ok(());
            }
        }
        anyhow::bail!("resource permission denied")
    }
}

// Keep the seed private. No journal offset or activity on unrelated items is exposed.
#[derive(Serialize)]
struct Seed {
    network: Credential,
    assignment_revision: u64,
    subject: Id,
    target: Target,
}
impl Statement for Seed {
    const SCHEMA: &'static str = "ids/private-feed/1";
}

pub(super) struct Feed<'a> {
    seed: Address,
    target: Target,
    visible: Vec<&'a Stored>,
    readable: bool,
}

impl<'a> Feed<'a> {
    pub(super) fn open(
        state: &'a State,
        network: Credential,
        provider: &Wallet,
        assignment_revision: u64,
        session: Session<'_>,
        target: Target,
    ) -> Result<Self> {
        let now = types::now()?;
        state.active()?;
        let allowed = |permission| state.access.permits(session, target, permission, now);
        ensure!(allowed(target.subscribe())?, "resource permission denied");
        let readable = allowed(target.read())?;
        let seed = provider
            .sign(Seed {
                network,
                assignment_revision,
                subject: session.caller.id,
                target,
            })?
            .reference()?;
        let visible = state
            .history
            .iter()
            // Include the first departure so a subscriber can evict a prior match.
            .filter(|r| {
                let body = &r.record.body;
                target.matches(body)
                    || state
                        .revision(body.item.key, body.revision - 1)
                        .is_some_and(|prev| target.matches(&prev.record.body))
            })
            .collect();
        Ok(Self {
            seed,
            target,
            visible,
            readable,
        })
    }

    fn cursor(&self, position: usize) -> Result<Cursor> {
        let last = self.visible[..position]
            .last()
            .map(|r| r.receipt.body.record);
        Ok(Cursor(Address::of(&serde_json::to_vec(&(
            self.seed, position, last,
        ))?)))
    }

    fn position(&self, cursor: Cursor) -> Result<usize> {
        let end = self.visible.len();
        for pos in (end.saturating_sub(WINDOW)..=end).rev() {
            if self.cursor(pos)? == cursor {
                return Ok(pos);
            }
        }
        anyhow::bail!("invalid or expired cursor, start a new snapshot")
    }

    pub(super) fn snapshot(&self, continuation: Option<(Cursor, Address)>) -> Result<Reply> {
        let (end, after) = match continuation {
            None => (self.visible.len(), None),
            Some((cursor, after)) => {
                ensure!(self.readable, "resource permission denied");
                (self.position(cursor)?, Some(after))
            }
        };
        let page = self.readable.then(|| {
            let mut heads = BTreeMap::new();
            for stored in &self.visible[..end] {
                let body = &stored.record.body;
                heads.insert(body.item.key, *stored);
            }
            super::page(
                heads.into_values().filter(|r| {
                    self.target.matches(&r.record.body)
                        && r.record.body.content != Content::Removed
                        && after.is_none_or(|key| r.record.body.item.key > key)
                }),
                MAX_PAGE,
            )
        });
        Ok(Reply::Snapshot(Snapshot {
            cursor: self.cursor(end)?,
            page,
        }))
    }

    pub(super) fn poll(&self, cursor: Cursor) -> Result<Reply> {
        let start = self.position(cursor)?;
        let end = (start + MAX_PAGE).min(self.visible.len());
        let notices = self.visible[start..end]
            .iter()
            .map(|entry| {
                let body = &entry.record.body;
                let change = if body.content == Content::Removed {
                    Change::Removed
                } else if !self.target.matches(body) {
                    Change::Left
                } else if body.revision == 1 {
                    Change::Created
                } else {
                    Change::Replaced
                };
                Notice {
                    item: body.item,
                    revision: body.revision,
                    change,
                }
            })
            .collect();
        Ok(Reply::Changes(Changes {
            cursor: self.cursor(end)?,
            notices,
        }))
    }
}

impl Access {
    pub(super) fn grants(&self) -> impl Iterator<Item = &Signed<Grant>> {
        self.live.values()
    }

    pub(super) fn live_references(&self) -> Vec<Address> {
        self.live.keys().copied().collect()
    }
}
