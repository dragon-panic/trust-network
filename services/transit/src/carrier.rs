//! The provider serializes quota checks and withdrawal against its own
//! history. The accepted payload is the charge point. No link acknowledgment
//! is evidence for an Archive order.
use super::{budget::Commitment, *};
use crypto::Wallet;
use std::{collections::BTreeMap, path::Path};
use store::{Aggregate, Stream};
use transport::link::{Binding, Egress, Forward, Hop, TransitFrame};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Allocation {
    pub commitment: Signed<Commitment>,
    /// The signing key permitted to request forwarding under this allocation.
    pub manager: Credential,
    pub upstream_limit: u64,
}
impl Statement for Allocation {
    const SCHEMA: &'static str = "tn/transit-allocation/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instruction {
    pub allocation: Address,
    pub laptop: Address,
    pub destination: Address,
    pub generation: u64,
    pub until: u64,
}
impl Statement for Instruction {
    const SCHEMA: &'static str = "tn/transit-path/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installation {
    pub instruction: Signed<Instruction>,
    pub installed: u64,
}
impl Statement for Installation {
    const SCHEMA: &'static str = "tn/transit-installation/1";
}

/// A lease names the exact authenticated neighbors. Session handles are
/// local to this process. No grant or management request can supply them.
pub struct Route {
    request: Id,
    installation: Address,
    west: Hop,
    east: Hop,
    labels: Forward,
}

/// One direct downstream path from a local service.
pub struct Origin {
    request: Id,
    installation: Address,
    hop: Hop,
    binding: Binding,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Accepted {
    request: Id,
    direction: Direction,
    session: Id,
    stream: u64,
    sequence: u64,
    bytes: u64,
    at: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Direction {
    Upstream,
    Downstream,
}

#[derive(Clone, Serialize, Deserialize)]
enum Event {
    Allocate(u64, Box<Signed<Allocation>>),
    Install(Id, Box<Signed<Installation>>),
    Admit(Accepted),
    Release(Id, Signed<FinalUsage>),
}

#[derive(Default)]
struct Usage {
    installation: Option<Signed<Installation>>,
    up: u64,
    down: u64,
    next: BTreeMap<(Id, u64), u64>,
    closed: Option<Signed<FinalUsage>>,
}

#[derive(Default)]
struct Pool {
    grants: BTreeMap<Id, Signed<Allocation>>,
    meters: BTreeMap<Id, Usage>,
    last: u64,
}

impl Aggregate for Pool {
    type Event = Event;
    fn apply(&mut self, event: &Event) {
        match event {
            Event::Allocate(at, grant) => {
                self.last = *at;
                let id = grant.body.commitment.body.order.purchase.body.request;
                self.grants.insert(id, *grant.clone());
                self.meters.entry(id).or_default();
            }
            Event::Install(id, proof) => {
                self.last = proof.body.installed;
                self.meters.get_mut(id).unwrap().installation = Some(*proof.clone());
            }
            Event::Admit(a) => {
                let usage = self.meters.get_mut(&a.request).unwrap();
                match a.direction {
                    Direction::Upstream => usage.up += a.bytes,
                    Direction::Downstream => usage.down += a.bytes,
                }
                usage.next.insert((a.session, a.stream), a.sequence + 1);
                self.last = a.at;
            }
            Event::Release(id, receipt) => {
                self.meters.get_mut(id).unwrap().closed = Some(receipt.clone());
                self.last = receipt.body.at;
            }
        }
    }
}

/// Only the provider holding this key can issue allocations and final readings.
pub struct Carrier<'a> {
    journal: Stream<Pool>,
    owner: &'a Wallet,
    pool: Id,
}

impl<'a> Carrier<'a> {
    pub fn at(home: &Path, owner: &'a Wallet, pool: Id) -> Self {
        Self {
            journal: Stream::new(
                home.join("carriage")
                    .join(owner.id().to_string())
                    .join(pool.to_string()),
            ),
            owner,
            pool,
        }
    }

