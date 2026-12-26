//! Authorized source hints on the selected Directory circuit.
use super::DirectoryClient;
use crate::activity::{Attempt, Category, Direction, Operation, Recipient, Scope};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Id, Signed};
use protocol::directory::Record;
pub use protocol::directory::topic::*;
use std::collections::BTreeMap;

impl<'a> DirectoryClient<'a> {
    fn topic(&self, topic: Topic) -> Result<()> {
        ensure!(
            self.tracker.is_none() && self.authority.issuer == topic.network,
            "wrong topic network or profile"
        );
        Ok(())
    }

    fn topic_command(&mut self, request: Request, expected: Address) -> Result<Address> {
        let reply: Reply = self.channel.call(request.pattern(), &request)?;
        ensure!(
            matches!(reply, Reply::Applied(digest) if digest == expected),
            "unrelated topic decision"
        );
        Ok(expected)
    }

    pub fn set_topic_access(&mut self, access: &Signed<Access>) -> Result<Address> {
        self.topic(access.body.topic)?;
        Access::verify(access, self.authority.issuer, self.provider, self.actor)?;
        self.topic_command(
            Request::SetTopicAccess(Box::new(access.clone())),
            access.reference()?,
        )
    }

    pub fn announce(&mut self, topic: Topic, record: &Signed<Record>) -> Result<Address> {
        self.topic(topic)?;
        topic.verify_record(record, self.actor, types::now()?)?;
        self.topic_command(
            Request::Announce(topic, Box::new(record.clone())),
            record.reference()?,
        )
    }

    fn topic_read(&mut self, topic: Topic, channel: Address, mode: Mode) -> Result<Signed<Page>> {
        self.topic(topic)?;
        let read = Read::new(topic, mode)?;
        let request = Request::TopicReadV1(read);
        let operation = match mode {
            Mode::Watch(_) => Operation::Poll,
            Mode::Lookup(_) => Operation::Snapshot,
        };
        let attempt = self.authority.trace.attempt(
            operation,
            Recipient::Directory(self.provider.id),
            Scope::Unknown,
        );
        crate::checked(&attempt, || {
            let Reply::Observed(page) = attempt.call(
                &mut self.channel,
                request.pattern(),
                &request,
                Category::Identifier,
            )?
            else {
                anyhow::bail!("expected topic page")
            };
            let mut recognized = BTreeMap::new();
            read.verify(
                &page,
                self.provider,
                self.actor,
                channel,
                types::now()?,
                |id: Id| {
                    if let std::collections::btree_map::Entry::Vacant(entry) = recognized.entry(id)
                    {
                        entry.insert(self.authority.resolve(id)?.credential);
                    }
                    Ok(recognized[&id])
                },
            )?;
            let now = types::now()?;
            ensure!(
                page.body.records.iter().all(|r| r.body.expires > now),
                "topic marker expired during verification"
            );
            attempt.verified();
            // A verified directory hint is not a message from the named author.
            for _ in &page.body.records {
                attempt.access(Direction::In, Category::Statement);
            }
            Ok(*page)
        })
    }

    /// Pass the previous page's continuation until it returns None. A missing
    /// cursor is a gap and requires a new lookup from the start.
    pub fn lookup_topic(
        &mut self,
        topic: Topic,
        channel: Address,
        after: Option<Continuation>,
    ) -> Result<Signed<Page>> {
        self.topic_read(topic, channel, Mode::Lookup(after))
    }

    /// Start from a verified snapshot or resume at a saved watch cursor.
    pub fn watch_topic(
        &mut self,
        topic: Topic,
        channel: Address,
        cursor: Address,
    ) -> Result<Watch<'_, 'a>> {
        self.topic(topic)?;
        let observation = self.authority.trace.attempt(
            Operation::Poll,
            Recipient::Directory(self.provider.id),
            Scope::Unknown,
        );
        observation.subscription(true);
        Ok(Watch {
            observation,
            client: self,
            topic,
            channel,
            cursor,
            pending: None,
        })
    }
}

/// A pull subscription. Dropping or cancelling it never changes membership,
/// topic access or any cursor saved by the application.
pub struct Watch<'c, 'a> {
    client: &'c mut DirectoryClient<'a>,
    observation: Attempt,
    topic: Topic,
    channel: Address,
    cursor: Address,
    pending: Option<Address>,
}

impl Drop for Watch<'_, '_> {
    fn drop(&mut self) {
        self.observation.subscription(false);
    }
}

impl Watch<'_, '_> {
    /// A repeated poll before acknowledgement starts at the same cursor.
    pub fn poll(&mut self) -> Result<Signed<Page>> {
        self.pending = None;
        let page = self
            .client
            .topic_read(self.topic, self.channel, Mode::Watch(self.cursor))?;
        self.pending = page.body.cursor;
        Ok(page)
    }

    /// Call only after processing the hints and verifying the source pages.
    /// Persist this return value separately from each source's own cursor.
    pub fn acknowledge(&mut self) -> Result<Address> {
        self.cursor = self
            .pending
            .take()
            .context("no verified topic page to acknowledge")?;
        Ok(self.cursor)
    }

    pub fn cancel(self) {}
}
