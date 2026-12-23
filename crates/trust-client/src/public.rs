//! Reading a released edition is a separate operation from reading the current
//! IDS item. The network pin always comes from the caller's attachment.
use crate::activity::{
    Category, Claim, Direction, Evidence as Basis, Operation, Recipient, Scope as ObservedScope,
};
use crate::{Authority, Decision, Reply, resources::data::Edition};
use anyhow::{Context, Result, ensure};
use crypto::{Credential, Id, Signed, Signer};
pub use protocol::public::*;
use protocol::{
    Pattern, profiles,
    resolution::{Assignment, Lookup},
    resources::{self, Collection, Link},
};

#[derive(Debug)]
pub struct Cooling(pub Signed<Busy>);
impl std::fmt::Display for Cooling {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "public authority {} busy through {}",
            self.0.issuer.id, self.0.body.retry
        )
    }
}
impl std::error::Error for Cooling {}

impl Authority {
    pub fn disclose_placement(
        &self,
        owner: &impl Signer,
        assignment: Assignment,
    ) -> Result<Signed<Recognition>> {
        let attempt = self.trace.attempt(
            Operation::DisclosePlacement,
            Recipient::Irs(self.issuer.id),
            ObservedScope::Collection(assignment.collection),
        );
        crate::checked(&attempt, || {
            let stream = self.open()?;
            let mut channel = stream.channel(self.issuer.id, owner, self.issuer, profiles::IRS)?;
            let collection = Collection {
                subject: owner.id(),
                collection: assignment.collection,
            };
            let challenge = Id::new()?;
            let answer: Signed<Recognition> = channel.call_with_dispatch(
                Pattern::Command,
                &Disclosure {
                    collection,
                    assignment: assignment.clone(),
                    challenge,
                },
                || attempt.sent(Direction::Out, Category::Metadata),
            )?;
            Recognition::verify(
                &answer,
                self.issuer,
                owner.id(),
                Some(collection.collection),
                Reliance::Fresh {
                    now: types::now()?,
                    challenge,
                },
            )?;
            ensure!(
                answer.body.assignment == Some(assignment),
                "unexpected disclosed placement"
            );
            attempt.trust(Claim::Assignment, Basis::SignedObservation);
            Ok(answer)
        })
    }

    pub fn public_recognition(&self, lookup: Lookup) -> Result<Signed<Recognition>> {
        let scope = lookup
            .collection
            .map_or(ObservedScope::Persona, ObservedScope::Collection);
        let attempt = self
            .trace
            .attempt(Operation::Observe, Recipient::Irs(self.issuer.id), scope);
        crate::checked(&attempt, || {
            let answer = match self.ask_with_dispatch(Decision::Observe(lookup.clone()), || {
                attempt.sent(Direction::Out, Category::Identifier)
            })? {
                Reply::Observed(answer) => answer,
                Reply::PublicBusy(b) => {
                    Busy::verify(
                        &b,
                        self.issuer,
                        self.issuer.id,
                        credential_key(self.issuer.id, lookup.subject)?,
                        types::now()?,
                    )?;
                    return Err(Cooling(b).into());
                }
                _ => anyhow::bail!("expected public observation"),
            };
            Recognition::verify(
                &answer,
                self.issuer,
                lookup.subject,
                lookup.collection,
                Reliance::Fresh {
                    now: types::now()?,
                    challenge: lookup.nonce,
                },
            )?;
            attempt.access(Direction::In, Category::Metadata);
            attempt.trust(Claim::Credential, Basis::SignedObservation);
            if answer.body.assignment.is_some() {
                attempt.trust(Claim::Assignment, Basis::SignedObservation);
            }
            Ok(*answer)
        })
    }