    /// The operator supplies the workshop and its management key under the
    /// standing contract. The buyer cannot grant itself management rights.
    pub fn allocate(
        &self,
        beneficiary: Credential,
        allocation: Allocation,
        now: u64,
    ) -> Result<Signed<Allocation>> {
        allocation.commitment.verify(beneficiary)?;
        let order = &allocation.commitment.body.order;
        order.offer.verify(self.owner.credential())?;
        order.purchase.verify(order.purchase.issuer)?;
        let offer = &order.offer.body;
        offer.validate()?;
        let purchase = &order.purchase.body;
        let accepted = allocation.commitment.body.at;
        ensure!(
            offer.pool == self.pool
                && purchase.beneficiary == beneficiary
                && purchase.offer == order.offer.reference()?
                && purchase.bytes > 0
                && offer.from <= accepted
                && accepted <= now
                && purchase.until <= offer.until
                && allocation.upstream_limit > 0,
            "different allocation terms"
        );
        offer.charge(purchase.bytes)?;
        self.journal.decide(|state, _| {
            if let Some(existing) = state.grants.get(&purchase.request) {
                ensure!(existing.body == allocation, "conflicting allocation");
                return Ok((None, existing.clone()));
            }
            ensure!(
                now >= state.last && now < purchase.until,
                "inactive allocation"
            );
            let grant = self.owner.sign(allocation.clone())?;
            Ok((Some(Event::Allocate(now, Box::new(grant.clone()))), grant))
        })
    }

    /// The two links are acquired before installation. If the return path
    /// cannot be held, neither direction is activated.
    pub fn install(
        &self,
        request: Id,
        instruction: Signed<Instruction>,
        now: u64,
    ) -> Result<Signed<Installation>> {
        self.journal.decide(|state, _| {
            let grant = state
                .grants
                .get(&request)
                .context("unknown transit scope")?;
            grant.verify(self.owner.credential())?;
            instruction.verify(grant.body.manager)?;
            let path = &instruction.body;
            let usage = &state.meters[&request];
            let purchase = &grant.body.commitment.body.order.purchase.body;
            ensure!(
                usage.closed.is_none()
                    && now >= state.last
                    && path.allocation == grant.reference()?
                    && path.laptop != path.destination
                    && path.generation > 0
                    && now < path.until
                    && path.until <= purchase.until,
                "inactive path"
            );
            if let Some(old) = &usage.installation {
                if old.body.instruction == instruction {
                    return Ok((None, old.clone()));
                }
                ensure!(
                    old.body.instruction.body.generation < path.generation,
                    "stale path"
                );
            }
            let receipt = self.owner.sign(Installation {
                instruction,
                installed: now,
            })?;
            Ok((
                Some(Event::Install(request, Box::new(receipt.clone()))),
                receipt,
            ))
        })
    }

    pub fn bind(
        &self,
        request: Id,
        west: Hop,
        east: Hop,
        labels: Forward,
        now: u64,
    ) -> Result<Route> {
        let state = self.journal.state()?;
        let meter = state
            .meters
            .get(&request)
            .context("unknown transit scope")?;
        let proof = meter.installation.as_ref().context("path not installed")?;
        proof.verify(self.owner.credential())?;
        let path = &proof.body.instruction.body;
        ensure!(
            meter.closed.is_none()
                && now >= state.last
                && now < path.until
                && west.peer == path.laptop
                && east.peer == path.destination
                && west.session != east.session
                && labels.ingress.generation == path.generation
                && labels.egress.generation == path.generation,
            "wrong transit binding"
        );
        Ok(Route {
            request,
            installation: proof.reference()?,
            west,
            east,
            labels,
        })
    }

    pub fn origin(&self, request: Id, hop: Hop, binding: Binding, now: u64) -> Result<Origin> {
        let state = self.journal.state()?;
        let meter = state
            .meters
            .get(&request)
            .context("unknown transit scope")?;
        let proof = meter.installation.as_ref().context("path not installed")?;
        proof.verify(self.owner.credential())?;
        let path = &proof.body.instruction.body;
        ensure!(
            meter.closed.is_none()
                && now >= state.last
                && now < path.until
                && hop.peer == path.laptop
                && hop.local == path.destination
                && binding.generation == path.generation,
            "wrong direct binding"
        );
        Ok(Origin {
            request,
            installation: proof.reference()?,
            hop,
            binding,
        })
    }

    pub fn send(&self, origin: &Origin, frame: Egress, now: u64) -> Result<()> {
        ensure!(
            origin.hop == frame.hop && origin.binding == frame.binding,
            "wrong egress"
        );
        self.admit(
            origin.installation,
            Accepted {
                request: origin.request,
                direction: Direction::Downstream,
                session: frame.hop.session,
                stream: frame.stream,
                sequence: frame.sequence,
                bytes: frame.size as u64,
                at: now,
            },
        )
    }

