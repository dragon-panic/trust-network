//! A group's own journal orders signed admissions, removals and delegation.
//! Circuit admission authenticates the actor. Only the group can sign a change.
mod nested;
use anyhow::{Context, Result, ensure};
use crypto::{Credential, Id, Signed};
use protocol::{
    authorization::Permission,
    group::{self, Action, Change, MAX_MEMBERS, MAX_PAGE, Reply, Request},
    resolution::{Lookup, Resolution},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
use store::{Aggregate, Stream};

/// Keep the group's recognized signing credential at admission for replay
/// after a key change. The private IRS answer stays out of subscriptions.
#[derive(Serialize, Deserialize)]
struct Accepted {
    lookup: Lookup,
    resolution: Signed<Resolution>,
    change: Signed<Change>,
}

#[derive(Serialize, Deserialize)]
struct Visit {
    member: Id,
    serial: u64,
    through: Option<u64>,
}

#[derive(Default, Serialize, Deserialize)]
struct Roster {
    members: BTreeSet<Id>,
    #[serde(default)]
    nested: BTreeSet<Id>,
    #[serde(with = "store::pairs")]
    visits: BTreeMap<Id, Visit>,
    #[serde(with = "store::pairs")]
    access: BTreeMap<Id, Vec<Permission>>,
    changes: Vec<Signed<Change>>,
}

impl Roster {
    fn visitors(&self) -> Result<impl Iterator<Item = Id> + '_> {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_secs();
        Ok(self.visits.values().filter_map(move |v| {
            v.through
                .is_some_and(|until| now <= until)
                .then_some(v.member)
        }))
    }

    fn contains(&self, member: &Id) -> Result<bool> {
        Ok(self.members.contains(member)
            || (!self.visits.is_empty() && self.visitors()?.any(|id| id == *member)))
    }

    fn roster(&self) -> Result<Vec<Id>> {
        let mut members = self.members.clone();
        members.extend(self.visitors()?);
        Ok(members.into_iter().collect())
    }

    fn check_scope(&self, network: Credential, provider: Credential, group: Id) -> Result<()> {
        if let Some(first) = self.changes.first() {
            let b = &first.body;
            ensure!(
                (b.network, b.provider, b.group) == (network, provider, group),
                "wrong roster authority"
            );
        }
        Ok(())
    }

    fn authorize(&self, group: Id, actor: Id, permission: &Permission) -> Result<()> {
        ensure!(
            group == actor
                || self
                    .access
                    .get(&actor)
                    .is_some_and(|p| p.contains(permission)),
            "group permission denied"
        );
        Ok(())
    }

    /// Retrying a signed revision is safe only for a still-authorized actor.
    fn retry(&self, change: &Signed<Change>) -> Result<bool> {
        let b = &change.body;
        self.check_scope(b.network, b.provider, b.group)?;
        self.authorize(b.group, b.actor, &b.permission())?;
        let position = usize::try_from(
            b.revision
                .checked_sub(1)
                .context("invalid group revision")?,
        )?;
        if let Some(saved) = self.changes.get(position) {
            ensure!(saved == change, "group revision conflict");
            return Ok(true);
        }
        Ok(false)
    }
}

impl Aggregate for Roster {
    type Event = Accepted;
    const PROJECT: bool = true;

