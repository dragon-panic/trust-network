//! A collection client over a selected circuit. The caller supplies the trust pins.
pub mod data;
use crate::activity::{
    Attempt, Category, Claim, Direction, Evidence, Operation, Recipient, Scope, Trace,
};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Signed};
use protocol::authorization::{Grant, RevocationReceipt, Revoke};
use protocol::resolution::{Assignment, Locator};
use protocol::resources::Data;
use protocol::resources::transfer::{Checkpoint, Package};
use protocol::resources::{
    Change, Changes, Collection, Content, Cursor, Definition, Exact, Item, MAX_PAGE, Page, Query,
    Record, Reply, Request, Snapshot, Stored, Submission, Target,
};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

// Keep the existing one-argument exchange API for local clients. A transport
// adapter takes this slot for just one synchronous exchange.
type Dispatch = Arc<Mutex<Option<(Attempt, Category)>>>;

pub struct ResourceClient<F> {
    network: Credential,
    provider: Credential,
    call: F,
    assignment: Option<Assignment>,
    trace: Trace,
    dispatch: Option<Dispatch>,
}

pub fn resource_channel<R: Read, W: Write>(
    network: Credential,
    provider: Credential,
    channel: &mut transport::Channel<R, W>,
) -> ResourceClient<impl FnMut(Request) -> Result<Reply> + '_> {
    ResourceClient::with_observer(network, provider, move |request, pending| {
        call(channel, network, request, pending)
    })
}

pub(crate) fn call<R: Read, W: Write>(
    channel: &mut transport::Channel<R, W>,
    network: Credential,
    request: Request,
    pending: Option<(Attempt, Category)>,
) -> Result<Reply> {
    match (pending, &request) {
        (Some((attempt, outgoing)), Request::Submit(submission)) => {
            let actor = channel.actor();
            attempt.circuit_actor(actor);
            channel.call_with_frames(
                request.pattern(),
                &request,
                |bytes| {
                    attempt.sent_frame(bytes, outgoing);
                    attempt.capture_note(network.id, actor, submission);
                },
                |bytes| attempt.received_frame(bytes),
            )
        }
        (Some((attempt, outgoing)), _) => {
            attempt.call(channel, request.pattern(), &request, outgoing)
        }
        (None, _) => channel.call(request.pattern(), &request),
    }
}

impl ResourceClient<()> {
    /// Supply an exchange that signals dispatch after the frame has been flushed.
    pub fn with_dispatch(
        network: Credential,
        provider: Credential,
        mut exchange: impl FnMut(Request, &dyn Fn()) -> Result<Reply>,
    ) -> ResourceClient<impl FnMut(Request) -> Result<Reply>> {
        Self::with_observer(network, provider, move |request, pending| {
            exchange(request, &|| {
                if let Some((attempt, category)) = &pending {
                    attempt.sent(Direction::Out, *category);
                }
            })
        })
    }

    pub(crate) fn with_observer(
        network: Credential,
        provider: Credential,
        mut exchange: impl FnMut(Request, Option<(Attempt, Category)>) -> Result<Reply>,
    ) -> ResourceClient<impl FnMut(Request) -> Result<Reply>> {
        let dispatch: Dispatch = Arc::default();
        let next = dispatch.clone();
        let mut client = ResourceClient::new(network, provider, move |request| {
            let pending = next.lock().ok().and_then(|mut slot| slot.take());
            exchange(request, pending)
        });
        client.dispatch = Some(dispatch);
        client
    }
}

impl<F: FnMut(Request) -> Result<Reply>> ResourceClient<F> {
    pub fn new(network: Credential, provider: Credential, call: F) -> Self {
        Self {
            network,
            provider,
            call,
            assignment: None,
            trace: Trace::default(),
            dispatch: None,
        }
    }

    /// A custom exchange supplied to `new` has no proof of dispatch. Use
    /// `resource_channel` or `with_dispatch` to observe completed writes.
    pub fn observed(mut self, trace: &Trace) -> Self {
        self.trace = trace.clone();
        self
    }

