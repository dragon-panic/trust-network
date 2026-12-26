//! One local read, optionally passed to one named helper. Only the trusted
//! host owns these objects. The task receives a [Reference] on its own port.
//! A plan never grants a service right or carries a signing credential.
use super::{Destination, ReadSession, Reference, Request, Selection};
use crate::{
    Authority,
    activity::{self, Operation, Rule, Scope, Trace},
};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Id, Signed, Signer, Statement};
use protocol::resources::{Item, Stored};
use std::sync::{Arc, Weak};

/// Taken from the host's authenticated port, never from the task message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caller {
    pub release: Address,
    pub instance: Id,
}

/// Preview for one read of any one listed item. The only downstream calls
/// are ResolveCollection on the pinned network and Read at the pinned IDS.
/// Expiry is inclusive Unix seconds on the host. Every parent must stay live.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub initiator: Caller,
    pub recipient: Caller,
    pub onward: Option<Caller>,
    pub actor: Credential,
    pub network: Credential,
    pub provider: Credential,
    pub items: Vec<Item>,
    pub destination: Destination,
    pub through: u64,
}

impl Plan {
    fn valid(&self) -> bool {
        self.items.first().is_some_and(|first| {
            self.items.iter().enumerate().all(|(i, item)| {
                item.collection == first.collection && !self.items[..i].contains(item)
            })
        })
    }

    fn narrows(&self, parent: &Self) -> bool {
        parent.onward == Some(self.recipient)
            && self.onward.is_none()
            && self.initiator == parent.initiator
            && self.actor == parent.actor
            && self.network == parent.network
            && self.provider == parent.provider
            && self.destination == parent.destination
            && self.through <= parent.through
            && self.items.iter().all(|item| parent.items.contains(item))
    }

    /// Ask the host to check the live declaration, context and participant
    /// approval. Keep the returned control in the initiating session.
    pub fn approve(
        self,
        trace: &Trace,
        approve: impl FnOnce(&Self) -> bool,
    ) -> Result<(Control, Job)> {
        Job {
            links: Vec::new(),
            trace: trace.clone(),
        }
        .add(self, approve)
    }
}

/// Drop or consume this control on block, context loss or parent exit.
/// Work that should survive must start with its own independent approval.
pub struct Control {
    live: Arc<()>,
    trace: Trace,
}

impl Control {
    pub fn withdraw(self) {
        drop(self.live);
        self.trace.authority(
            Operation::StartJob,
            Scope::Session,
            activity::Authority::Withdrawn,
        );
    }
}

struct Link {
    plan: Plan,
    live: Weak<()>,
}

/// Host-owned queued work. Passing or preparing consumes the job, including
/// on failure. Queuing does not snapshot a positive policy decision.
pub struct Job {
    links: Vec<Link>,
    trace: Trace,
}

// Confirmation may outlive a parent. Check the returned introduction and
// the live chain before letting the transport send it on this job's route.
struct BoundSigner<'a, S> {
    job: &'a Job,
    actor: &'a S,
}

impl<S: Signer> Signer for BoundSigner<'_, S> {
    fn credential(&self) -> Credential {
        self.actor.credential()
    }

    fn sign<T: Statement>(&self, body: T) -> Result<Signed<T>> {
        ensure!(self.job.active(types::now()?), "delegation ended");
        let expected = serde_json::to_vec(&body)?;
        let signed = self.actor.sign(body)?;
        signed.verify(self.job.plan().actor)?;
        ensure!(
            serde_json::to_vec(&signed.body)? == expected,
            "changed introduction"
        );
        ensure!(self.job.active(types::now()?), "delegation ended");
        Ok(signed)
    }
}

impl Job {
    fn active(&self, now: u64) -> bool {
        if self.links.iter().any(|link| now > link.plan.through) {
            self.trace.authority(
                Operation::StartJob,
                Scope::Session,
                activity::Authority::Expired,
            );
            return false;
        }
        self.links.iter().all(|link| link.live.upgrade().is_some())
    }

    fn add(mut self, plan: Plan, approve: impl FnOnce(&Plan) -> bool) -> Result<(Control, Self)> {
        let live = || types::now().is_ok_and(|now| now <= plan.through && self.active(now));
        let allowed = plan.valid() && live() && approve(&plan) && live();
        self.trace.permission(
            Operation::StartJob,
            Scope::Session,
            Rule::HostPolicy,
            allowed,
        );
        ensure!(allowed, "delegation denied");
        let control = Control {
            live: Arc::new(()),
            trace: self.trace.clone(),
        };
        self.links.push(Link {
            plan,
            live: Arc::downgrade(&control.live),
        });
        Ok((control, self))
    }

