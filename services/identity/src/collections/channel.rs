//! One append-only source per author. The ordinary collection checkpoint
//! carries signed events and their original acceptance evidence.
mod control;
use super::{Collections, Event as Journal, State};
use anyhow::{Context, Result, ensure};
use crypto::{Credential, Id, Signed};
use protocol::{
    channel::{
        Action, Channel, Definition, EVENT, Event, Group, Kind, Pin, Reply, Request, Status, Use,
    },
    resolution::{Lookup, Resolution},
    resources::{self, Acceptance, Collection, MAX_PAGE, Record, Stored},
};
use serde::{Deserialize, Serialize};
use store::{Aggregate, Stream};

impl Collections<'_> {
    fn assigned(
        &self,
        collection: Collection,
        resolve: &impl Fn(&Lookup) -> Result<Signed<Resolution>>,
    ) -> Result<(Lookup, Signed<Resolution>)> {
        let lookup = Lookup::new(collection.subject, Some(collection.collection))?;
        let resolution = resolve(&lookup)?;
        lookup.verify(&resolution, self.network)?;
        ensure!(
            resolution
                .body
                .assignment
                .as_ref()
                .is_some_and(|a| a.locator.ids == self.provider.credential()),
            "wrong channel provider"
        );
        Ok((lookup, resolution))
    }

    pub fn channel(
        &self,
        actor: Credential,
        request: Request,
        resolve: impl Fn(&Lookup) -> Result<Signed<Resolution>>,
        member: impl Fn(Group, Id) -> Result<bool>,
        check: impl Fn(Channel, Id, Id, Use) -> Result<Signed<Definition>>,
    ) -> Result<Reply> {
        let Some((author, purpose)) = request.source() else {
            return self.control(actor, request, resolve, member);
        };
        let channel = request.channel;
        ensure!(self.network == channel.network, "wrong source network");
        let collection = channel.source(author)?;
        let (lookup, resolution) = self.assigned(collection, &resolve)?;
        let owner = resolution.body.credential;
        if purpose == Use::Post {
            ensure!(owner == actor, "source owner required");
        }
        // The author cannot supply a cached decision in the request.
        let terms = check(channel, actor.id, author, purpose)?;
        terms.verify(self.network)?;
        ensure!(
            terms.body.channel == channel && terms.body.status == Status::Active,
            "wrong channel decision"
        );
        let stream = self.stream(collection);
        let definition = resources::Definition {
            collection,
            schemas: vec![EVENT.into()],
            metadata: Default::default(),
        };
        let active = |state: &State| -> Result<()> {
            state.active()?;
            ensure!(
                state.definition.as_ref().is_none_or(|d| *d == definition),
                "wrong source collection"
            );
            Ok(())
        };
        let verify = |record: &Signed<Record>| -> Result<_> {
            let event = Event::decode(record)?;
            let h = event.header;
            ensure!(
                h.channel == channel && h.author == author,
                "wrong source event"
            );
            let pin = Record::verify(record, owner, h.item()?, EVENT)?;
            Ok((pin, h))
        };
        let fresh = |h: &protocol::channel::Header| -> Result<()> {
            ensure!(
                h.terms == terms.reference()? && h.key == terms.body.key,
                "refresh channel before publishing"
            );
            Ok(())
        };
        match request.action {
            Action::Store {
                record,
                offset,
                bytes,
            } => {
                let (pin, h) = verify(&record)?;
                let state = stream.state()?;
                active(&state)?;
                let payload = h.attachment.context("no attachment")?;
                if let Some(prior) = state.current(pin.item.key) {
                    ensure!(prior.record == *record, "conflicting operation");
                    ensure!(
                        !withdrawn(&state, Event::pin(&record)?)?,
                        "attachment withdrawn"
                    );
                } else {
                    fresh(&h)?;
                    next(&state, h)?;
                    self.stage(&pin, payload, actor, offset, &bytes)?;
                }
                Ok(Reply::Staged)
            }
            Action::Append(record) => {
                let (pin, h) = verify(&record)?;
                let receipt = self.provider.sign(Acceptance {
                    record: pin.digest,
                    resolution: resolution.reference()?,
                })?;
                let stored = Stored {
                    record: *record,
                    lookup,
                    resolution,
                    receipt,
                };
                stream.decide(|state, _| {
                    active(state)?;
                    if state.definition.is_none() {
                        fresh(&h)?;
                        next(state, h)?;
                        return Ok((Some(Journal::Defined(definition.clone())), ()));
                    }
                    Ok((None, ()))
                })?;
                stream.decide(|state, _| {
                    active(state)?;
                    if let Some(prior) = state.current(pin.item.key) {
                        ensure!(prior.record == stored.record, "conflicting operation");
                        return Ok((None, Reply::Accepted(Box::new(prior.clone()))));
                    }
                    fresh(&h)?;
                    ensure!(state.history.len() < self.revision_limit, "collection full");
                    next(state, h)?;
                    if let Some(payload) = h.attachment {
                        self.complete(&pin, payload, actor, false)?;
                    }
                    Ok((
                        Some(Journal::Accepted(Box::new(stored.clone()))),
                        Reply::Accepted(Box::new(stored)),
                    ))
                })
            }
            Action::Page { after, .. } | Action::Follow { after, .. } => {
                let state = stream.state()?;
                active(&state)?;
                let position = match after {
                    Some(pin) => find(&state, pin)?.0 + 1,
                    None => 0,
                };
                let page = &state.history[position..];
                if purpose == Use::Follow {
                    return Ok(Reply::Changed(
                        page.last().map(|s| Event::pin(&s.record)).transpose()?,
                    ));
                }
                Ok(Reply::Page(page[..page.len().min(MAX_PAGE)].to_vec()))
            }
            Action::Part { event, offset } => {
                let state = stream.state()?;
                active(&state)?;
                let (_, stored) = find(&state, event)?;
                ensure!(!withdrawn(&state, event)?, "attachment withdrawn");
                let payload = Event::decode(&stored.record)?
                    .header
                    .attachment
                    .context("no attachment")?;
                let current = resolution.body.assignment.context("missing assignment")?;
                let pin =
                    stored.verify_at(self.network, &current, stored.record.body.item, EVENT)?;
                let resources::Reply::Part { offset, bytes } = self.part(&pin, payload, offset)?
                else {
                    anyhow::bail!("missing channel bytes")
                };
                Ok(Reply::Part {
                    payload,
                    offset,
                    bytes,
                })
            }
            _ => anyhow::bail!("expected source action"),
        }
    }
}