    fn exchange(
        &mut self,
        request: Request,
        attempt: &Attempt,
        category: Category,
    ) -> Result<Reply> {
        if self.trace.enabled()
            && let Some(dispatch) = &self.dispatch
            && let Ok(mut slot) = dispatch.lock()
        {
            *slot = Some((attempt.clone(), category));
        }
        (self.call)(request)
    }

    pub(crate) fn routed(mut self, assignment: Assignment) -> Self {
        self.assignment = Some(assignment);
        self
    }

    /// Pass None for a non-final backup. A destination freezes the source
    /// before the first history page is returned.
    pub fn export(
        &mut self,
        collection: Collection,
        source: &Assignment,
        destination: Option<Locator>,
    ) -> Result<Package> {
        ensure!(
            source.locator.ids == self.provider && source.collection == collection.collection,
            "wrong export provider"
        );
        let Reply::Checkpoint(checkpoint, definition) =
            (self.call)(Request::Checkpoint(collection, destination.clone()))?
        else {
            anyhow::bail!("expected export checkpoint")
        };
        Checkpoint::verify(&checkpoint, self.network, collection, source)?;
        ensure!(
            checkpoint.body.destination == destination,
            "wrong transfer destination"
        );
        let through = checkpoint.body.revision;
        let mut records = Vec::new();
        while (records.len() as u64) < through {
            let offset = records.len() as u64;
            let Reply::History(page) = (self.call)(Request::History(collection, offset, through))?
            else {
                anyhow::bail!("expected export page")
            };
            ensure!(
                page.len() == MAX_PAGE.min((through - offset) as usize),
                "wrong history page length"
            );
            records.extend(page);
        }
        let package = Package {
            definition,
            checkpoint: *checkpoint,
            backings: self.export_data(&records)?,
            records,
        };
        package.verify(self.network, collection, source)?;
        Ok(package)
    }

    /// None denotes an undefined assignment or the reserved descriptor collection.
    pub fn describe(&mut self, collection: Collection) -> Result<Option<Definition>> {
        let attempt = self.trace.attempt(
            Operation::Describe,
            Recipient::Ids(self.provider.id),
            Scope::Collection(collection.collection),
        );
        crate::checked(&attempt, || {
            let Reply::Description(definition) = self.exchange(
                Request::Describe(collection),
                &attempt,
                Category::Identifier,
            )?
            else {
                anyhow::bail!("expected collection definition")
            };
            if let Some(d) = &definition {
                ensure!(
                    d.collection == collection && collection.collection != collection.subject,
                    "wrong collection definition"
                );
                d.validate()?;
            }
            attempt.verified();
            attempt.access(Direction::In, Category::Metadata);
            Ok(definition)
        })
    }

    pub fn define(&mut self, definition: Definition) -> Result<()> {
        definition.validate()?;
        ensure!(
            matches!((self.call)(Request::Define(definition))?, Reply::Defined),
            "expected definition confirmation"
        );
        Ok(())
    }

    fn item_scope(&self, item: Item) -> Scope {
        if self.trace.enabled() {
            Scope::item(item)
        } else {
            Scope::Unknown
        }
    }

    pub fn submit(&mut self, assignment_revision: u64, record: Signed<Record>) -> Result<Exact> {
        let attempt = self.trace.attempt(
            Operation::Submit,
            Recipient::Ids(self.provider.id),
            self.item_scope(record.body.item),
        );
        let result = (|| {
            let body = &record.body;
            let expected = Record::verify(&record, record.issuer, body.item, &body.schema)?;
            attempt.checked_record(&expected, record.issuer.id, None);
            attempt.proposed(&expected);
            let request = Submission {
                provider: self.provider.id,
                assignment_revision,
                expected_revision: body.revision - 1,
                record,
            };
            let Reply::Committed(exact) = self.exchange(
                Request::Submit(Box::new(request)),
                &attempt,
                Category::Record,
            )?
            else {
                anyhow::bail!("expected a record reference")
            };
            ensure!(exact == expected, "unrelated commit");
            attempt.verified();
            Ok(exact)
        })();
        match &result {
            Ok(exact) => {
                attempt.access(Direction::In, Category::Metadata);
                if attempt.was_sent() {
                    attempt.trust(Claim::Record, Evidence::CircuitReply);
                }
                attempt.accepted(exact);
            }
            Err(error) => crate::failed(&attempt, error),
        }
        result
    }

