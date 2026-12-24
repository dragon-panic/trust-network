//! A peer's GUID selects one local decision stream across all subjects.
//! Commands may take the peer lock inside a subject decision. A peer decision
//! never takes a subject lock, contacts another provider or asks for approval.
use super::*;

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Choice {
    operator: Credential,
    previous: Option<Credential>,
    current: Credential,
    revision: u64,
}

#[derive(Default)]
struct History {
    last: Option<Choice>,
}

impl Aggregate for History {
    type Event = Choice;

    fn validate_event(&self, event: &Choice) -> Result<()> {
        let prior = self.last.as_ref();
        ensure!(
            event.current.id != event.operator.id
                && event.previous == prior.map(|p| p.current)
                && event.revision.checked_sub(1) == Some(prior.map_or(0, |p| p.revision))
                && prior.is_none_or(|p| {
                    p.operator == event.operator
                        && p.current.id == event.current.id
                        && p.current != event.current
                }),
            "invalid peer authority history"
        );
        Ok(())
    }

    fn apply(&mut self, event: &Choice) {
        self.last = Some(*event);
    }
}

impl History {
    fn checked(&self, local: Credential, peer: Id) -> Result<Option<&Choice>> {
        ensure!(
            self.last
                .as_ref()
                .is_none_or(|p| p.operator == local && p.current.id == peer),
            "wrong peer authority stream"
        );
        Ok(self.last.as_ref())
    }
}

impl Directory {
    fn peer_stream(&self, admin: &Wallet, peer: Id) -> Result<Stream<History>> {
        self.authorize(admin)?;
        ensure!(peer != self.authority.id, "expected a different network");
        Ok(Stream::new(self.root.join("peers").join(peer.to_string())))
    }

    /// Current revision, selected authority and its immediate predecessor.
    pub fn peer_selection(
        &self,
        admin: &Wallet,
        peer: Id,
    ) -> Result<(u64, Option<Credential>, Option<Credential>)> {
        let history = self.peer_stream(admin, peer)?.state()?;
        Ok(match history.checked(self.authority, peer)? {
            Some(c) => (c.revision, Some(c.current), c.previous),
            None => (0, None, None),
        })
    }

    pub fn peer_authority(&self, admin: &Wallet, peer: Id) -> Result<Option<Credential>> {
        Ok(self.peer_selection(admin, peer)?.1)
    }

    /// Call only after validating a local operator decision. Concurrent
    /// approvals for different keys can never both establish the first pin.
    pub fn approve_peer(&self, admin: &Wallet, peer: Credential) -> Result<()> {
        self.peer_stream(admin, peer.id)?.decide(|history, _| {
            if let Some(choice) = history.checked(self.authority, peer.id)? {
                ensure!(choice.current == peer, "peer pin changed");
                return Ok((None, ()));
            }
            Ok((
                Some(Choice {
                    operator: self.authority,
                    previous: None,
                    current: peer,
                    revision: 1,
                }),
                (),
            ))
        })
    }

    /// An identical retry can recover the last switch. After any further
    /// change, even a return to the same key, a new review is required.
    pub fn replace_peer(
        &self,
        admin: &Wallet,
        previous: Credential,
        next: Credential,
        expected: u64,
    ) -> Result<()> {
        ensure!(
            previous.id == next.id && previous != next,
            "expected another key for the same peer"
        );
        let revision = expected.checked_add(1).context("peer revision exhausted")?;
        self.peer_stream(admin, next.id)?.decide(|history, _| {
            let last = history
                .checked(self.authority, next.id)?
                .context("no peer authority")?;
            if last.revision == revision && last.previous == Some(previous) && last.current == next
            {
                return Ok((None, ()));
            }
            ensure!(
                last.revision == expected && last.current == previous,
                "stale peer selection"
            );
            Ok((
                Some(Choice {
                    operator: self.authority,
                    previous: Some(previous),
                    current: next,
                    revision,
                }),
                (),
            ))
        })
    }

    // Check the fully validated proposal immediately before its durable
    // effect. A failed validation or an inspection cannot choose a key.
    pub(super) fn decide_peer<R>(
        &self,
        admin: &Wallet,
        peer: Credential,
        subject: Id,
        command: impl FnOnce(&State) -> Result<(Option<Event>, R)>,
    ) -> Result<R> {
        self.authorize(admin)?;
        self.stream(subject).decide(|state, _| {
            let result = command(state)?;
            self.approve_peer(admin, peer)?;
            Ok(result)
        })
    }
}

#[cfg(test)]
mod tests;