    fn encode(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec(self)?)
    }

    fn restore(bytes: &[u8]) -> Result<Self> {
        Ok(serde_json::from_slice(bytes)?)
    }

    fn validate_event(&self, event: &Accepted) -> Result<()> {
        let b = &event.change.body;
        self.check_scope(b.network, b.provider, b.group)?;
        self.authorize(b.group, b.actor, &b.permission())?;
        ensure!(
            b.revision == self.changes.len() as u64 + 1,
            "group revision conflict"
        );
        let key = placement(
            &event.lookup,
            &event.resolution,
            b.network,
            b.provider,
            b.group,
        )?;
        event.change.verify(key)?;
        match &b.action {
            Action::Admit(member) => ensure!(
                self.members.len() + self.visits.len() < MAX_MEMBERS
                    && !self.members.contains(member),
                "already admitted or group full"
            ),
            Action::Remove(member) => ensure!(self.members.contains(member), "not a group member"),
            Action::Nest { group, enabled } => ensure!(
                b.actor == b.group
                    && *group != b.group
                    && self.nested.contains(group) != *enabled
                    && (!enabled || self.nested.len() < group::MAX_GROUPS),
                "invalid nested group change"
            ),
            Action::Visit {
                member,
                slot,
                serial,
                ..
            } => {
                ensure!(
                    b.actor == b.group && *serial > 0,
                    "group authority and visit serial required"
                );
                if let Some(old) = self.visits.get(slot) {
                    ensure!(
                        old.member == *member && old.serial < *serial && old.through.is_some(),
                        "stale or closed visit"
                    );
                } else {
                    // A closure can arrive before the first admission. Record
                    // the terminal serial so a delayed admission stays stale.
                    ensure!(
                        self.members.len() + self.visits.len() < MAX_MEMBERS,
                        "group full"
                    );
                }
            }
            Action::SetAccess { actor, rights } => {
                ensure!(
                    b.actor == b.group && *actor != b.group,
                    "group authority required"
                );
                ensure!(
                    rights
                        .iter()
                        .enumerate()
                        .all(|(i, right)| group::delegable(right) && !rights[..i].contains(right)),
                    "invalid group rights"
                );
                ensure!(
                    rights.is_empty()
                        || self.access.contains_key(actor)
                        || self.access.len() < MAX_MEMBERS,
                    "group access list full"
                );
            }
        }
        Ok(())
    }

    fn apply(&mut self, event: &Accepted) {
        match &event.change.body.action {
            Action::Admit(member) => {
                self.members.insert(*member);
            }
            Action::Remove(member) => {
                self.members.remove(member);
            }
            Action::Nest { group, enabled } => {
                if *enabled {
                    self.nested.insert(*group);
                } else {
                    self.nested.remove(group);
                }
            }
            Action::Visit {
                member,
                slot,
                serial,
                through,
            } => {
                self.visits.insert(
                    *slot,
                    Visit {
                        member: *member,
                        serial: *serial,
                        through: *through,
                    },
                );
            }
            Action::SetAccess { actor, rights } => {
                if rights.is_empty() {
                    self.access.remove(actor);
                } else {
                    self.access.insert(*actor, rights.clone());
                }
            }
        }
        self.changes.push(event.change.clone());
    }
}

fn placement(
    lookup: &Lookup,
    resolution: &Signed<Resolution>,
    network: Credential,
    provider: Credential,
    group: Id,
) -> Result<Credential> {
    lookup.verify(resolution, network)?;
    let assignment = resolution
        .body
        .assignment
        .as_ref()
        .context("missing group assignment")?;
    ensure!(
        lookup.subject == group
            && assignment.collection == group::collection(group).collection
            && assignment.locator.ids == provider
            && assignment.revision == 1,
        "wrong or moved group assignment"
    );
    Ok(resolution.body.credential)
}

pub struct Groups {
    root: PathBuf,
    network: Credential,
    provider: Credential,
}

impl Groups {
    pub fn new(root: &Path, network: Credential, provider: Credential) -> Self {
        Self {
            root: root
                .join(provider.id.to_string())
                .join("groups")
                .join(network.storage_key().to_string()),
            network,
            provider,
        }
    }