    fn check(&self, stored: &Stored, item: Item, schema: &str) -> Result<Exact> {
        let exact = if let Some(assignment) = &self.assignment {
            stored.verify_at(self.network, assignment, item, schema)?
        } else {
            stored.verify(self.network, self.provider, item, schema)?
        };
        ensure!(
            stored.record.body.content != Content::Removed,
            "item removed"
        );
        Ok(exact)
    }

    pub fn read(&mut self, item: Item, schema: &str) -> Result<Stored> {
        self.inspect(item, Some(schema))
    }

    /// Inspect an unknown item or require a specific schema when following a link.
    pub fn inspect(&mut self, item: Item, expected: Option<&str>) -> Result<Stored> {
        Ok(self.item(item, expected)?.0)
    }
    fn item(
        &mut self,
        item: Item,
        expected: Option<&str>,
    ) -> Result<(Stored, Data, Option<Box<protocol::directory::TrackerHint>>)> {
        let attempt = self.trace.attempt(
            Operation::Read,
            Recipient::Ids(self.provider.id),
            self.item_scope(item),
        );
        crate::checked(&attempt, || {
            let Reply::Item {
                metadata: stored,
                data,
                tracker_v1,
            } = self.exchange(Request::Read(item), &attempt, Category::Identifier)?
            else {
                anyhow::bail!("expected an item")
            };
            let exact = self.check(
                &stored,
                item,
                expected.unwrap_or(&stored.record.body.schema),
            )?;
            let pinned = stored.record.body.content.manifest().is_some();
            ensure!(
                !pinned || data == Data::ByteStream,
                "opaque link for pinned manifest"
            );
            ensure!(
                tracker_v1.is_none() || pinned || matches!(data, Data::ArchiveLink { .. }),
                "unexpected tracker on byte stream"
            );
            attempt.verified();
            attempt.checked_record(
                &exact,
                stored.record.issuer.id,
                Some(stored.receipt.issuer.id),
            );
            attempt.access(Direction::In, Category::Record);
            attempt.trust(Claim::Record, Evidence::OwnerSignature);
            attempt.trust(Claim::Record, Evidence::Acceptance);
            attempt.inspected(&exact);
            Ok((*stored, data, tracker_v1))
        })
    }

    /// Request just the document committed to by this signed item.
    pub fn schema(
        &mut self,
        stored: &Stored,
    ) -> Result<Signed<protocol::resources::schema::Schema>> {
        let body = &stored.record.body;
        self.check(stored, body.item, &body.schema)?;
        let Reply::Schema(doc) = (self.call)(Request::Schema(body.item))? else {
            anyhow::bail!("expected schema")
        };
        protocol::resources::schema::Schema::check(&doc, body)?;
        Ok(*doc)
    }

    pub fn list(&mut self, query: Query) -> Result<Page> {
        let attempt = self.trace.attempt(
            Operation::List,
            Recipient::Ids(self.provider.id),
            Scope::Collection(query.collection.collection),
        );
        crate::checked(&attempt, || {
            ensure!((1..=MAX_PAGE).contains(&query.limit), "invalid page limit");
            let Reply::Page(page) =
                self.exchange(Request::List(query.clone()), &attempt, Category::Identifier)?
            else {
                anyhow::bail!("expected an item page")
            };
            self.check_page(&page, &query)?;
            attempt.verified();
            attempt.access(Direction::In, Category::Metadata);
            if !page.records.is_empty() {
                attempt.trust(Claim::Record, Evidence::Acceptance);
                attempt.access(Direction::In, Category::Record);
            }
            Ok(page)
        })
    }