    fn public_request(
        &self,
        actor: &impl Signer,
        route: &Signed<Recognition>,
        target: &Link,
        request: resources::Request,
    ) -> Result<Proof> {
        let challenge = route.body.challenge;
        let c = target.item().collection;
        Recognition::verify(
            route,
            self.issuer,
            c.subject,
            Some(c.collection),
            Reliance::Fresh {
                now: types::now()?,
                challenge,
            },
        )?;
        let assignment = route
            .body
            .assignment
            .as_ref()
            .context("missing public placement")?;
        let provider = assignment.locator.ids;
        let mut channel = self.introduce(actor, provider, profiles::IDS, None, || {
            self.assigned(&assignment.locator)?.open()
        })?;
        let (operation, category) = match &request {
            resources::Request::Release(_) => (Operation::Release, Category::Statement),
            _ => (Operation::Observe, Category::Identifier),
        };
        let attempt = self.trace.attempt(
            operation,
            Recipient::Ids(provider.id),
            ObservedScope::item(target.item()),
        );
        crate::checked(&attempt, || {
            let answer = match channel.call_with_dispatch(request.pattern(), &request, || {
                attempt.sent(Direction::Out, category)
            })? {
                resources::Reply::Public(answer) => answer,
                resources::Reply::PublicBusy(b) => {
                    Busy::verify(
                        &b,
                        assignment.locator.ids,
                        self.issuer.id,
                        edition_key(self.issuer.id, target.item(), target.schema())?,
                        types::now()?,
                    )?;
                    return Err(Cooling(b).into());
                }
                _ => anyhow::bail!("missing public answer"),
            };
            if let resources::Request::Release(change) = &request {
                answer.verify_change(self.issuer, change)?;
            } else {
                ensure!(answer.route == *route, "different public route");
                answer.verify(
                    self.issuer,
                    target,
                    Reliance::Fresh {
                        now: types::now()?,
                        challenge,
                    },
                )?;
            }
            attempt.access(Direction::In, Category::Metadata);
            attempt.trust(Claim::PublicStatus, Basis::SignedObservation);
            let status = &answer.observation.body;
            attempt.public_status(
                status.sequence,
                status.release.as_ref().map(|r| r.pin.revision),
            );
            if let Some(release) = &answer.observation.body.release {
                attempt.access(Direction::In, Category::Record);
                attempt.inspected(&release.pin);
            }
            Ok(*answer)
        })
    }

    /// Fetch a new answer from both authorities. This cannot fall back to a cache.
    pub fn public_copy(&self, actor: &impl Signer, target: &Link) -> Result<Proof> {
        let item = target.item();
        let c = item.collection;
        let route = self.public_recognition(Lookup::new(c.subject, Some(c.collection))?)?;
        self.public_at(actor, target, &route)
    }

    /// Use a verified observation to contact the assigned IDS. This does not
    /// make a cached assignment fresh. Use public_copy for a new challenge.
    pub fn public_at(
        &self,
        actor: &impl Signer,
        target: &Link,
        route: &Signed<Recognition>,
    ) -> Result<Proof> {
        let query = Query {
            item: target.item(),
            schema: target.schema().into(),
            route: route.clone(),
        };
        self.public_request(
            actor,
            route,
            target,
            resources::Request::Public(Box::new(query)),
        )
    }

    /// Use the identical expected sequence and release after losing a reply.
    /// Pass None to suspend release. Disclose an assignment separately.
    /// The returned proof records the original decision. Use `public_copy`
    /// for the current public status.
    pub fn change_release(
        &self,
        owner: &impl Signer,
        target: &Link,
        expected: u64,
        release: Option<Release>,
    ) -> Result<Proof> {
        self.change_release_at(owner, target, expected, release, None)
    }

    /// Pin a reviewed placement across a confirmation or restart. A moved
    /// collection can reuse a sequence number for an unrelated decision.
    pub fn change_release_at(
        &self,
        owner: &impl Signer,
        target: &Link,
        expected: u64,
        release: Option<Release>,
        reviewed: Option<&Assignment>,
    ) -> Result<Proof> {
        self.change_release_journaled(owner, target, expected, release, reviewed, || Ok(()))
    }

    /// Resolve and verify public placement before recording an outstanding
    /// change. A failed journal write prevents the IDS request.
    pub fn change_release_journaled(
        &self,
        owner: &impl Signer,
        target: &Link,
        expected: u64,
        release: Option<Release>,
        reviewed: Option<&Assignment>,
        journal: impl FnOnce() -> Result<()>,
    ) -> Result<Proof> {
        let item = target.item();
        let c = item.collection;
        ensure!(
            owner.id() == c.subject
                && matches!(target, Link::Address { .. })
                && release.as_ref().is_none_or(|r| target.matches(&r.pin)),
            "wrong public release target"
        );
        let route = self.public_recognition(Lookup::new(c.subject, Some(c.collection))?)?;
        ensure!(
            reviewed.is_none_or(|a| route.body.assignment.as_ref() == Some(a)),
            "public assignment changed"
        );
        journal()?;
        let change = Change {
            item,
            schema: target.schema().into(),
            route: route.clone(),
            expected,
            release,
        };
        self.public_request(
            owner,
            &route,
            target,
            resources::Request::Release(Box::new(change)),
        )
    }
}

/// Open a saved edition without resolving its owner again. A complete copy
/// still needs a supplier or local stock and must pass the final payload hash.
pub fn edition(network: Credential, pin: &resources::Exact, proof: &Proof) -> Result<Edition> {
    proof.verify(network, &Link::Revision(pin.clone()), Reliance::Historical)?;
    let stored = proof
        .accepted
        .as_ref()
        .context("missing accepted release")?;
    let share = proof
        .observation
        .body
        .release
        .as_ref()
        .and_then(|r| r.material.as_ref())
        .context("no public reader material")?;
    Edition::open(
        pin,
        &stored.record,
        stored.resolution.body.credential,
        &serde_json::to_vec(share)?,
    )
}
