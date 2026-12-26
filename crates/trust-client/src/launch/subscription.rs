//! Local delivery of IDS notices on an already approved client. The host keeps
//! the subscription and queued replies private, serializes stop with handoff,
//! and stops on context loss. The IDS still authorizes each poll independently.
use crate::{
    ResourceClient,
    activity::{Attempt, Operation},
};
use anyhow::{Context, Result, ensure};
use crypto::Id;
use protocol::resources::{Changes, Cursor, Reply, Request, Target};

/// One host session, bound to the original client, target and starting cursor.
pub struct Subscription<'a, F> {
    client: &'a mut ResourceClient<F>,
    target: Target,
    cursor: Cursor,
    live: Option<Live>,
}

struct Live {
    session: Id,
    observation: Attempt,
}

impl Drop for Live {
    fn drop(&mut self) {
        self.observation.subscription(false);
    }
}

/// A checked reply awaiting the host's delivery decision.
pub struct Pending {
    session: Id,
    after: Cursor,
    batch: Changes,
}

impl<'a, F: FnMut(Request) -> Result<Reply>> Subscription<'a, F> {
    /// Start from a snapshot or the last successfully handled batch.
    pub fn start(
        client: &'a mut ResourceClient<F>,
        target: Target,
        cursor: Cursor,
    ) -> Result<Self> {
        let session = Id::new()?;
        let operation = match target {
            Target::Item(_) => Operation::ItemChanged,
            _ => Operation::CollectionChanged,
        };
        let observation = client.feed_attempt(operation, target);
        observation.subscription(true);
        Ok(Self {
            client,
            target,
            cursor,
            live: Some(Live {
                session,
                observation,
            }),
        })
    }

    /// A queued batch does not advance the cursor.
    pub fn poll(&mut self) -> Result<Pending> {
        let live = self.live.as_ref().context("subscription stopped")?;
        let batch = self.client.poll(self.target, self.cursor)?;
        live.observation.subscription(true);
        Ok(Pending {
            session: live.session,
            after: self.cursor,
            batch,
        })
    }

    /// Run the handoff synchronously in the host's current turn. Refuse old
    /// sessions and replies overtaken by a successful delivery.
    pub fn deliver(
        &mut self,
        reply: Pending,
        handoff: impl FnOnce(&Changes) -> Result<()>,
    ) -> Result<()> {
        ensure!(
            self.live
                .as_ref()
                .is_some_and(|live| live.session == reply.session)
                && self.cursor == reply.after,
            "stale subscription reply"
        );
        handoff(&reply.batch)?;
        if let Some(live) = &self.live {
            live.observation.delivered_notices(&reply.batch);
        }
        self.cursor = reply.batch.cursor;
        Ok(())
    }

    /// Refuse further polling and delivery. The caller retains its circuit,
    /// service grants and last successfully handled cursor.
    pub fn stop(&mut self) -> Cursor {
        self.live = None;
        self.cursor
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crypto::{Address, Wallet};
    use protocol::resources::{Change, Collection, Notice};

    #[test]
    fn stop_discards_checked_batches_even_across_restart() -> Result<()> {
        let network = Wallet::new()?.credential();
        let provider = Wallet::new()?.credential();
        let collection = Collection::named(Id::new()?, "photos");
        let target = Target::Collection(collection);
        let before = Cursor(Address::of(b"before"));
        let after = Cursor(Address::of(b"after"));
        let mut calls = 0;
        let client = ResourceClient::new(network, provider, |request| {
            assert!(matches!(request, Request::Poll(t, c) if t == target && c == before));
            calls += 1;
            Ok(Reply::Changes(Changes {
                cursor: after,
                notices: vec![Notice {
                    item: collection.item(Address::of(b"Friday")),
                    revision: 2,
                    change: Change::Replaced,
                }],
            }))
        });
        use crate::activity::{Capture, Scope, Source};
        let capture = Capture::new(Source::Desktop, 128);
        let mut client = client.observed(&capture.action(None, Operation::Follow, None, None));
        let mut first = Subscription::start(&mut client, target, before)?;
        let late = first.poll()?;
        let old = first.poll()?;
        assert_eq!(first.stop(), before);
        assert!(first.poll().is_err());
        assert!(first.deliver(late, |_| panic!("stopped")).is_err());
        let mut next = Subscription::start(&mut client, target, before)?;
        assert!(next.deliver(old, |_| panic!("replaced")).is_err());
        let failed = next.poll()?;
        assert!(
            next.deliver(failed, |_| anyhow::bail!("closed sink"))
                .is_err()
        );
        let current = next.poll()?;
        let duplicate = next.poll()?;
        next.deliver(current, |batch| {
            assert_eq!(batch.notices[0].revision, 2);
            Ok(())
        })?;
        assert!(next.deliver(duplicate, |_| panic!("duplicate")).is_err());
        assert_eq!(next.stop(), after);
        drop(next);
        drop(client);
        assert_eq!(calls, 5);
        let (_, measured) = capture.inspect();
        let delivered = measured
            .values()
            .filter(|m| m.delivered_notices > 0)
            .collect::<Vec<_>>();
        assert_eq!(delivered.len(), 1);
        let info = delivered[0];
        assert_eq!(info.delivered_notices, 1);
        assert_eq!(
            info.recent_notices[0].0,
            Scope::item(collection.item(Address::of(b"Friday")))
        );
        assert_eq!(info.recent_notices[0].1, 2);
        Ok(())
    }
}
