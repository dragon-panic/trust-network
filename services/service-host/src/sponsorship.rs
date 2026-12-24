//! A local adapter holds the two signing authorities. The synchronizer can
//! request exactly one scoped action and never receives either wallet.
use anyhow::{Context, Result, ensure};
use client::Authority;
use crypto::{Address, Id, Signed, Wallet};
use directory::{Directory, Locator, Registration};
use protocol::{
    federation::{Mandate, Sponsorship, Synchronize},
    group::{self, Action, Change, Reply, Request},
};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
use store::{Aggregate, Stream};

#[derive(Clone, Serialize, Deserialize)]
struct Visit {
    slot: Id,
    mandate: Signed<Mandate>,
    evidence: Signed<Sponsorship>,
    request: Signed<Synchronize>,
    application: Signed<Registration>,
    after: u64,
}

impl Visit {
    fn action(&self) -> Action {
        let evidence = &self.evidence.body;
        Action::Visit {
            member: self.application.issuer.id,
            slot: self.slot,
            serial: evidence.revision,
            through: (!evidence.withdraw).then_some(evidence.through),
        }
    }
}

#[derive(Serialize, Deserialize)]
enum Event {
    Closed {
        mandate: Box<Signed<Mandate>>,
        evidence: Box<Signed<Sponsorship>>,
        request: Box<Signed<Synchronize>>,
    },
    Reserved(Box<Visit>),
    Applied(Box<Signed<Change>>),
}

#[derive(Default)]
struct Mapping {
    closed: Option<Signed<Synchronize>>,
    current: Option<Visit>,
    result: Option<Signed<Change>>,
}

impl Aggregate for Mapping {
    type Event = Event;
    fn apply(&mut self, event: &Event) {
        match event {
            Event::Closed { request, .. } => self.closed = Some(*request.clone()),
            Event::Reserved(visit) => {
                self.current = Some(*visit.clone());
                self.result = None;
            }
            Event::Applied(change) => self.result = Some(*change.clone()),
        }
    }
}

pub struct Office<'a> {
    /// Stable, private destination operator storage.
    pub root: &'a Path,
    pub directory: &'a Directory,
    pub operator: &'a Wallet,
    pub authority: &'a Authority,
    pub group: &'a Wallet,
    pub locator: &'a Locator,
}

fn now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

