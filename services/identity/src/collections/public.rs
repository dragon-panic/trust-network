use super::*;
use protocol::{
    public::{Change, Observation, Proof, Query, Recognition, Release, Reliance, WINDOW},
    resolution::Assignment,
};

// Preserve the original challenge and deadline. The signed record itself
// already lives in this collection's immutable revision history.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Decision {
    route: Signed<Recognition>,
    pub(super) observation: Signed<Observation>,
}

impl Decision {
    fn accepted(
        &self,
        state: &State,
        network: Credential,
        placement: &Assignment,
    ) -> Result<Option<Stored>> {
        let observed = &self.observation.body;
        observed
            .release
            .as_ref()
            .map(|release| -> Result<_> {
                let stored = state
                    .revision(observed.item.key, release.pin.revision)
                    .context("missing released edition")?;
                release.check(stored, network, placement, observed.item, &observed.schema)?;
                Ok(stored.clone())
            })
            .transpose()
    }

    fn reply(&self, accepted: Option<Stored>) -> Reply {
        Reply::Public(Box::new(Proof {
            route: self.route.clone(),
            observation: self.observation.clone(),
            accepted,
        }))
    }
}

impl Collections<'_> {
    fn public_route(&self, query: &Query, placement: &Assignment) -> Result<()> {
        let c = query.item.collection;
        Recognition::verify(
            &query.route,
            self.network,
            c.subject,
            Some(c.collection),
            Reliance::Cached {
                now: types::now()?,
                max_age: WINDOW,
            },
        )?;
        ensure!(
            query.route.body.assignment.as_ref() == Some(placement),
            "public assignment changed"
        );
        Ok(())
    }

    fn decision(
        &self,
        query: Query,
        placement: &Assignment,
        sequence: u64,
        release: Option<Release>,
    ) -> Result<Decision> {
        let observed = types::now()?;
        let observation = self.provider.sign(Observation {
            network: self.network.id,
            item: query.item,
            schema: query.schema,
            assignment_revision: placement.revision,
            sequence,
            release,
            observed,
            expires: observed + WINDOW,
            challenge: query.route.body.challenge,
        })?;
        Ok(Decision {
            route: query.route,
            observation,
        })
    }

    pub(super) fn release(&self, change: Change, placement: &Assignment) -> Result<Reply> {
        let query = Query {
            item: change.item,
            schema: change.schema,
            route: change.route,
        };
        self.public_route(&query, placement)?;
        let stream = self.stream(query.item.collection);
        stream.decide(|state, _| {
            state.active()?;
            let key = query.item.key;
            let history = state
                .releases
                .get(&key)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let index = usize::try_from(change.expected)?;
            if let Some(old) = history.get(index) {
                let decision = &old.observation.body;
                ensure!(
                    decision.release == change.release
                        && decision.schema == query.schema
                        && old.route.body.assignment == query.route.body.assignment,
                    "release conflict"
                );
                let accepted = old.accepted(state, self.network, placement)?;
                return Ok((None, old.reply(accepted)));
            }
            ensure!(
                index == history.len() && change.expected < u64::MAX,
                "release conflict"
            );
            let head = state.current(key).context("unknown publication item")?;
            ensure!(
                head.record.body.schema == query.schema,
                "wrong release schema"
            );
            let accepted = if let Some(release) = &change.release {
                release.check(head, self.network, placement, query.item, &query.schema)?;
                Some(head.clone())
            } else {
                ensure!(
                    history
                        .last()
                        .is_some_and(|p| p.observation.body.release.is_some()),
                    "no active release"
                );
                None
            };
            let decision = self.decision(query, placement, change.expected + 1, change.release)?;
            let reply = decision.reply(accepted);
            Ok((Some(Event::Release(Box::new(decision))), reply))
        })
    }

    pub(super) fn observe(&self, query: Query, placement: &Assignment) -> Result<Reply> {
        self.public_route(&query, placement)?;
        let state = self.stream(query.item.collection).state()?;
        state.active()?;
        let latest = state
            .releases
            .get(&query.item.key)
            .and_then(|history| history.last())
            .context("no public release")?;
        let current = &latest.observation.body;
        ensure!(
            current.schema == query.schema
                && latest.route.body.assignment.as_ref() == Some(placement),
            "no matching public release"
        );
        let accepted = latest.accepted(&state, self.network, placement)?;
        let fresh = self.decision(query, placement, current.sequence, current.release.clone())?;
        Ok(fresh.reply(accepted))
    }
}
