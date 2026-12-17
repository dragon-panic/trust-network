//! Scope a refusal to this operator's origin route. Only a checked notice
//! from the authority can cool all of its keys together.
use super::*;
use client::public::Cooling;
use std::{sync::Mutex, time::Duration};

type Route = (Id, Option<Address>);
#[derive(Default)]
struct Gate {
    retry: u64,
    probing: bool,
    recovered: Option<(u64, u32)>,
}

#[derive(Default)]
struct State(BTreeMap<Route, Gate>);

impl State {
    fn enter(&mut self, issuer: Id, key: Address, now: u64) -> Result<Vec<Route>> {
        // Check both limits before consuming capacity or claiming probes.
        let routes = [(issuer, None), (issuer, Some(key))];
        for route in routes {
            if let Some(g) = self.0.get(&route) {
                ensure!(now >= g.retry && !g.probing, "origin cooling down");
                if let Some((start, n)) = g.recovered {
                    let elapsed = now.saturating_sub(start);
                    ensure!(
                        elapsed >= 5 || n < (1 << (elapsed + 1)) - 1,
                        "origin recovering"
                    );
                }
            }
        }
        let mut probes = vec![];
        for route in routes {
            let Some(g) = self.0.get_mut(&route) else {
                continue;
            };
            if g.retry > 0 {
                g.probing = true;
                probes.push(route);
            } else if let Some((start, n)) = &mut g.recovered {
                if now.saturating_sub(*start) >= 5 {
                    self.0.remove(&route);
                } else {
                    *n += 1;
                }
            }
        }
        Ok(probes)
    }

    fn cool(&mut self, route: Route, until: u64, now: u64) {
        if self.0.len() >= 512 && !self.0.contains_key(&route) {
            self.0.retain(|_, g| g.probing || g.retry > now);
            if self.0.len() >= 512 {
                return;
            }
        }
        let g = self.0.entry(route).or_default();
        g.retry = g.retry.max(until);
        g.probing = false;
        g.recovered = None;
    }

    fn recovered(&mut self, route: Route, now: u64) {
        if let Some(g) = self.0.get_mut(&route)
            && g.probing
        {
            g.retry = 0;
            g.probing = false;
            g.recovered = Some((now, 0));
        }
    }
}

#[derive(Default)]
pub(super) struct Breakers(Mutex<State>);
impl Breakers {
    pub fn call<T>(
        &self,
        operator: Id,
        issuer: Credential,
        key: Address,
        read: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        let probe = self
            .0
            .lock()
            .unwrap()
            .enter(issuer.id, key, types::now()?)?;
        if !probe.is_empty() {
            cost::count("mirror", "probe", 1);
        }
        let result = runtime::endpoint::pipe::with_timeout(Duration::from_secs(15), read);
        let now = types::now()?;
        let mut state = self.0.lock().unwrap();
        let jitter = u64::from(super::routing::node(operator).as_bytes()[0] % 3);
        if let Err(error) = &result {
            if let Some(Cooling(notice)) = error.downcast_ref::<Cooling>() {
                // The SDK verified issuer, scope and deadline against the request.
                if notice.issuer == issuer {
                    state.cool(
                        (issuer.id, notice.body.key),
                        notice.body.retry + jitter,
                        now,
                    );
                }
            }
            for route in probe {
                state.cool(route, now + 2 + jitter, now);
            }
            if error.is::<std::io::Error>() {
                state.cool((issuer.id, Some(key)), now + 2 + jitter, now);
            }
        } else {
            for route in probe {
                state.recovered(route, now);
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_probe_per_operator_and_scope() -> Result<()> {
        let issuer = Id::new()?;
        let a = Address::of(b"first");
        let b = Address::of(b"second");
        let mut state = State::default();
        state.cool((issuer, Some(a)), 12, 10);
        assert!(state.enter(issuer, a, 11).is_err());
        assert!(state.enter(issuer, b, 11)?.is_empty());
        state.cool((issuer, None), 13, 11);
        assert!(state.enter(issuer, b, 12).is_err());
        let probe = state.enter(issuer, b, 13)?[0];
        for _ in 0..100 {
            assert!(state.enter(issuer, a, 13).is_err());
        }
        state.recovered(probe, 14);
        assert!(state.enter(issuer, b, 14)?.is_empty());
        assert!(state.enter(issuer, b, 14).is_err());
        assert!(state.enter(issuer, b, 20)?.is_empty());
        Ok(())
    }

    #[test]
    fn first_busy_reply_and_recovery_at_independent_mirrors() -> Result<()> {
        use protocol::public::Busy;
        let irs = crypto::Wallet::new()?;
        let ids = crypto::Wallet::new()?;
        let key = Address::of(b"home");
        for (first, second) in [(&irs, &ids), (&ids, &irs)] {
            let mirrors = [Breakers::default(), Breakers::default()];
            let now = types::now()?;
            let busy = first.sign(Busy {
                network: irs.id(),
                key: Some(key),
                issued: now,
                retry: now + 30,
            })?;
            let check = |issuer, scope, t| Busy::verify(&busy, issuer, irs.id(), scope, t);
            check(first.credential(), key, now)?;
            assert!(check(second.credential(), key, now).is_err());
            assert!(check(first.credential(), Address::of(b"elsewhere"), now).is_err());
            assert!(check(first.credential(), key, now + 30).is_err());
            let mut probes = 0;
            for mirror in &mirrors {
                let operator = Id::new()?;
                assert!(
                    mirror
                        .call::<()>(operator, first.credential(), key, || Err(Cooling(
                            busy.clone()
                        )
                        .into()))
                        .is_err()
                );
                assert!(
                    mirror
                        .call::<()>(operator, first.credential(), key, || panic!(
                            "retried during cooldown"
                        ))
                        .is_err()
                );
                let mut state = mirror.0.lock().unwrap();
                state.cool((first.id(), None), now + 10, now);
                state.cool((second.id(), None), now + 50, now);
                assert!(state.enter(first.id(), key, now + 10).is_err());
                let gates = state.enter(first.id(), key, now + 33)?;
                assert_eq!(gates.len(), 2);
                probes += 1;
                for _ in 0..100 {
                    assert!(state.enter(first.id(), key, now + 33).is_err());
                    assert!(state.enter(second.id(), key, now + 33).is_err());
                }
                for gate in gates {
                    state.recovered(gate, now + 34);
                }
                assert!(state.enter(first.id(), key, now + 40)?.is_empty());
                assert_eq!(state.enter(second.id(), key, now + 50)?.len(), 1);
                probes += 1;
            }
            assert_eq!(probes, 4);
        }
        Ok(())
    }
}