impl Office<'_> {
    /// Supply Lee's signed application on first use. Updates need only the
    /// new sponsor evidence and request under the same local mandate.
    /// A withdrawal received before the first admission has no group change.
    pub fn synchronize(
        &self,
        mandate: &Signed<Mandate>,
        evidence: &Signed<Sponsorship>,
        request: &Signed<Synchronize>,
        application: Option<&Signed<Registration>>,
    ) -> Result<Option<Signed<Change>>> {
        let local = self.operator.credential();
        let m = &mandate.body;
        let terms = &evidence.body;
        Synchronize::verify(local, mandate, evidence, request, now()?)?;
        ensure!(
            self.directory.authority == local
                && self.authority.issuer == local
                && self.group.credential() == m.group
                && self.locator.ids == m.provider
                && self.directory.admission_credential(m.synchronizer.id)? == m.synchronizer
                && self.directory.admission_credential(m.group.id)? == m.group
                && self.directory.admission_credential(m.provider.id)? == m.provider
                && self
                    .directory
                    .placement(m.group.id, group::collection(m.group.id).collection)?
                    .locator
                    == *self.locator,
            "unrecognized local mandate"
        );
        // Reject an already displaced signer before contacting a roster.
        // A first choice is committed only after validating the local
        // mapping below. A racing replacement is checked at that cutoff.
        ensure!(
            self.directory
                .peer_authority(self.operator, m.sponsor.id)?
                .is_none_or(|pin| pin == m.sponsor),
            "unrecognized sponsor authority"
        );
        let approve = || {
            Synchronize::verify(local, mandate, evidence, request, now()?)?;
            self.directory.approve_peer(self.operator, m.sponsor)
        };
        let registered = if let Some(app) = application {
            ensure!(
                app.reference()? == terms.application && app.issuer.id != terms.subject,
                "unrelated destination application"
            );
            self.directory.visitor_enrolled(app)?
        } else {
            false
        };
        let scope = Address::of(&serde_json::to_vec(&(
            local,
            m.sponsor,
            terms.subject,
            m.purpose,
        ))?);
        let stream = Stream::<Mapping>::new(self.root.join("visits").join(scope.to_string()));
        // A withdrawal may arrive first. Keep its proof even when there is
        // no local application or group slot to close.
        if stream.decide(|state, _| {
            if let Some(old) = &state.closed {
                ensure!(old == request, "withdrawn sponsorship");
                approve()?;
                return Ok((None, true));
            }
            if terms.withdraw && state.current.is_none() {
                let event = Event::Closed {
                    mandate: Box::new(mandate.clone()),
                    evidence: Box::new(evidence.clone()),
                    request: Box::new(request.clone()),
                };
                approve()?;
                return Ok((Some(event), true));
            }
            Ok((None, false))
        })? {
            return Ok(None);
        }
        let group = m.group.id;
        let call = |op| self.authority.group(self.group, m.provider, &op);
        let Reply::Roster { revision: head, .. } = call(Request::Roster { group })? else {
            anyhow::bail!("expected roster")
        };
        // Reserve one immutable application and a private local slot. No
        // network request runs under the journal's decision lock.
        let (visit, result) = stream.decide(|state, _| {
            ensure!(state.closed.is_none(), "withdrawn sponsorship");
            let (slot, application) = if let Some(previous) = &state.current {
                ensure!(
                    previous.mandate == *mandate
                        && previous.evidence.body.application == terms.application
                        && previous.application.reference()? == terms.application
                        && application.is_none_or(|a| a == &previous.application),
                    "different sponsorship mapping"
                );
                if previous.request == *request {
                    approve()?;
                    return Ok((None, (previous.clone(), state.result.clone())));
                }
                ensure!(
                    !previous.evidence.body.withdraw
                        && previous.evidence.body.revision < terms.revision,
                    "stale or withdrawn sponsorship"
                );
                (previous.slot, previous.application.clone())
            } else {
                ensure!(!terms.withdraw && !registered, "expected a fresh visit");
                (
                    Id::new()?,
                    application.context("initial application required")?.clone(),
                )
            };
            let visit = Visit {
                slot,
                mandate: mandate.clone(),
                evidence: evidence.clone(),
                request: request.clone(),
                application,
                after: head,
            };
            approve()?;
            Ok((
                Some(Event::Reserved(Box::new(visit.clone()))),
                (visit, None),
            ))
        })?;
        if let Some(result) = result {
            return Ok(Some(result));
        }
        if !terms.withdraw {
            if !self.directory.visitor_enrolled(&visit.application)? {
                self.directory.register(
                    self.operator,
                    visit.application.clone(),
                    self.locator.clone(),
                )?;
            }
            self.directory
                .admission_credential(visit.application.issuer.id)?;
        }
        let action = visit.action();
        let mut after = visit.after;
        // A lost reply after the IDS committed can be recovered even if a
        // different group editor has since advanced the journal.
        let change = 'recover: loop {
            if after >= head {
                ensure!(after == head, "group history rolled back");
                Synchronize::verify(local, mandate, evidence, request, now()?)?;
                let signed = self.group.sign(Change {
                    network: local,
                    provider: m.provider,
                    group,
                    actor: group,
                    revision: head.checked_add(1).context("group revision overflow")?,
                    action,
                })?;
                call(Request::Apply(Box::new(signed.clone())))?;
                break signed;
            }
            let Reply::Changes(changes) = call(Request::Changes { group, after })? else {
                anyhow::bail!("expected group history")
            };
            ensure!(!changes.is_empty(), "incomplete group history");
            for change in changes {
                if change.body.action == action {
                    break 'recover change;
                }
                after = change.body.revision;
            }
        };
        stream.decide(|state, _| {
            ensure!(
                state
                    .current
                    .as_ref()
                    .is_some_and(|v| &v.request == request),
                "visit superseded"
            );
            if let Some(previous) = &state.result {
                ensure!(previous == &change, "different applied visit");
                return Ok((None, Some(previous.clone())));
            }
            Ok((Some(Event::Applied(Box::new(change.clone()))), Some(change)))
        })
    }
}

#[cfg(test)]
mod tests;
