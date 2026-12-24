//! Reader-only bounded paths. Check direct seats before visiting children.
//! One root can consume at most MAX_GROUPS private assignment lookups.
use super::*;
use protocol::group::MAX_GROUPS;
use std::borrow::Borrow;

struct Step {
    group: Id,
    parent: Option<usize>,
    revision: usize,
}

fn eligible<R: Borrow<Roster>>(
    root: Id,
    member: Id,
    mut read: impl FnMut(Id) -> Result<R>,
    mut current: impl FnMut(Id, usize) -> Result<bool>,
) -> Result<bool> {
    let mut queue = Vec::with_capacity(MAX_GROUPS);
    queue.push(Step {
        group: root,
        parent: None,
        revision: 0,
    });
    let mut index = 0;
    while index < queue.len() {
        let position = index;
        index += 1;
        let group = queue[position].group;
        // An inaccessible branch supplies no authority. Other branches can
        // still contain independent evidence for this reader.
        let Ok(snapshot) = read(group) else { continue };
        let roster = snapshot.borrow();
        queue[position].revision = roster.changes.len();
        if roster.contains(&member)? {
            // A removal while consulting a child must not let us compose
            // edges and a new seat that never existed at the same time.
            let mut path = Some(position);
            while let Some(n) = path {
                let step = &queue[n];
                if !current(step.group, step.revision)? {
                    return Ok(false);
                }
                path = step.parent;
            }
            return Ok(true);
        }
        for child in &roster.nested {
            if queue.len() == MAX_GROUPS {
                break;
            }
            if !queue.iter().any(|s| s.group == *child) {
                queue.push(Step {
                    group: *child,
                    parent: Some(position),
                    revision: 0,
                });
            }
        }
    }
    Ok(false)
}

impl Groups {
    pub(super) fn check_assignment(
        &self,
        group: Id,
        resolve: &impl Fn(&Lookup) -> Result<Signed<Resolution>>,
    ) -> Result<()> {
        let lookup = Lookup::new(group, Some(group::collection(group).collection))?;
        placement(
            &lookup,
            &resolve(&lookup)?,
            self.network,
            self.provider,
            group,
        )?;
        Ok(())
    }

    /// Called by this operator only for an explicitly nested local reader
    /// audience. The ordinary group profile never invokes this traversal.
    pub fn channel_reader(
        &self,
        root: Id,
        member: Id,
        resolve: impl Fn(&Lookup) -> Result<Signed<Resolution>>,
    ) -> Result<bool> {
        let permission = Permission::Query("CheckMember".into());
        let local = |id: Id| Stream::<Roster>::new(self.root.join(id.to_string())).state();
        eligible(
            root,
            member,
            |id| {
                self.check_assignment(id, &resolve)?;
                let roster = local(id)?;
                roster.check_scope(self.network, self.provider, id)?;
                roster.authorize(id, self.provider.id, &permission)?;
                Ok(roster)
            },
            |id, revision| Ok(local(id)?.changes.len() == revision),
        )
    }
}

#[cfg(test)]
mod tests;
