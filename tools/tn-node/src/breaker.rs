//! Failure observations belong to this operator. An authenticated service
//! notice can cover all its keys. A refusal never authorizes another hop.
use anyhow::Result;
use client::{
    Authority,
    directory::{Busy, Overloaded, Record, TrackerHint},
};
use crypto::{Address, Id, Signed, Wallet};
use protocol::profiles::TRACKER;
use std::{collections::BTreeMap, io::ErrorKind, sync::Mutex, time::Duration};

/// Protocol time may advance between sending a request and receiving a reply.
/// Real transport deadlines stay independent of this clock.
pub trait TrackerIo {
    fn now(&self) -> Result<u64>;
    fn health(&self, destination: Id) -> Result<()>;
    fn submit(&self, destination: Id, record: &Signed<Record>) -> Result<()>;
}

pub(crate) struct Live<'a> {
    pub network: &'a Authority,
    pub owner: &'a Wallet,
}

impl TrackerIo for Live<'_> {
    fn now(&self) -> Result<u64> {
        types::now()
    }

    fn health(&self, destination: Id) -> Result<()> {
        self.network.tracker(self.owner, destination)?.health()
    }

    fn submit(&self, destination: Id, record: &Signed<Record>) -> Result<()> {
        transport::with_timeout(Duration::from_secs(5), || {
            let mut client = self.network.tracker(self.owner, destination)?;
            if record.body.value.is_some() {
                client.publish(record)?;
            } else {
                client.withdraw(record)?;
            }
            Ok(())
        })
    }
}

type Scope = (Id, Option<Address>);
#[derive(Default, Debug)]
struct Gate {
    failures: u8,
    retry: u64,
    probing: bool,
    recovery: Option<(u64, u32)>,
}
#[derive(Debug, PartialEq)]
enum Permit {
    Normal,
    Skip,
    Probe(Scope),
}

#[derive(Default)]
struct State(BTreeMap<Scope, Gate>);

impl State {
    fn permit(&mut self, id: Id, key: Option<Address>, now: u64) -> Permit {
        for scope in [(id, None), (id, key)]
            .into_iter()
            .take(1 + usize::from(key.is_some()))
        {
            let Some(gate) = self.0.get_mut(&scope) else {
                continue;
            };
            if gate.retry > now || gate.probing {
                return Permit::Skip;
            }
            if gate.retry > 0 {
                gate.probing = true;
                return Permit::Probe(scope);
            }
            if let Some((start, used)) = &mut gate.recovery {
                let elapsed = now.saturating_sub(*start);
                if elapsed >= 5 {
                    self.0.remove(&scope);
                } else if *used >= (1 << (elapsed + 1)) - 1 {
                    return Permit::Skip;
                } else {
                    *used += 1;
                }
            }
        }
        Permit::Normal
    }
    fn failed(&mut self, scope: Scope, now: u64, explicit: Option<u64>, jitter: u64) {
        if self.0.len() >= 512 && !self.0.contains_key(&scope) {
            self.0.retain(|_, gate| gate.probing || gate.retry > now);
            if self.0.len() >= 512 {
                return;
            }
        }
        let gate = self.0.entry(scope).or_default();
        if gate.retry > now {
            return;
        }
        gate.failures = (gate.failures + 1).min(6);
        if explicit.is_some() || gate.failures >= 2 || gate.probing || gate.recovery.is_some() {
            gate.retry = explicit
                .unwrap_or(now)
                .max(now + (1 << (gate.failures - 1)))
                + jitter;
            gate.probing = false;
            gate.recovery = None;
        }
    }
    fn succeeded(&mut self, scope: Scope, now: u64, probe: bool) {
        if let Some(gate) = self.0.get_mut(&scope) {
            if probe && gate.probing {
                gate.probing = false;
                gate.retry = 0;
                gate.recovery = Some((now, 0));
            } else if gate.retry == 0 && gate.recovery.is_none() {
                self.0.remove(&scope);
            }
        }
    }
}

#[derive(Default)]
pub struct Breakers(Mutex<State>);

impl Breakers {
    fn jitter(owner: &Wallet) -> u64 {
        u64::from(records::routing::node(owner.id()).as_bytes()[0] % 2)
    }
    pub fn observe(&self, network: &Authority, owner: &Wallet, hint: &TrackerHint) -> Result<()> {
        if let Some(notice) = &hint.busy {
            let now = types::now()?;
            if notice.body.retry <= now {
                return Ok(());
            }
            let issuer = network.locate(hint.primary, TRACKER)?.credential;
            Busy::check(notice, issuer, network.issuer.id, None, now)?;
            self.0.lock().unwrap().failed(
                (hint.primary, None),
                now,
                Some(notice.body.retry),
                Self::jitter(owner),
            );
        }
        Ok(())
    }

