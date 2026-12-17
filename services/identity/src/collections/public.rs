use super::*;
use protocol::{
    public::{Change, Observation, Proof, Query, Recognition, Reliance, WINDOW},
    resolution::Assignment,
};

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

    pub(super) fn release(&self, change: Change, placement: &Assignment) -> Result<Reply> {
        let query = Query {
            item: change.item,
            schema: change.schema.clone(),
            route: change.route.clone(),
        };
        self.public_route(&query, placement)?;
        let stream = self.stream(change.item.collection);
        stream.decide(|state, _| {
            state.active()?;
            let key = change.item.key;
            let prior = state.releases.get(&key);
            if let Some(old) = prior
                && old.expected == change.expected
                && old.release == change.release
                && old.schema == change.schema
                && old.route.body.assignment == change.route.body.assignment
            {
                return Ok((None, ()));
            }
            ensure!(
                change.expected < u64::MAX
                    && prior.map_or(0, |c| c.expected + 1) == change.expected,
                "release conflict"
            );
            let head = state.current(key).context("unknown publication item")?;
            ensure!(
                head.record.body.schema == change.schema,
                "wrong release schema"
            );
            if let Some(release) = &change.release {
                release.check(head, self.network, placement, change.item, &change.schema)?;
            } else {
                ensure!(
                    prior.is_some_and(|p| p.release.is_some()),
                    "no active release"
                );
            }
            Ok((Some(Event::Release(Box::new(change))), ()))
        })?;
        self.observe(query, placement)
    }

    pub(super) fn observe(&self, query: Query, placement: &Assignment) -> Result<Reply> {
        self.public_route(&query, placement)?;
        let state = self.stream(query.item.collection).state()?;
        state.active()?;
        let change = state
            .releases
            .get(&query.item.key)
            .context("no public release")?;
        ensure!(
            change.schema == query.schema
                && change.route.body.assignment.as_ref() == Some(placement),
            "no matching public release"
        );
        let accepted = change
            .release
            .as_ref()
            .map(|r| -> Result<_> {
                let stored = state
                    .revision(query.item.key, r.pin.revision)
                    .context("missing released edition")?;
                r.check(stored, self.network, placement, query.item, &query.schema)?;
                Ok(stored.clone())
            })
            .transpose()?;
        let observed = types::now()?;
        let observation = self.provider.sign(Observation {
            network: self.network.id,
            item: query.item,
            schema: query.schema,
            assignment_revision: placement.revision,
            sequence: change.expected + 1,
            release: change.release.clone(),
            observed,
            expires: observed + WINDOW,
            challenge: query.route.body.challenge,
        })?;
        Ok(Reply::Public(Box::new(Proof {
            route: query.route,
            observation,
            accepted,
        })))
    }
}
