//! One decision stream per recovery agreement. Only verified, durable body
//! references enter the journal. Replays never perform an operation again.
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Wallet};
use protocol::{
    Pattern,
    recovery::{Action::*, Outcome::*, *},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use store::{Aggregate, Stream};

#[derive(Serialize, Deserialize)]
enum Event {
    Decided {
        request: Id,
        caller: Credential,
        reply: Box<Signed<Reply>>,
    },
    Reviewed(Id),
}
#[derive(Default)]
struct State {
    decisions: BTreeMap<Id, Signed<Reply>>,
    agreement: Option<(Credential, Enrollment)>,
    receipts: BTreeMap<u64, Signed<Receipt>>,
    attempts: BTreeMap<Id, Attempt>,
    revoked: Vec<Credential>,
    closed: bool,
}
struct Attempt {
    challenge: Signed<Challenge>,
    pending: bool,
    reviewed: bool,
    approved: bool,
}
impl Aggregate for State {
    type Event = Event;
    fn apply(&mut self, event: &Event) {
        match event {
            Event::Reviewed(id) => self.attempts.get_mut(id).unwrap().reviewed = true,
            Event::Decided {
                request,
                caller,
                reply,
            } => {
                match &reply.body.outcome {
                    Enrolled(e) => self.agreement = Some((*caller, e.clone())),
                    Stored(r) => {
                        self.receipts.insert(r.body.version, r.clone());
                    }
                    ChallengeIssued(c) => {
                        self.attempts.insert(
                            c.body.attempt,
                            Attempt {
                                challenge: c.clone(),
                                pending: false,
                                reviewed: false,
                                approved: false,
                            },
                        );
                    }
                    Pending { attempt, .. } => {
                        self.attempts.get_mut(attempt).unwrap().pending = true
                    }
                    Approved { attempt, .. } => {
                        self.attempts.get_mut(attempt).unwrap().approved = true
                    }
                    Revoked { authority } => self.revoked.push(*authority),
                    Terminated { .. } => self.closed = true,
                    Refused => {}
                    _ => unreachable!("query in journal"),
                }
                self.decisions.insert(*request, *reply.clone());
            }
        }
    }
}
fn now() -> Result<u64> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs())
}