    pub fn attempt<T>(
        &self,
        network: &Authority,
        owner: &Wallet,
        id: Id,
        key: Option<Address>,
        work: impl FnOnce() -> Result<T>,
    ) -> Result<Option<T>> {
        self.attempt_with(&Live { network, owner }, owner, id, key, work)
    }

    pub(crate) fn attempt_with<T>(
        &self,
        io: &impl TrackerIo,
        owner: &Wallet,
        id: Id,
        key: Option<Address>,
        work: impl FnOnce() -> Result<T>,
    ) -> Result<Option<T>> {
        let now = io.now()?;
        let mut permit = self.0.lock().unwrap().permit(id, key, now);
        if permit == Permit::Skip {
            return Ok(None);
        }
        let jitter = Self::jitter(owner);
        let finish = |scope, probe, error: &anyhow::Error| -> Result<bool> {
            let now = io.now()?;
            let mut state = self.0.lock().unwrap();
            if let Some(Overloaded(notice)) = error.downcast_ref::<Overloaded>() {
                state.failed((id, notice.body.key), now, Some(notice.body.retry), jitter);
                if probe && scope != (id, notice.body.key) {
                    state.failed(scope, now, None, jitter);
                }
            } else if error.downcast_ref::<std::io::Error>().is_some_and(|e| {
                matches!(
                    e.kind(),
                    ErrorKind::TimedOut
                        | ErrorKind::BrokenPipe
                        | ErrorKind::UnexpectedEof
                        | ErrorKind::ConnectionRefused
                        | ErrorKind::ConnectionReset
                        | ErrorKind::NotFound
                ) || e.raw_os_error() == Some(rustix::io::Errno::NXIO.raw_os_error())
            }) {
                state.failed(scope, now, None, jitter);
            } else {
                if probe {
                    state.0.remove(&scope);
                }
                return Ok(false);
            }
            Ok(true)
        };
        if let Permit::Probe(scope @ (_, None)) = permit
            && key.is_some()
        {
            cost::count("tracker", "probe", 1);
            let probe = transport::with_timeout(Duration::from_secs(2), || io.health(id));
            if let Err(err) = probe {
                return if finish(scope, true, &err)? {
                    Ok(None)
                } else {
                    Err(err)
                };
            }
            self.0.lock().unwrap().succeeded(scope, io.now()?, true);
            permit = self.0.lock().unwrap().permit(id, key, io.now()?);
            if permit == Permit::Skip {
                return Ok(None);
            }
        }
        let probe = matches!(permit, Permit::Probe((_, Some(_))))
            || key.is_none() && matches!(permit, Permit::Probe(_));
        let scope = if probe { (id, key) } else { (id, None) };
        match transport::with_timeout(Duration::from_secs(3), work) {
            Ok(value) => {
                self.0.lock().unwrap().succeeded(scope, io.now()?, probe);
                Ok(Some(value))
            }
            Err(e) if finish(scope, probe, &e)? => Ok(None),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_probe_then_gradual_recovery_and_backoff() -> Result<()> {
        let id = Id::new()?;
        let mut state = State::default();
        let service = (id, None);
        let a = Some(Address::of(b"a"));
        let b = Some(Address::of(b"b"));
        state.failed((id, a), 10, Some(20), 0);
        assert_eq!(state.permit(id, b, 11), Permit::Normal);
        assert_eq!(state.permit(id, a, 11), Permit::Skip);
        state.failed(service, 12, None, 0);
        assert_eq!(state.permit(id, b, 12), Permit::Normal);
        state.failed(service, 13, None, 0);
        assert_eq!(state.permit(id, b, 14), Permit::Skip);
        assert_eq!(state.permit(id, b, 15), Permit::Probe(service));
        for _ in 0..100 {
            assert_eq!(state.permit(id, b, 15), Permit::Skip);
        }
        state.failed(service, 15, None, 0);
        assert_eq!(state.permit(id, b, 18), Permit::Skip);
        assert_eq!(state.permit(id, b, 19), Permit::Probe(service));
        state.succeeded(service, 19, true);
        for (t, n) in [(19, 1), (20, 2), (21, 4), (22, 8), (23, 16), (24, 100)] {
            assert_eq!(
                (0..100)
                    .filter(|_| state.permit(id, b, t) == Permit::Normal)
                    .count(),
                n
            );
        }
        assert_eq!(state.permit(id, a, 25), Permit::Probe((id, a)));
        Ok(())
    }
}