    pub fn accept(&self, route: &Route, frame: TransitFrame, now: u64) -> Result<()> {
        let labels = route.labels;
        let direction = if frame.source == route.west
            && frame.target == route.east
            && frame.received == labels.ingress.incoming
            && frame.forwarded == labels.egress.outgoing
        {
            Direction::Upstream
        } else if frame.source == route.east
            && frame.target == route.west
            && frame.received == labels.egress.incoming
            && frame.forwarded == labels.ingress.outgoing
        {
            Direction::Downstream
        } else {
            anyhow::bail!("wrong transit session or label")
        };
        ensure!(
            frame.generation == labels.ingress.generation,
            "wrong generation"
        );
        self.admit(
            route.installation,
            Accepted {
                request: route.request,
                direction,
                session: frame.source.session,
                stream: frame.stream,
                sequence: frame.sequence,
                bytes: frame.size as u64,
                at: now,
            },
        )
    }

    fn admit(&self, installation: Address, frame: Accepted) -> Result<()> {
        let Accepted {
            request,
            direction,
            session,
            bytes,
            at: now,
            ..
        } = frame;
        ensure!(
            (1..=transport::link::MAX_PAYLOAD as u64).contains(&bytes)
                && frame.sequence != u64::MAX,
            "invalid transit frame"
        );
        self.journal.decide(|state, _| {
            let meter = state
                .meters
                .get(&request)
                .context("unknown transit scope")?;
            let current = meter.installation.as_ref().context("path not installed")?;
            ensure!(
                meter.closed.is_none()
                    && current.reference()? == installation
                    && now >= state.last
                    && now < current.body.instruction.body.until,
                "inactive transit"
            );
            ensure!(
                meter
                    .next
                    .get(&(session, frame.stream))
                    .copied()
                    .unwrap_or(0)
                    == frame.sequence,
                "duplicate or out-of-order frame"
            );
            let grant = &state.grants[&request].body;
            let (used, limit) = match direction {
                Direction::Upstream => (meter.up, grant.upstream_limit),
                Direction::Downstream => {
                    (meter.down, grant.commitment.body.order.purchase.body.bytes)
                }
            };
            ensure!(
                used.checked_add(bytes).is_some_and(|n| n <= limit),
                "transit exhausted"
            );
            Ok((Some(Event::Admit(frame)), ()))
        })
    }

    pub fn usage(&self, request: Id) -> Result<(u64, u64)> {
        let state = self.journal.state()?;
        let reading = state
            .meters
            .get(&request)
            .context("unknown transit scope")?;
        Ok((reading.up, reading.down))
    }

    /// An authenticated workshop may end its own commitment. The allocation
    /// and beneficiary are immutable. Release orders the final reading against
    /// every frame under the same provider lock.
    pub fn withdraw(
        &self,
        request: Id,
        command: &Signed<protocol::authorization::Revoke>,
        now: u64,
    ) -> Result<Signed<FinalUsage>> {
        let state = self.journal.state()?;
        let grant = state
            .grants
            .get(&request)
            .context("unknown transit scope")?;
        grant.verify(self.owner.credential())?;
        let commitment = &grant.body.commitment;
        command.verify(commitment.issuer)?;
        ensure!(
            command.body.grant == commitment.reference()?,
            "different commitment"
        );
        self.release(request, now)
    }

    /// An operator's release also acts as a withdrawal. Exact retries recover
    /// the original final reading even after restart.
    pub fn release(&self, request: Id, now: u64) -> Result<Signed<FinalUsage>> {
        self.journal.decide(|state, _| {
            let meter = state
                .meters
                .get(&request)
                .context("unknown transit scope")?;
            if let Some(receipt) = &meter.closed {
                return Ok((None, receipt.clone()));
            }
            let grant = &state.grants[&request];
            ensure!(
                now >= state.last.max(grant.body.commitment.body.at),
                "uncertain clock"
            );
            let receipt = self.owner.sign(FinalUsage {
                acceptance: grant.body.commitment.body.order.purchase.reference()?,
                bytes: meter.down,
                at: now,
            })?;
            Ok((Some(Event::Release(request, receipt.clone())), receipt))
        })
    }
}
