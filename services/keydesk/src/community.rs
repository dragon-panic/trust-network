//! The desk orders membership and publication in a single club journal.
//! Only the current IDS can confirm the publisher's still-live delegation.
use anyhow::{Context, Result, ensure};
use circuit::Caller;
use crypto::{Credential, Id, Signed};
use protocol::{
    community::{Club, History, Issue, Key, Reply, Request, Seat, Status},
    profiles,
    resources::{Item, Link, Record, Stored},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};
use store::{Aggregate, Stream};

#[derive(Serialize, Deserialize)]
enum Event {
    Seat {
        change: Box<Signed<Record>>,
        seat: Box<Seat>,
        at: u64,
    },
    Issue {
        issue: Box<Issue>,
        key: Key,
    },
}

struct Enrollment {
    change: Signed<Record>,
    seat: Seat,
    joined: u64,
}

struct Publication {
    issue: Issue,
    key: Key,
    sequence: u64,
}

#[derive(Default)]
struct Roster {
    sequence: u64,
    members: BTreeMap<Id, Enrollment>,
    changes: BTreeMap<(Id, u64), Signed<Record>>,
    issues: BTreeMap<Item, Publication>,
}

impl Aggregate for Roster {
    type Event = Event;
    fn apply(&mut self, event: &Event) {
        self.sequence += 1;
        match event {
            Event::Seat { change, seat, at } => {
                self.changes
                    .insert((seat.person.id, change.body.revision), *change.clone());
                let joined = self
                    .members
                    .get(&seat.person.id)
                    .filter(|prior| {
                        prior.seat.reader
                            && prior.seat.person == seat.person
                            && prior.seat.through >= *at
                    })
                    .map_or(self.sequence, |prior| prior.joined);
                self.members.insert(
                    seat.person.id,
                    Enrollment {
                        seat: *seat.clone(),
                        change: *change.clone(),
                        joined,
                    },
                );
            }
            Event::Issue { issue, key } => {
                self.issues.insert(
                    issue.pin.item,
                    Publication {
                        issue: *issue.clone(),
                        key: key.clone(),
                        sequence: self.sequence,
                    },
                );
            }
        }
    }
}

impl Roster {
    fn status(&self, club: Club, person: Id) -> Reply {
        Reply::Status(Box::new(Status {
            club,
            seat: self.members.get(&person).map(|m| m.change.clone()),
        }))
    }

    fn set(
        &self,
        club: Club,
        change: Box<Signed<Record>>,
        seat: Seat,
        now: u64,
    ) -> Result<(Option<Event>, Reply)> {
        let prior = self.members.get(&seat.person.id);
        if let Some(old) = self.changes.get(&(seat.person.id, change.body.revision)) {
            ensure!(old == change.as_ref(), "competing roster change");
            return Ok((
                None,
                Reply::Status(Box::new(Status {
                    club,
                    seat: Some(old.clone()),
                })),
            ));
        }
        ensure!(
            change.body.revision
                == prior
                    .map_or(0, |p| p.change.body.revision)
                    .checked_add(1)
                    .context("seat revision exhausted")?,
            "competing roster change"
        );
        ensure!(
            if seat.reader || seat.editor {
                seat.through >= now
            } else {
                seat.through == 0
            },
            "invalid role expiry"
        );
        let reply = Reply::Status(Box::new(Status {
            club,
            seat: Some(*change.clone()),
        }));
        Ok((
            Some(Event::Seat {
                change,
                seat: Box::new(seat),
                at: now,
            }),
            reply,
        ))
    }

    fn editor(&self, club: Club, actor: Credential, now: u64) -> Result<()> {
        ensure!(
            actor == club.authority
                || self
                    .members
                    .get(&actor.id)
                    .is_some_and(|m| m.seat.person == actor
                        && m.seat.editor
                        && now <= m.seat.through),
            "club editor required"
        );
        Ok(())
    }

    fn publish(
        &self,
        actor: Credential,
        issue: Box<Issue>,
        key: Key,
        now: u64,
    ) -> Result<(Option<Event>, Reply)> {
        self.editor(issue.policy.club, actor, now)?;
        ensure!(
            actor.id == issue.pin.item.collection.subject && now <= issue.policy.through,
            "wrong publisher or expired issue"
        );
        let reply = Reply::Published(issue.pin.clone());
        if let Some(previous) = self.issues.get(&issue.pin.item) {
            if previous.issue == *issue && previous.key.0 == key.0 {
                return Ok((None, reply));
            }
            ensure!(
                previous.issue.pin.revision < issue.pin.revision && previous.key.0 != key.0,
                "changed issue or reused program key"
            );
        }
        Ok((Some(Event::Issue { issue, key }), reply))
    }