    /// The host checks the circuit ceiling for every group before dispatch.
    /// Each group's eligibility answer uses a fresh, independent snapshot.
    pub fn handle(
        &self,
        actor: Credential,
        request: Request,
        resolve: impl Fn(&Lookup) -> Result<Signed<Resolution>>,
    ) -> Result<Reply> {
        let groups = request.groups()?;
        let permission = request.permission();
        let mut answers = Vec::with_capacity(groups.len());
        for group in groups {
            let lookup = Lookup::new(group, Some(group::collection(group).collection))?;
            let resolution = resolve(&lookup)?;
            let key = placement(&lookup, &resolution, self.network, self.provider, group)?;
            ensure!(actor.id != group || actor == key, "stale group credential");
            let stream = Stream::<Roster>::new(self.root.join(group.to_string()));
            if let Request::Apply(change) = request {
                let b = &change.body;
                ensure!(
                    b.network == self.network && b.provider == self.provider && b.actor == actor.id,
                    "wrong group change authority"
                );
                change.verify(key)?;
                let reply = Reply::Applied(change.reference()?);
                // A removal must remain possible after the subject leaves.
                let target = match &b.action {
                    Action::Admit(member)
                    | Action::Visit {
                        member,
                        through: Some(_),
                        ..
                    } => Some(*member),
                    Action::SetAccess { actor, rights } if !rights.is_empty() => Some(*actor),
                    Action::Nest {
                        group,
                        enabled: true,
                    } => Some(*group),
                    _ => None,
                };
                if let Some(target) = target {
                    // Resolve only for a new admission or delegation. A lost
                    // reply can be recovered after the recipient has left.
                    if stream.state()?.retry(&change)? {
                        return Ok(reply);
                    }
                    if matches!(b.action, Action::Nest { .. }) {
                        self.check_assignment(target, &resolve)?;
                    } else {
                        let check = Lookup::new(target, None)?;
                        check.verify(&resolve(&check)?, self.network)?;
                    }
                }
                let event = Accepted {
                    lookup,
                    resolution,
                    change: *change,
                };
                return stream.decide(|state, _| {
                    let retry = state.retry(&event.change)?;
                    Ok(((!retry).then_some(event), reply))
                });
            }
            let roster = stream.state()?;
            roster.check_scope(self.network, self.provider, group)?;
            match &request {
                Request::Check { member, .. } | Request::CheckGroups { member, .. } => {
                    if *member != actor.id {
                        roster.authorize(group, actor.id, &permission)?;
                    }
                    answers.push(roster.contains(member)?);
                }
                Request::Roster { .. } => {
                    roster.authorize(group, actor.id, &permission)?;
                    return Ok(Reply::Roster {
                        revision: roster.changes.len() as u64,
                        members: roster.roster()?,
                    });
                }
                Request::Changes { after, .. } => {
                    roster.authorize(group, actor.id, &permission)?;
                    let after = usize::try_from(*after)?;
                    ensure!(after <= roster.changes.len(), "group cursor beyond head");
                    return Ok(Reply::Changes(
                        roster
                            .changes
                            .into_iter()
                            .skip(after)
                            .take(MAX_PAGE)
                            .collect(),
                    ));
                }
                Request::Apply(_) => unreachable!(),
            }
        }
        Ok(Reply::Eligible(answers))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto::Wallet;
    use protocol::resolution::{Assignment, Locator};

    struct Trial {
        root: PathBuf,
        network: Wallet,
        provider: Credential,
        group: Wallet,
        mira: Credential,
        jo: Credential,
    }

    impl Trial {
        fn new() -> Result<Self> {
            Ok(Self {
                root: std::env::temp_dir().join(format!("groups-{}", Id::new()?)),
                network: Wallet::new()?,
                provider: Wallet::new()?.credential(),
                group: Wallet::new()?,
                mira: Wallet::new()?.credential(),
                jo: Wallet::new()?.credential(),
            })
        }

        fn open(&self) -> Groups {
            Groups::new(&self.root, self.network.credential(), self.provider)
        }

        fn answer(&self, lookup: &Lookup) -> Result<Signed<Resolution>> {
            let credential = [self.group.credential(), self.mira, self.jo, self.provider]
                .into_iter()
                .find(|key| key.id == lookup.subject)
                .context("unknown participant")?;
            self.network.sign(Resolution {
                request: lookup.reference()?,
                credential,
                credential_revision: 1,
                assignment: lookup.collection.map(|collection| Assignment {
                    collection,
                    revision: 1,
                    locator: Locator {
                        ids: self.provider,
                        access_point: "local".into(),
                    },
                }),
                service_revision: 0,
                services: vec![],
            })
        }

        fn call(&self, actor: Credential, request: Request) -> Result<Reply> {
            self.open().handle(actor, request, |q| self.answer(q))
        }

        fn change(&self, actor: Credential, revision: u64, action: Action) -> Result<Request> {
            Ok(Request::Apply(Box::new(self.group.sign(Change {
                network: self.network.credential(),
                provider: self.provider,
                group: self.group.id(),
                actor: actor.id,
                revision,
                action,
            })?)))
        }

        fn rights(&self, revision: u64, actor: Id, rights: Vec<Permission>) -> Result<Reply> {
            let signer = self.group.credential();
            self.call(
                signer,
                self.change(signer, revision, Action::SetAccess { actor, rights })?,
            )
        }
    }

    impl Drop for Trial {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn prior_visit_closure_blocks_a_delayed_admission() -> Result<()> {
        let t = Trial::new()?;
        let group = t.group.credential();
        let slot = Id::new()?;
        let visit = |serial, through| Action::Visit {
            member: t.jo.id,
            slot,
            serial,
            through,
        };
        let close = t.change(group, 1, visit(2, None))?;
        let first = t.call(group, close.clone())?;
        assert_eq!(first, t.call(group, close)?);
        for serial in [1, 3] {
            assert!(
                t.call(group, t.change(group, 2, visit(serial, Some(u64::MAX)))?)
                    .is_err()
            );
        }
        assert_eq!(
            t.call(
                t.jo,
                Request::Check {
                    group: group.id,
                    member: t.jo.id
                }
            )?,
            Reply::Eligible(vec![false])
        );
        Ok(())
    }

    #[test]
    fn nested_reader_checks_both_assignments_permissions_and_revisions() -> Result<()> {
        let mut t = Trial::new()?;
        let child = Wallet::new()?;
        t.mira = child.credential();
        let root = t.group.id();
        let member = t.jo.id;
        let edge = |enabled| Action::Nest {
            group: child.id(),
            enabled,
        };
        let add = t.change(t.group.credential(), 2, edge(true))?;
        let remove = t.change(t.group.credential(), 3, edge(false))?;
        let right = Request::Check {
            group: root,
            member,
        }
        .permission();
        t.rights(1, t.provider.id, vec![right.clone()])?;
        let foreign = Wallet::for_id(t.network.id())?;
        let wrong = |q: &Lookup| {
            let answer = t.answer(q)?;
            if q.subject == child.id() {
                foreign.sign(answer.body)
            } else {
                Ok(answer)
            }
        };
        assert!(
            t.open()
                .handle(t.group.credential(), add.clone(), wrong)
                .is_err()
        );
        t.call(t.group.credential(), add.clone())?;
        let update = |revision, action| {
            t.call(
                child.credential(),
                Request::Apply(Box::new(child.sign(Change {
                    network: t.network.credential(),
                    provider: t.provider,
                    group: child.id(),
                    actor: child.id(),
                    revision,
                    action,
                })?)),
            )
        };
        update(1, Action::Admit(member))?;
        let allowed = || t.open().channel_reader(root, member, |q| t.answer(q));
        assert!(!allowed()?);
        update(
            2,
            Action::SetAccess {
                actor: t.provider.id,
                rights: vec![right],
            },
        )?;
        assert!(allowed()?);
        assert!(!t.open().channel_reader(root, member, wrong)?);
        assert_eq!(
            t.call(
                t.jo,
                Request::Check {
                    group: root,
                    member
                }
            )?,
            Reply::Eligible(vec![false])
        );
        let raced = t.open().channel_reader(root, member, |q| {
            if q.subject == child.id() {
                t.call(t.group.credential(), remove.clone())?;
            }
            t.answer(q)
        })?;
        assert!(!raced);
        t.call(t.group.credential(), add)?;
        assert!(!allowed()?);
        Ok(())
    }

    #[test]
    fn exact_retries_do_not_restore_membership_or_administration() -> Result<()> {
        let t = Trial::new()?;
        let group = t.group.id();
        let admin = vec![
            Permission::Command("Admit".into()),
            Permission::Command("Remove".into()),
        ];
        let granted = t.rights(1, t.mira.id, admin.clone())?;
        let admit = t.change(t.mira, 2, Action::Admit(t.jo.id))?;
        assert!(t.call(t.jo, admit.clone()).is_err());
        let first = t.call(t.mira, admit.clone())?;
        assert!(
            t.call(t.mira, t.change(t.mira, 2, Action::Remove(t.jo.id))?)
                .is_err()
        );
        assert!(
            t.call(t.mira, t.change(t.mira, 4, Action::Remove(t.jo.id))?)
                .is_err()
        );
        let check = Request::Check {
            group,
            member: t.jo.id,
        };
        assert_eq!(t.call(t.jo, check.clone())?, Reply::Eligible(vec![true]));
        assert!(t.call(t.mira, check.clone()).is_err());
        assert!(t.call(t.jo, Request::Roster { group }).is_err());
        assert!(t.call(t.jo, Request::Changes { group, after: 0 }).is_err());
        t.call(t.mira, t.change(t.mira, 3, Action::Remove(t.jo.id))?)?;
        assert_eq!(first, t.call(t.mira, admit.clone())?);
        assert_eq!(t.call(t.jo, check.clone())?, Reply::Eligible(vec![false]));
        t.rights(4, t.mira.id, vec![])?;
        t.rights(5, t.jo.id, admin.clone())?;
        assert_eq!(granted, t.rights(1, t.mira.id, admin)?);
        assert!(t.call(t.mira, admit).is_err());
        assert!(
            t.call(t.mira, t.change(t.mira, 6, Action::Admit(t.jo.id))?)
                .is_err()
        );
        t.call(t.jo, t.change(t.jo, 6, Action::Admit(t.mira.id))?)?;
        assert_eq!(
            t.call(t.group.credential(), Request::Roster { group })?,
            Reply::Roster {
                revision: 6,
                members: vec![t.mira.id]
            }
        );
        assert_eq!(t.call(t.jo, check)?, Reply::Eligible(vec![false]));
        Ok(())
    }

    #[test]
    fn eligibility_roster_and_changes_are_separate_permissions() -> Result<()> {
        let t = Trial::new()?;
        let group = t.group.id();
        let member = t.jo.id;
        let signer = t.group.credential();
        let check = Request::Check { group, member };
        let batch = Request::CheckGroups {
            groups: vec![group],
            member,
        };
        let roster = Request::Roster { group };
        let changes = Request::Changes { group, after: 1 };
        t.call(signer, t.change(signer, 1, Action::Admit(member))?)?;
        t.rights(2, t.mira.id, vec![check.permission()])?;
        assert_eq!(t.call(t.mira, check.clone())?, Reply::Eligible(vec![true]));
        assert!(t.call(t.mira, batch.clone()).is_err());
        assert!(t.call(t.mira, roster.clone()).is_err());
        t.rights(3, t.mira.id, vec![batch.permission(), roster.permission()])?;
        assert_eq!(t.call(t.mira, batch)?, Reply::Eligible(vec![true]));
        assert_eq!(
            t.call(t.mira, roster.clone())?,
            Reply::Roster {
                revision: 3,
                members: vec![member]
            }
        );
        assert!(t.call(t.mira, changes.clone()).is_err());
        t.rights(4, t.mira.id, vec![changes.permission()])?;
        assert!(t.call(t.mira, roster).is_err());
        let Reply::Changes(page) = t.call(t.mira, changes)? else {
            unreachable!()
        };
        assert_eq!(page.len(), 3);
        for (n, change) in page.iter().enumerate() {
            change.verify(signer)?;
            assert_eq!(change.body.revision, n as u64 + 2);
        }
        assert!(
            t.call(t.mira, Request::Changes { group, after: 5 })
                .is_err()
        );
        assert!(
            t.rights(5, t.mira.id, vec![check.permission(), check.permission()])
                .is_err()
        );
        assert!(
            t.rights(5, t.mira.id, vec![Permission::Command("SetAccess".into())])
                .is_err()
        );
        assert!(t.rights(5, Id::new()?, vec![check.permission()]).is_err());
        Ok(())
    }

    #[test]
    fn a_new_admission_rechecks_delegation_after_recognizing_the_member() -> Result<()> {
        let t = Trial::new()?;
        let admit = t.change(t.mira, 3, Action::Admit(t.jo.id))?;
        t.rights(1, t.mira.id, vec![admit.permission()])?;
        let attempt = t.open().handle(t.mira, admit, |q| {
            if q.subject == t.jo.id {
                t.rights(2, t.mira.id, vec![])?;
            }
            t.answer(q)
        });
        assert!(
            attempt
                .unwrap_err()
                .to_string()
                .contains("permission denied")
        );
        assert_eq!(
            t.call(
                t.group.credential(),
                Request::Roster {
                    group: t.group.id()
                }
            )?,
            Reply::Roster {
                revision: 2,
                members: vec![]
            }
        );
        Ok(())
    }

    #[test]
    fn old_signatures_are_historical_and_another_network_gets_its_own_roster() -> Result<()> {
        let mut t = Trial::new()?;
        let signer = t.group.credential();
        let admit = t.change(signer, 1, Action::Admit(t.jo.id))?;
        let check = Request::Check {
            group: signer.id,
            member: t.jo.id,
        };
        let old = t.change(signer, 2, Action::Remove(t.jo.id))?;
        assert!(
            t.call(signer, t.change(signer, 1, Action::Admit(Id::new()?))?)
                .is_err()
        );
        assert!(
            t.open()
                .handle(signer, admit.clone(), |q| {
                    let mut resolution = t.answer(q)?.body;
                    resolution.assignment.as_mut().unwrap().revision = 2;
                    t.network.sign(resolution)
                })
                .is_err()
        );
        t.call(signer, admit.clone())?;
        t.group = Wallet::for_id(signer.id)?;
        assert!(t.call(t.group.credential(), old).is_err());
        assert_eq!(t.call(t.jo, check.clone())?, Reply::Eligible(vec![true]));
        t.network = Wallet::for_id(t.network.id())?;
        assert_eq!(t.call(t.jo, check)?, Reply::Eligible(vec![false]));
        let Request::Apply(change) = admit else {
            unreachable!()
        };
        let wrong = t.group.sign(change.body)?;
        assert!(
            t.call(t.group.credential(), Request::Apply(Box::new(wrong)))
                .is_err()
        );
        Ok(())
    }
}
