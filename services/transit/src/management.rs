//! A standing free relay agreement. Only the configured NCS may activate the
//! preselected neighbor pair. The relay never receives the reader's claim.
use super::*;
use crypto::Wallet;
use protocol::{Connect, Pattern, Session, Welcome};
use std::{sync::Mutex, time::Duration};
use transport::{
    endpoint::Stream,
    link::{Binding, Forward, Link, ServiceBinding},
    packet_bounded,
    routes::Target,
    send,
};

pub const PROFILE: &str = "node-management/1";
pub const CONTROL: Binding = Binding {
    generation: 1,
    outgoing: 51,
    incoming: 91,
};
pub const READER: Forward = Forward {
    ingress: client::direct::READER.reverse(),
    egress: Binding {
        generation: 1,
        outgoing: 17,
        incoming: 23,
    },
};
pub const BOOTSTRAP: Forward = Forward {
    ingress: client::direct::ATTACH.reverse(),
    egress: Binding {
        generation: 1,
        outgoing: 18,
        incoming: 24,
    },
};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub nonce: Id,
    pub agreement: Id,
    pub peer: Address,
    pub until: u64,
}
impl Statement for Request {
    const SCHEMA: &'static str = "tn/activate-carriage/1";
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ready {
    pub request: Address,
    pub until: u64,
}
impl Statement for Ready {
    const SCHEMA: &'static str = "tn/carriage-ready/1";
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    pub binding: Signed<ServiceBinding>,
    pub agreement: Id,
    pub port: u16,
}

impl Contact {
    pub fn activate(&self, link: &Link, manager: &Wallet, peer: Address, until: u64) -> Result<()> {
        let node = self.binding.issuer;
        let target = Target {
            service: node,
            destination: self.binding.body.destination,
            profile: PROFILE.into(),
        };
        let stream = link.open(CONTROL, node, &target, &self.binding)?;
        let mut channel = stream.channel(node, manager, node, PROFILE)?;
        let command = manager.sign(Request {
            nonce: Id::new()?,
            agreement: self.agreement,
            peer,
            until,
        })?;
        let ready: Signed<Ready> = channel.call(Pattern::Command, &command)?;
        ready.verify(node)?;
        ensure!(
            ready.body.request == command.reference()? && ready.body.until == until,
            "different relay lease"
        );
        Ok(())
    }
}

#[derive(Default)]
struct State {
    until: u64,
    used: u64,
    revoked: bool,
}

/// This noncommercial agreement terminates with the node process. Install a
/// new, independently approved agreement at the next cold start. Purchased
/// byte quotas use the carrier journal instead.
pub struct Standing {
    manager: Credential,
    peer: Address,
    agreement: Id,
    until: u64,
    limit: u64,
    state: Mutex<State>,
}

impl Standing {
    pub fn new(manager: Credential, peer: Address, agreement: Id, until: u64, limit: u64) -> Self {
        Self {
            manager,
            peer,
            agreement,
            until,
            limit,
            state: Mutex::default(),
        }
    }

    pub fn check(&self, peer: Address, bytes: usize, now: u64) -> Result<()> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("closed relay"))?;
        ensure!(
            !state.revoked && self.peer == peer && now < state.until,
            "inactive carriage"
        );
        state.used = state
            .used
            .checked_add(bytes as u64)
            .filter(|n| *n <= self.limit)
            .context("carriage exhausted")?;
        Ok(())
    }

    pub fn withdraw(&self) -> Result<u64> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("closed relay"))?;
        state.revoked = true;
        Ok(state.used)
    }

    /// No provisional hold can carry application traffic. The provider tests
    /// both paths within a short deadline before making the pair visible.
    fn activate(
        &self,
        owner: &Wallet,
        request: Signed<Request>,
        now: u64,
        hold: impl FnOnce() -> Result<()>,
    ) -> Result<Signed<Ready>> {
        request.verify(self.manager)?;
        let grant = &request.body;
        ensure!(
            grant.agreement == self.agreement
                && grant.peer == self.peer
                && now < grant.until
                && grant.until <= self.until,
            "outside agreement"
        );
        transport::with_timeout(Duration::from_secs(3), hold)?;
        let mut state = self
            .state
            .lock()
            .map_err(|_| anyhow::anyhow!("closed relay"))?;
        ensure!(!state.revoked, "withdrawn carriage");
        let ready = owner.sign(Ready {
            request: request.reference()?,
            until: grant.until,
        })?;
        state.until = state.until.max(grant.until);
        Ok(ready)
    }

    /// The manager has no general operator authority. Only one request for
    /// this preconfigured standing agreement is accepted on the circuit.
    pub fn serve(
        &self,
        owner: &Wallet,
        mut pipe: Stream,
        now: u64,
        hold: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let q: Signed<Connect> = serde_json::from_slice(
            &packet_bounded(&mut pipe, 4096)?.context("missing management introduction")?,
        )?;
        q.verify(self.manager)?;
        ensure!(
            q.body.profile == protocol::PROFILE
                && q.body.network == owner.credential()
                && q.body.service == owner.credential()
                && q.body.service_profile == PROFILE,
            "wrong management circuit"
        );
        let key = crypto::random()?;
        let circuit = Id::new()?;
        let welcome = owner.sign(Welcome {
            request: q.reference()?,
            circuit,
            sealed_key: crypto::deliver_key(&q.body.recipient, &key)?,
        })?;
        send(&mut pipe, &serde_json::to_vec(&Ok::<_, String>(welcome))?)?;
        let session = Session::server(circuit, key);
        let (seq, pattern, command) = session.receive(
            0,
            &packet_bounded(&mut pipe, 8192)?.context("missing management command")?,
        )?;
        ensure!(pattern == Pattern::Command, "expected management command");
        let answer = self
            .activate(owner, command, now, hold)
            .map_err(|e| e.to_string());
        send(&mut pipe, &session.reply(seq, pattern, answer)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_directions_must_open_and_a_retry_cannot_reset_the_meter() -> Result<()> {
        let owner = Wallet::new()?;
        let manager = Wallet::new()?;
        let peer = Address::of(b"laptop");
        let agreement = Id::new()?;
        let standing = Standing::new(manager.credential(), peer, agreement, 100, 5);
        let request = Request {
            nonce: Id::new()?,
            agreement,
            peer,
            until: 50,
        };
        let command = manager.sign(request.clone())?;
        assert!(
            standing
                .activate(&owner, owner.sign(request)?, 10, || panic!(
                    "untrusted hold"
                ))
                .is_err()
        );
        assert!(
            standing
                .activate(&owner, command.clone(), 10, || anyhow::bail!(
                    "return leg refused"
                ))
                .is_err()
        );
        assert!(standing.check(peer, 1, 10).is_err());
        let ready = standing.activate(&owner, command.clone(), 10, || Ok(()))?;
        ready.verify(owner.credential())?;
        assert_eq!(ready.body.request, command.reference()?);
        assert!(standing.check(Address::of(b"other"), 1, 11).is_err());
        standing.check(peer, 3, 11)?;
        let retry = standing.activate(&owner, command.clone(), 11, || Ok(()))?;
        assert_eq!(ready.reference()?, retry.reference()?);
        assert!(standing.check(peer, 3, 12).is_err());
        standing.check(peer, 2, 12)?;
        assert!(standing.check(peer, 1, 12).is_err());
        assert!(standing.check(peer, 0, 50).is_err());
        assert_eq!(standing.withdraw()?, 5);
        assert!(standing.activate(&owner, command, 12, || Ok(())).is_err());
        assert!(standing.check(peer, 0, 12).is_err());
        Ok(())
    }
}