    fn plan(&self) -> &Plan {
        &self.links.last().expect("approved job").plan
    }

    /// Only the named recipient can pass this job. Review the narrower
    /// request before setting up any signing task or downstream channel.
    pub fn pass(
        self,
        caller: Caller,
        child: Plan,
        approve: impl FnOnce(&Plan) -> bool,
    ) -> Result<(Control, Self)> {
        ensure!(
            caller == self.plan().recipient && child.narrows(self.plan()),
            "outside delegated work"
        );
        self.add(child, approve)
    }

    fn allows(
        &self,
        request: Request<'_>,
        check: &mut impl FnMut(&Plan, Request<'_>) -> bool,
    ) -> bool {
        let live = || types::now().is_ok_and(|now| self.active(now));
        live()
            && self
                .links
                .iter()
                .all(|link| check(&link.plan, request.clone()))
            && live()
    }

    /// Check every link's current declaration and policy before each
    /// disclosure. The caller must be the host's current port binding.
    pub fn prepare(
        self,
        caller: Caller,
        item: Item,
        network: &Authority,
        actor: &impl Signer,
        mut check: impl FnMut(&Plan, Request<'_>) -> bool,
    ) -> Result<Prepared> {
        let plan = self.plan();
        ensure!(
            caller == plan.recipient && plan.items.contains(&item),
            "wrong job binding"
        );
        let selection = Selection {
            release: plan.initiator.release,
            actor: plan.actor,
            network: plan.network,
            provider: Some(plan.provider),
            item,
            destination: plan.destination,
        };
        let session = ReadSession::prepare(
            &network.observed(&self.trace.delegated_read(plan)),
            &BoundSigner { job: &self, actor },
            selection,
            |request| self.allows(request, &mut check),
        )?;
        Ok(Prepared { job: self, session })
    }
}

/// The route stays private, so using it cannot skip a parent check.
pub struct Prepared {
    job: Job,
    session: ReadSession,
}

impl Prepared {
    pub fn reference(&self) -> Reference {
        self.session.reference()
    }

    pub fn stop(&mut self) {
        self.session.stop();
    }

    /// Return only to the bound port. Check each live parent again after
    /// the provider reply, including any independent agent liveness checks.
    pub fn read(
        &mut self,
        caller: Caller,
        reference: Reference,
        schema: Option<&str>,
        mut check: impl FnMut(&Plan, Request<'_>) -> bool,
    ) -> Result<Stored> {
        let job = &self.job;
        self.session
            .read(reference, self.session.selection, schema, |request| {
                caller == job.plan().recipient && job.allows(request, &mut check)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::{Capture, Detail, Source};
    use crypto::Wallet;
    use protocol::resources::Collection;

    fn caller(name: &[u8]) -> Result<Caller> {
        Ok(Caller {
            release: Address::of(name),
            instance: Id::new()?,
        })
    }

    fn plan() -> Result<Plan> {
        let actor = Wallet::new()?.credential();
        let notes = Collection::named(actor.id, "notes");
        Ok(Plan {
            initiator: caller(b"editor")?,
            recipient: caller(b"scheduler")?,
            onward: None,
            network: Wallet::new()?.credential(),
            actor,
            provider: Wallet::new()?.credential(),
            destination: Destination::Task,
            items: vec![
                notes.item(Address::of(b"Friday")),
                notes.item(Address::of(b"Saturday")),
            ],
            through: types::now()? + 600,
        })
    }

    #[test]
    fn only_the_named_child_can_take_a_subset() -> Result<()> {
        let trace = Trace::default();
        let mut parent = plan()?;
        let child = Plan {
            recipient: caller(b"viewer")?,
            items: vec![parent.items[0]],
            through: parent.through - 1,
            ..parent.clone()
        };
        let pass = |parent: &Plan, from, request: &Plan| {
            let (control, job) = parent.clone().approve(&trace, |_| true)?;
            let (child_control, job) = job.pass(from, request.clone(), |_| true)?;
            Ok::<_, anyhow::Error>((control, child_control, job))
        };
        assert!(pass(&parent, parent.recipient, &child).is_err());
        parent.onward = Some(child.recipient);
        let wrong = Caller {
            instance: Id::new()?,
            ..parent.recipient
        };
        assert!(pass(&parent, wrong, &child).is_err());
        for request in [
            Plan {
                through: parent.through + 1,
                ..child.clone()
            },
            Plan {
                onward: Some(wrong),
                ..child.clone()
            },
            Plan {
                actor: Wallet::new()?.credential(),
                ..child.clone()
            },
            Plan {
                initiator: wrong,
                ..child.clone()
            },
            Plan {
                recipient: wrong,
                ..child.clone()
            },
            Plan {
                provider: Wallet::new()?.credential(),
                ..child.clone()
            },
            Plan {
                network: Wallet::new()?.credential(),
                ..child.clone()
            },
            Plan {
                items: vec![parent.items[0].collection.item(Address::of(b"Sunday"))],
                ..child.clone()
            },
            Plan {
                destination: Destination::View,
                ..child.clone()
            },
        ] {
            assert!(pass(&parent, parent.recipient, &request).is_err());
        }
        let (root, _child, job) = pass(&parent, parent.recipient, &child)?;
        assert!(job.active(child.through));
        assert!(!job.active(child.through + 1));
        drop(root);
        assert!(!job.active(child.through));
        let (root, child_control, job) = pass(&parent, parent.recipient, &child)?;
        child_control.withdraw();
        assert!(!job.active(child.through));
        drop(root);
        let (root, job) = parent.clone().approve(&trace, |_| true)?;
        assert!(
            job.pass(parent.recipient, child, |_| {
                root.withdraw();
                true
            })
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn confirmation_cannot_substitute_the_signing_key_or_outlive_the_parent() -> Result<()> {
        use protocol::authorization::Revoke;
        use std::cell::RefCell;

        struct Intermediary {
            reported: Credential,
            actual: Wallet,
            cancel: RefCell<Option<Control>>,
        }
        impl Signer for Intermediary {
            fn credential(&self) -> Credential {
                self.reported
            }
            fn sign<T: Statement>(&self, body: T) -> Result<Signed<T>> {
                if let Some(control) = self.cancel.take() {
                    control.withdraw();
                }
                self.actual.sign(body)
            }
        }
        let actor = Wallet::new()?;
        let plan = Plan {
            actor: actor.credential(),
            ..plan()?
        };
        let (control, job) = plan.clone().approve(&Trace::default(), |_| true)?;
        let mut peer = Intermediary {
            reported: plan.actor,
            actual: Wallet::for_id(plan.actor.id)?,
            cancel: RefCell::new(None),
        };
        let sign = |actor: &Intermediary| {
            BoundSigner { job: &job, actor }.sign(Revoke {
                grant: Address::of(b"test statement"),
            })
        };
        assert!(sign(&peer).is_err());
        peer.actual = actor;
        sign(&peer)?;
        peer.cancel.replace(Some(control));
        assert!(sign(&peer).is_err());
        Ok(())
    }

    #[test]
    fn stale_queued_work_and_an_owners_substitute_key_stop_before_contact() -> Result<()> {
        let actor = Wallet::new()?;
        let plan = Plan {
            actor: actor.credential(),
            ..plan()?
        };
        let capture = Capture::new(Source::SdkTrial, 64);
        let trace = capture.action_for_release(
            None,
            Some(plan.initiator.release),
            Operation::StartJob,
            Some(plan.network.id),
            Some(actor.id()),
        );
        let network = Authority::local(plan.network, "/unused/endpoint".as_ref())?;
        let expired = Plan {
            through: types::now()? - 1,
            ..plan.clone()
        };
        assert!(expired.approve(&trace, |_| panic!("expired")).is_err());
        assert!(plan.clone().approve(&trace, |_| false).is_err());
        let start = || plan.clone().approve(&trace, |preview| *preview == plan);
        let (control, job) = start()?;
        control.withdraw();
        assert!(
            job.prepare(
                plan.recipient,
                plan.items[0],
                &network,
                &actor,
                |_, _| panic!("stopped")
            )
            .is_err()
        );
        let (_control, job) = start()?;
        let other = Wallet::for_id(actor.id())?;
        assert!(
            job.prepare(
                plan.recipient,
                plan.items[0],
                &network,
                &other,
                |_, _| panic!("wrong signer")
            )
            .is_err()
        );
        let (_control, job) = start()?;
        assert!(
            job.prepare(
                plan.initiator,
                plan.items[0],
                &network,
                &actor,
                |_, _| panic!("wrong instance")
            )
            .is_err()
        );
        let (_control, job) = start()?;
        assert!(
            job.prepare(
                plan.recipient,
                plan.items[0],
                &network,
                &actor,
                |_, r| !matches!(r, Request::Open { .. })
            )
            .is_err()
        );
        assert!(
            capture
                .snapshot()
                .events
                .iter()
                .all(|e| !matches!(e.detail, Detail::Attempted))
        );
        Ok(())
    }
}