    fn check_page(&self, page: &Page, query: &Query) -> Result<()> {
        ensure!(page.records.len() <= query.limit, "oversized page");
        let mut previous: Option<Address> = query.after;
        for stored in &page.records {
            let body = &stored.record.body;
            ensure!(
                query
                    .linked_to
                    .is_none_or(|item| body.content.links().any(|(_, link)| link.item() == item)),
                "unrelated extension"
            );
            self.check(
                stored,
                query.collection.item(body.item.key),
                query.schema.as_deref().unwrap_or(&body.schema),
            )?;
            ensure!(
                previous.is_none_or(|key| key < body.item.key),
                "out-of-order page"
            );
            previous = Some(body.item.key);
        }
        ensure!(
            page.next.is_none() || (page.records.len() == query.limit && page.next == previous),
            "invalid continuation"
        );
        Ok(())
    }

    pub fn grant(&mut self, target: Target, grant: Signed<Grant>) -> Result<Address> {
        let reference = grant.reference()?;
        ensure!(
            grant.body.network == self.network
                && grant.body.service == self.provider.id
                && grant.body.scope == target.scope()?
                && grant.body.profile == "ids/2"
                && grant.issuer.id == target.collection().subject,
            "wrong resource grant"
        );
        let item_read = matches!(target, Target::Item(_))
            && matches!(&grant.body.rights, protocol::authorization::Rights::Direct(rights)
                if rights.as_slice() == [target.read()]);
        let (reader, through) = (grant.body.subject.identity()?, grant.body.through);
        let attempt = self.feed_attempt(Operation::Grant, target);
        crate::checked(&attempt, || {
            ensure!(
                matches!(self.exchange(Request::Grant(target,Box::new(grant)),&attempt,Category::Statement)?,
                Reply::Granted(id) if id==reference),
                "unrelated grant confirmation"
            );
            attempt.verified();
            attempt.access(Direction::In, Category::Identifier);
            if item_read {
                attempt.item_read_grant(reference, reader, through);
            }
            Ok(reference)
        })
    }

    pub fn withdraw(
        &mut self,
        collection: Collection,
        claim: Signed<Revoke>,
    ) -> Result<Signed<RevocationReceipt>> {
        let reference = claim.body.grant;
        ensure!(
            claim.issuer.id == collection.subject,
            "wrong withdrawal signer"
        );
        let attempt = self.feed_attempt(Operation::Revoke, Target::Collection(collection));
        crate::checked(&attempt, || {
            let Reply::Withdrawn(receipt) = self.exchange(
                Request::Withdraw(collection, claim),
                &attempt,
                Category::Statement,
            )?
            else {
                anyhow::bail!("expected signed withdrawal confirmation")
            };
            RevocationReceipt::verify(&receipt, self.provider, "ids/2", reference)?;
            attempt.verified();
            attempt.withdrawn(reference);
            attempt.access(Direction::In, Category::Receipt);
            Ok(receipt)
        })
    }

    pub(crate) fn feed_attempt(&self, operation: Operation, target: Target) -> Attempt {
        let scope = match target {
            Target::Item(item) => self.item_scope(item),
            _ => Scope::Collection(target.collection().collection),
        };
        self.trace
            .attempt(operation, Recipient::Ids(self.provider.id), scope)
    }

    /// A notification-only snapshot has a cursor and no page.
    pub fn snapshot(&mut self, target: Target) -> Result<Snapshot> {
        let attempt = self.feed_attempt(Operation::Snapshot, target);
        crate::checked(&attempt, || {
            let Reply::Snapshot(snapshot) =
                self.exchange(Request::Snapshot(target), &attempt, Category::Identifier)?
            else {
                anyhow::bail!("expected a snapshot")
            };
            if let Some(page) = &snapshot.page {
                self.check_snapshot_page(target, page, None)?;
            }
            attempt.verified();
            attempt.access(
                Direction::In,
                if snapshot.page.is_some() {
                    Category::Record
                } else {
                    Category::Metadata
                },
            );
            Ok(snapshot)
        })
    }