    fn allowed(&self, actor: Credential, link: &Link, now: u64) -> Result<&Publication> {
        let member = self.members.get(&actor.id).context("membership required")?;
        ensure!(
            member.seat.person == actor && member.seat.reader && now <= member.seat.through,
            "active reader required"
        );
        let issue = self.issues.get(&link.item()).context("unavailable issue")?;
        ensure!(
            link.matches(&issue.issue.pin)
                && now <= issue.issue.policy.through
                && (issue.issue.policy.history == History::IncludeEarlier
                    || member.joined <= issue.sequence),
            "unavailable issue"
        );
        Ok(issue)
    }
}

pub struct Desk {
    club: Club,
    stream: Stream<Roster>,
}

impl Desk {
    pub fn at(home: &Path, club: Club) -> Result<Self> {
        let dir = home.join(club.desk.id.to_string()).join("community");
        std::fs::create_dir_all(&dir)?;
        store::install_or_compare(&dir.join("authority"), &serde_json::to_vec(&club)?)?;
        Ok(Self {
            club,
            stream: Stream::new(dir.join("decisions")),
        })
    }

    pub fn handle(
        &self,
        caller: &Caller,
        request: Request,
        resolve: impl Fn(Id) -> Result<Credential>,
        read: impl Fn(&Issue) -> Result<Stored>,
        clock: impl Fn() -> Result<u64>,
    ) -> Result<Reply> {
        let club = self.club;
        ensure!(caller.profile() == profiles::COMMUNITY, "wrong profile");
        let actor = caller.for_service(club.desk, request.pattern())?;
        for current in [actor, club.authority, club.desk] {
            ensure!(resolve(current.id)? == current, "credential changed");
        }
        match request {
            Request::Status(person) => {
                let person = person.unwrap_or(actor.id);
                ensure!(
                    person == actor.id || actor == club.authority,
                    "private roster"
                );
                Ok(self.stream.state()?.status(club, person))
            }
            Request::Set(change) => {
                ensure!(actor == club.authority, "club authority required");
                let seat = Seat::verify(&change, club)?;
                ensure!(
                    resolve(seat.person.id)? == seat.person,
                    "stale member credential"
                );
                self.stream
                    .decide(|state, _| state.set(club, change, seat, clock()?))
            }
            Request::Publish(issue, key) => {
                ensure!(
                    issue.policy.club == club
                        && issue.pin.schema == protocol::community::SCHEMA
                        && issue.pin.item.collection
                            == protocol::resources::Collection::named(
                                actor.id,
                                protocol::community::SHARES
                            ),
                    "wrong publication authority"
                );
                self.stream.state()?.editor(club, actor, clock()?)?;
                let stored = read(&issue)?;
                ensure!(stored.record.issuer == actor, "wrong author");
                issue.verify(&stored, &key)?;
                self.stream
                    .decide(|state, _| state.publish(actor, issue, key, clock()?))
            }
            Request::Inspect(link) => {
                let state = self.stream.state()?;
                let published = state.allowed(actor, &link, clock()?)?;
                Ok(Reply::Issue(Box::new(published.issue.clone())))
            }
            Request::Open(issue) => {
                let target = Link::Revision(issue.pin.clone());
                let state = self.stream.state()?;
                let current = state.allowed(actor, &target, clock()?)?;
                ensure!(current.issue == *issue, "wrong issue");
                let stored = read(&issue)?;
                issue.verify(&stored, &current.key)?;
                // An intervening removal, expiry or program change must win
                // even if the IDS call above was already under way.
                let state = self.stream.state()?;
                let confirmed = state.allowed(actor, &target, clock()?)?;
                ensure!(confirmed.issue == *issue, "issue changed");
                Ok(Reply::Access(Box::new(stored), confirmed.key.clone()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto::{Address, Wallet};
    use protocol::{
        community::{History, Policy, SCHEMA, SHARES},
        resources::{Collection, Exact},
    };

    struct Fixture {
        owner: Wallet,
        club: Club,
        member: Credential,
        state: Roster,
    }
    impl Fixture {
        fn new() -> Result<Self> {
            let owner = Wallet::new()?;
            let club = Club {
                authority: owner.credential(),
                desk: Wallet::new()?.credential(),
                network: Wallet::new()?.credential(),
            };
            Ok(Self {
                owner,
                club,
                member: Wallet::new()?.credential(),
                state: Roster::default(),
            })
        }
        fn change(
            &mut self,
            rev: u64,
            reader: bool,
            editor: bool,
            through: u64,
            at: u64,
        ) -> Result<()> {
            let seat = Seat {
                club: self.club,
                person: self.member,
                reader,
                editor,
                through,
            };
            let change = Box::new(self.owner.sign(seat.record(rev)?)?);
            let (event, _) = self.state.set(self.club, change, seat, at)?;
            if let Some(e) = event {
                self.state.apply(&e);
            }
            Ok(())
        }
        fn issue(&self, history: History, revision: u64) -> Issue {
            Issue {
                pin: Exact {
                    item: Collection::named(self.club.authority.id, SHARES)
                        .item(Address::of(b"playlist")),
                    schema: SCHEMA.into(),
                    revision,
                    digest: Address::of(&revision.to_be_bytes()),
                },
                policy: Policy {
                    club: self.club,
                    provider: self.club.network,
                    assignment: 1,
                    history,
                    through: 100,
                },
            }
        }
        fn publish(&mut self, issue: Issue, key: u8) -> Result<()> {
            let (event, _) =
                self.state
                    .publish(self.club.authority, Box::new(issue), Key([key; 32]), 10)?;
            if let Some(e) = event {
                self.state.apply(&e);
            }
            Ok(())
        }
    }

    #[test]
    fn delayed_set_recovers_only_the_historic_seat() -> Result<()> {
        let f = Fixture::new()?;
        let path = std::env::temp_dir().join(Id::new()?.to_string());
        let reopen = || Stream::<Roster>::new(path.clone());
        let apply = |revision, reader, now| -> Result<_> {
            let seat = Seat {
                club: f.club,
                person: f.member,
                reader,
                editor: false,
                through: if reader { 20 } else { 0 },
            };
            let change = Box::new(f.owner.sign(seat.record(revision)?)?);
            let reply = reopen().decide(|state, _| state.set(f.club, change, seat, now))?;
            let Reply::Status(s) = reply else {
                anyhow::bail!("missing receipt")
            };
            Ok(s.seat.unwrap())
        };
        let old = apply(1, true, 10)?;
        let removal = apply(2, false, 12)?;
        assert_eq!(apply(1, true, 30)?, old);
        assert!(apply(1, false, 30).is_err());
        let state = reopen().state()?;
        assert_eq!(state.sequence, 2);
        assert_eq!(state.members[&f.member.id].change, removal);
        std::fs::remove_dir_all(path)?;
        Ok(())
    }

    #[test]
    fn renewals_preserve_access_but_a_lapse_or_removal_resets_admission() -> Result<()> {
        let mut f = Fixture::new()?;
        f.change(1, true, false, 15, 5)?;
        let first = f.issue(History::SinceJoining, 1);
        f.publish(first.clone(), 1)?;
        let target = Link::Revision(first.pin.clone());
        f.state.allowed(f.member, &target, 15)?;
        assert!(f.state.allowed(f.member, &target, 16).is_err());
        f.change(2, true, false, 20, 15)?;
        f.state.allowed(f.member, &target, 18)?;
        assert!(f.change(2, false, false, 0, 18).is_err());
        f.change(3, false, false, 0, 19)?;
        assert!(f.state.allowed(f.member, &target, 19).is_err());
        f.change(4, true, false, 25, 19)?;
        f.publish(first, 1)?;
        assert!(f.state.allowed(f.member, &target, 19).is_err());
        let next = f.issue(History::SinceJoining, 2);
        assert!(f.publish(next.clone(), 1).is_err());
        f.publish(next.clone(), 2)?;
        let latest = Link::Revision(next.pin);
        f.state.allowed(f.member, &latest, 20)?;
        f.change(5, true, false, 50, 26)?;
        assert!(f.state.allowed(f.member, &latest, 26).is_err());
        let earlier = f.issue(History::IncludeEarlier, 3);
        f.publish(earlier.clone(), 3)?;
        f.change(6, false, false, 0, 27)?;
        f.change(7, true, false, 110, 27)?;
        f.state
            .allowed(f.member, &Link::Revision(earlier.pin.clone()), 27)?;
        assert!(
            f.state
                .allowed(f.member, &Link::Revision(earlier.pin), 101)
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn a_reader_is_not_an_editor_and_a_new_key_cannot_claim_the_old_seat() -> Result<()> {
        let mut f = Fixture::new()?;
        f.change(1, true, false, 30, 1)?;
        let issue = f.issue(History::IncludeEarlier, 1);
        f.publish(issue.clone(), 1)?;
        let target = Link::Revision(issue.pin);
        assert!(f.state.editor(f.club, f.member, 10).is_err());
        let rotated = Wallet::for_id(f.member.id)?.credential();
        assert!(f.state.allowed(rotated, &target, 10).is_err());
        f.change(2, false, true, 30, 12)?;
        assert!(f.state.allowed(f.member, &target, 12).is_err());
        f.state.editor(f.club, f.member, 12)?;
        assert!(f.state.editor(f.club, rotated, 12).is_err());
        assert!(f.state.editor(f.club, f.member, 31).is_err());
        Ok(())
    }
}