fn find(state: &State, pin: Pin) -> Result<(usize, &Stored)> {
    let (index, stored) = state
        .history
        .iter()
        .enumerate()
        .find(|(_, s)| s.receipt.body.record == pin.digest)
        .context("missing channel event")?;
    ensure!(Event::pin(&stored.record)? == pin, "wrong channel pin");
    Ok((index, stored))
}

fn withdrawn(state: &State, pin: Pin) -> Result<bool> {
    for stored in state.history.iter().rev() {
        if Event::decode(&stored.record)?.header.kind == Kind::Withdraw(pin) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn next(state: &State, h: protocol::channel::Header) -> Result<()> {
    ensure!(
        h.sequence == state.history.len() as u64 + 1,
        "source sequence conflict"
    );
    match h.kind {
        Kind::Withdraw(target) => {
            let (_, prior) = find(state, target)?;
            ensure!(
                matches!(Event::decode(&prior.record)?.header.kind, Kind::Post { .. })
                    && !withdrawn(state, target)?,
                "invalid withdrawal target"
            );
        }
        Kind::Post { work, revision, .. } => {
            let mut previous = 0;
            for stored in state.history.iter().rev() {
                if let Kind::Post {
                    work: id,
                    revision: n,
                    ..
                } = Event::decode(&stored.record)?.header.kind
                    && id == work
                {
                    previous = n;
                    break;
                }
            }
            ensure!(
                previous.checked_add(1) == Some(revision),
                "wrong work revision"
            );
        }
    }
    Ok(())
}