    fn check_snapshot_page(
        &self,
        target: Target,
        page: &Page,
        after: Option<Address>,
    ) -> Result<()> {
        ensure!(
            page.records.iter().all(|r| target.matches(&r.record.body)),
            "unrelated snapshot item"
        );
        self.check_page(
            page,
            &Query {
                linked_to: None,
                collection: target.collection(),
                after,
                limit: MAX_PAGE,
                schema: None,
            },
        )
    }

    pub fn continue_snapshot(
        &mut self,
        target: Target,
        cursor: Cursor,
        after: Address,
    ) -> Result<Page> {
        let attempt = self.feed_attempt(Operation::Continue, target);
        crate::checked(&attempt, || {
            let Reply::Snapshot(snapshot) = self.exchange(
                Request::Continue(target, cursor, after),
                &attempt,
                Category::Identifier,
            )?
            else {
                anyhow::bail!("expected a snapshot page")
            };
            ensure!(snapshot.cursor == cursor, "snapshot changed");
            let Some(page) = snapshot.page else {
                anyhow::bail!("missing snapshot page")
            };
            self.check_snapshot_page(target, &page, Some(after))?;
            attempt.verified();
            attempt.access(Direction::In, Category::Record);
            Ok(page)
        })
    }

    /// Retry with the previous cursor until the batch is durably processed.
    pub fn poll(&mut self, target: Target, cursor: Cursor) -> Result<Changes> {
        let attempt = self.feed_attempt(Operation::Poll, target);
        crate::checked(&attempt, || {
            let Reply::Changes(batch) = self.exchange(
                Request::Poll(target, cursor),
                &attempt,
                Category::Identifier,
            )?
            else {
                anyhow::bail!("expected change notices")
            };
            ensure!(
                batch.notices.len() <= MAX_PAGE
                    && batch.notices.is_empty() == (batch.cursor == cursor),
                "invalid change batch"
            );
            let mut seen = std::collections::BTreeMap::<Address, u64>::new();
            for notice in &batch.notices {
                ensure!(
                    target.contains(notice.item)
                        && notice.revision > 0
                        && (notice.change == Change::Created) == (notice.revision == 1),
                    "invalid change notice"
                );
                let filtered = matches!(
                    target,
                    Target::Filter {
                        linked_to: Some(_),
                        ..
                    }
                );
                ensure!(
                    notice.change != Change::Left || filtered,
                    "unexpected filter departure"
                );
                if let Some(last) = seen.insert(notice.item.key, notice.revision) {
                    ensure!(
                        last.checked_add(1) == Some(notice.revision)
                            || (filtered && notice.revision > last),
                        "out-of-order change"
                    );
                }
            }
            attempt.verified();
            attempt.access(Direction::In, Category::Metadata);
            Ok(batch)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::{Capture, Detail, Outcome, Source};
    use crypto::Wallet;

    #[test]
    fn only_matching_provider_answers_link_an_item_grant_to_withdrawal() -> Result<()> {
        use protocol::authorization::Rights;
        let owner = Wallet::new()?;
        let provider = Wallet::new()?;
        let network = Wallet::new()?.credential();
        let collection = Collection::named(owner.id(), "letters");
        let target = Target::Item(collection.item(Address::of(b"Friday")));
        let reader = crypto::Id::new()?;
        let grant = owner.sign(Grant {
            issuance: crypto::Id::new()?,
            network,
            subject: reader.into(),
            service: provider.id(),
            profile: "ids/2".into(),
            scope: target.scope()?,
            rights: Rights::Direct(vec![target.read()]),
            through: 100,
        })?;
        let reference = grant.reference()?;
        let revoke = owner.sign(Revoke { grant: reference })?;
        let other = Address::of(b"other grant");
        let capture = Capture::new(Source::Cli, 64);
        let trace = capture.action(None, Operation::Grant, Some(network.id), Some(owner.id()));
        let mut answers = [other, reference, other, reference].into_iter();
        let mut client =
            ResourceClient::with_dispatch(network, provider.credential(), |request, sent| {
                sent();
                let id = answers.next().unwrap();
                Ok(match request {
                    Request::Grant(..) => Reply::Granted(id),
                    Request::Withdraw(..) => {
                        Reply::Withdrawn(RevocationReceipt::sign(&provider, "ids/2", id)?)
                    }
                    _ => panic!("unexpected request"),
                })
            })
            .observed(&trace);
        assert!(client.grant(target, grant.clone()).is_err());
        assert_eq!(client.grant(target, grant)?, reference);
        assert!(client.withdraw(collection, revoke.clone()).is_err());
        client.withdraw(collection, revoke)?;
        let tag = Address::of(format!("activity/grant/1/{reference}").as_bytes());
        let confirmations: Vec<_> = capture
            .snapshot()
            .events
            .into_iter()
            .filter_map(|e| match e.detail {
                Detail::ItemReadGrant { .. } | Detail::GrantWithdrawn { .. } => Some(e.detail),
                _ => None,
            })
            .collect();
        assert_eq!(
            confirmations,
            [
                Detail::ItemReadGrant {
                    link: tag,
                    reader,
                    through: 100
                },
                Detail::GrantWithdrawn { link: tag },
            ]
        );
        Ok(())
    }

    #[test]
    fn only_a_matching_reference_counts_as_an_accepted_submission() -> Result<()> {
        let owner = Wallet::new()?;
        let ids = Wallet::new()?.credential();
        let network = Wallet::new()?.credential();
        let item = Collection::named(owner.id(), "letters").item(Address::of(b"Friday"));
        let signed = owner.sign(Record {
            item,
            schema: "letter/text/1".into(),
            revision: 2,
            content: Content::Value(b"private letter".to_vec()),
        })?;
        let exact = Record::verify(&signed, owner.credential(), item, &signed.body.schema)?;
        let capture = Capture::new(Source::Cli, 64);
        let trace = capture.action(None, Operation::Put, Some(network.id), Some(owner.id()));
        let mut responses = 0;
        let mut client = ResourceClient::with_dispatch(network, ids, |request, sent| {
            assert!(matches!(request, Request::Submit(_)));
            sent();
            responses += 1;
            match responses {
                1 => Err(transport::Refusal::new("sensitive diagnostic".into()).into()),
                2 => Ok(Reply::Committed(Exact {
                    revision: 3,
                    ..exact.clone()
                })),
                3 => Ok(Reply::Committed(exact.clone())),
                _ => panic!("unexpected request"),
            }
        })
        .observed(&trace);
        let mut invalid = signed.clone();
        invalid.body.revision += 1;
        assert!(client.submit(1, invalid).is_err());
        assert!(client.submit(1, signed.clone()).is_err());
        assert!(client.submit(1, signed.clone()).is_err());
        assert_eq!(client.submit(1, signed)?, exact);
        let snapshot = capture.snapshot();
        let mut outcomes = Vec::new();
        let mut proposed = None;
        let mut sends = 0;
        for e in snapshot
            .events
            .iter()
            .filter(|e| e.operation == Operation::Submit)
        {
            assert_eq!(e.recipient, Recipient::Ids(ids.id));
            assert_eq!(e.scope, Scope::item(item));
            match e.detail {
                Detail::Proposed { revision, digest } => {
                    assert_eq!((revision, digest), (exact.revision, exact.digest));
                    proposed = e.attempt;
                }
                Detail::Sent { .. } => {
                    assert_eq!(proposed.take(), e.attempt);
                    sends += 1;
                }
                Detail::Outcome(_) | Detail::Accepted { .. } => outcomes.push(e.detail),
                _ => {}
            }
        }
        assert_eq!(sends, 3);
        assert_eq!(
            outcomes,
            [
                Detail::Outcome(Outcome::LocalFailure),
                Detail::Outcome(Outcome::Refused),
                Detail::Outcome(Outcome::Unknown),
                Detail::Accepted {
                    revision: 2,
                    digest: exact.digest
                },
            ]
        );
        let wire = String::from_utf8(snapshot.encode()?)?;
        assert!(!wire.contains("sensitive diagnostic"));
        assert!(!wire.contains(&serde_json::to_string(&item.key)?));
        assert!(!wire.contains(&serde_json::to_string(b"private letter")?));
        Ok(())
    }
}