pub struct Provider {
    pub service: Wallet,
    pub terms: Terms,
    pub root: PathBuf,
}
impl Provider {
    fn stream(&self, id: Id) -> Stream<State> {
        Stream::new(self.root.join(id.to_string()).join("decisions"))
    }
    fn body(&self, id: Id, digest: Address) -> PathBuf {
        self.root
            .join(id.to_string())
            .join("objects")
            .join(digest.to_string())
    }
    fn read(&self, r: &Receipt, at: u64) -> Option<Vec<u8>> {
        if at > r.retain_through {
            return None;
        }
        let path = self.body(r.agreement, r.digest);
        if fs::metadata(&path).ok()?.len() != r.length {
            return None;
        }
        let bytes = fs::read(path).ok()?;
        (Address::of(&bytes) == r.digest).then_some(bytes)
    }
    /// Run before serving under the endpoint's exclusive lock.
    pub fn clean(&self) -> Result<()> {
        if !self.root.exists() {
            return Ok(());
        }
        for dir in self.root.read_dir()? {
            let dir = dir?;
            let Ok(id) = dir.file_name().to_string_lossy().parse::<Id>() else {
                continue;
            };
            let state = self.stream(id).state()?;
            let objects = dir.path().join("objects");
            if !objects.exists() {
                continue;
            }
            for entry in objects.read_dir()? {
                let file = entry?;
                if !state
                    .receipts
                    .values()
                    .any(|r| file.path() == self.body(id, r.body.digest))
                {
                    fs::remove_file(file.path())?;
                }
            }
        }
        Ok(())
    }
    pub fn dispatch(
        &self,
        actor: Credential,
        pattern: Pattern,
        request: &Signed<Request>,
    ) -> Result<Signed<Reply>> {
        request.verify(actor)?;
        let q = &request.body;
        q.scope()?;
        ensure!(
            q.provider == self.service.credential() && pattern == q.action.permission().pattern(),
            "invalid recovery request"
        );
        let digest = request.reference()?;
        let sign = |outcome| {
            self.service.sign(Reply {
                request: digest,
                agreement: q.agreement,
                outcome,
            })
        };
        let Some(id) = q.agreement else {
            return sign(Offer(self.terms.clone()));
        };
        let stream = self.stream(id);
        if pattern == Pattern::Query {
            let state = stream.state()?;
            return sign(self.evaluate(&state, id, actor, &q.action, now()?)?);
        }
        stream.decide(|s, _| {
            if let Some(previous) = s.decisions.get(&q.id) {
                return Ok((
                    None,
                    if previous.body.request == digest {
                        previous.clone()
                    } else {
                        sign(Refused)?
                    },
                ));
            }
            let reply = sign(self.evaluate(s, id, actor, &q.action, now()?)?)?;
            Ok((
                Some(Event::Decided {
                    request: q.id,
                    caller: actor,
                    reply: Box::new(reply.clone()),
                }),
                reply,
            ))
        })
    }
    fn evaluate(
        &self,
        s: &State,
        id: Id,
        actor: Credential,
        action: &Action,
        at: u64,
    ) -> Result<Outcome> {
        if s.closed {
            return Ok(Refused);
        }
        if let EnrollRecovery(e) = action {
            return Ok(
                if s.agreement.is_none() && e.validate(actor).is_ok() && e.terms == self.terms {
                    Enrolled(e.clone())
                } else {
                    Refused
                },
            );
        }
        let Some((admin, e)) = &s.agreement else {
            return Ok(Refused);
        };
        let t = &e.terms;
        let authority = |who: &Credential| e.authorities.contains(who) && !s.revoked.contains(who);
        let live = |attempt: &Attempt| {
            at <= attempt.challenge.body.through && authority(&attempt.challenge.body.authority)
        };
        let latest = s.receipts.last_key_value().map(|(_, r)| r);
        Ok(match action {
            StoreSnapshot {
                version,
                predecessor,
                digest,
                length,
                data,
            } if actor == e.writer => {
                let used: u64 = s.receipts.values().map(|r| r.body.length).sum();
                if *version != s.receipts.len() as u64 + 1
                    || *predecessor != latest.map(|r| r.body.digest)
                    || !(1..=t.limit).contains(length)
                    || *length != data.len() as u64
                    || Address::of(data) != *digest
                    || t.capacity.saturating_sub(used) < *length
                {
                    return Ok(Refused);
                }
                let path = self.body(id, *digest);
                let parent = path.parent().unwrap();
                fs::create_dir_all(parent)?;
                store::install_or_compare(&path, data)?;
                sync_parents(parent, &self.root)?;
                Stored(self.service.sign(Receipt {
                    agreement: id,
                    version: *version,
                    predecessor: *predecessor,
                    digest: *digest,
                    length: *length,
                    retain_through: at + t.retention,
                })?)
            }
            GetStatus if actor == e.writer || actor == *admin || authority(&actor) => {
                let pending = s
                    .attempts
                    .iter()
                    .filter(|(_, a)| {
                        live(a)
                            && !a.approved
                            && (actor == *admin || actor == a.challenge.body.authority)
                    })
                    .map(|(id, _)| *id)
                    .collect();
                Current(Status {
                    latest: latest.cloned(),
                    available: latest.is_some_and(|r| self.read(&r.body, at).is_some()),
                    pending,
                    revoked: if actor == *admin {
                        s.revoked.clone()
                    } else {
                        vec![]
                    },
                })
            }
            BeginRecovery { version, recipient } if authority(&actor) => {
                let Some(r) = s.receipts.get(version) else {
                    return Ok(Refused);
                };
                if recipient.id == actor.id
                    || recipient.key == actor.key
                    || self.read(&r.body, at).is_none()
                    || s.attempts.values().filter(|a| live(a)).count() >= 32
                {
                    return Ok(Refused);
                }
                ChallengeIssued(self.service.sign(Challenge {
                    agreement: id,
                    attempt: Id::new()?,
                    authority: actor,
                    method: t.method.clone(),
                    version: *version,
                    recipient: *recipient,
                    through: (at + t.seconds).min(r.body.retain_through),
                })?)
            }
            SubmitEvidence { challenge } if authority(&actor) => {
                let Some(a) = s.attempts.values().find(|a| {
                    live(a)
                        && a.challenge.body.authority == actor
                        && a.challenge.reference().ok() == Some(*challenge)
                }) else {
                    return Ok(Refused);
                };
                let Challenge {
                    attempt, through, ..
                } = a.challenge.body;
                if t.method == REVIEW && !a.reviewed {
                    Pending { attempt, through }
                } else {
                    Approved { attempt, through }
                }
            }
            RetrieveSnapshot { attempt } => {
                let Some(a) = s
                    .attempts
                    .get(attempt)
                    .filter(|a| a.approved && live(a) && a.challenge.body.recipient == actor)
                else {
                    return Ok(Refused);
                };
                let receipt = &s.receipts[&a.challenge.body.version];
                let Some(data) = self.read(&receipt.body, at) else {
                    return Ok(Refused);
                };
                Snapshot {
                    receipt: receipt.clone(),
                    data,
                }
            }
            RevokeRecovery { authority: who } if actor == *admin && authority(who) => {
                Revoked { authority: *who }
            }
            TerminateAgreement if actor == *admin => Terminated {
                retain_through: s
                    .receipts
                    .values()
                    .map(|r| r.body.retain_through)
                    .max()
                    .unwrap_or(0),
            },
            _ => Refused,
        })
    }
    pub fn review(&self, id: Id, attempt: Id) -> Result<()> {
        self.stream(id).decide(|s, _| {
            let a = s.attempts.get(&attempt).context("unknown attempt")?;
            ensure!(
                !s.closed
                    && a.pending
                    && !a.approved
                    && a.challenge.body.through >= now()?
                    && !s.revoked.contains(&a.challenge.body.authority),
                "inactive attempt"
            );
            Ok(((!a.reviewed).then_some(Event::Reviewed(attempt)), ()))
        })
    }
}
fn sync_parents(dir: &Path, root: &Path) -> Result<()> {
    for path in dir.ancestors() {
        fs::File::open(path)?.sync_all()?;
        if path == root {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
