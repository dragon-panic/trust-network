//! A collection client over a selected circuit. The caller supplies the trust pins.
pub mod data;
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

pub struct ResourceClient<F> {
    network: Credential,
    provider: Credential,
    call: F,
    assignment: Option<Assignment>,
}

pub fn resource_channel<R: Read, W: Write>(
    network: Credential,
    provider: Credential,
    channel: &mut transport::Channel<R, W>,
) -> ResourceClient<impl FnMut(Request) -> Result<Reply> + '_> {
    ResourceClient::new(network, provider, |request| {
        channel.call(request.pattern(), &request)
    })
}

impl<F: FnMut(Request) -> Result<Reply>> ResourceClient<F> {
    pub fn new(network: Credential, provider: Credential, call: F) -> Self {
        Self {
            network,
            provider,
            call,
            assignment: None,
        }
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
        let Reply::Description(definition) = (self.call)(Request::Describe(collection))? else {
            anyhow::bail!("expected collection definition")
        };
        if let Some(d) = &definition {
            ensure!(
                d.collection == collection && collection.collection != collection.subject,
                "wrong collection definition"
            );
            d.validate()?;
        }
        Ok(definition)
    }

    pub fn define(&mut self, definition: Definition) -> Result<()> {
        definition.validate()?;
        ensure!(
            matches!((self.call)(Request::Define(definition))?, Reply::Defined),
            "expected definition confirmation"
        );
        Ok(())
    }

    pub fn submit(&mut self, assignment_revision: u64, record: Signed<Record>) -> Result<Exact> {
        let body = &record.body;
        let expected = Record::verify(&record, record.issuer, body.item, &body.schema)?;
        let request = Submission {
            provider: self.provider.id,
            assignment_revision,
            expected_revision: body.revision - 1,
            record,
        };
        let Reply::Committed(exact) = (self.call)(Request::Submit(Box::new(request)))? else {
            anyhow::bail!("expected a record reference")
        };
        ensure!(exact == expected, "unrelated commit");
        Ok(exact)
    }

    fn check(&self, stored: &Stored, item: Item, schema: &str) -> Result<()> {
        if let Some(assignment) = &self.assignment {
            stored.verify_at(self.network, assignment, item, schema)?;
        } else {
            stored.verify(self.network, self.provider, item, schema)?;
        }
        ensure!(
            stored.record.body.content != Content::Removed,
            "item removed"
        );
        Ok(())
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
        let Reply::Item {
            metadata: stored,
            data,
            tracker_v1,
        } = (self.call)(Request::Read(item))?
        else {
            anyhow::bail!("expected an item")
        };
        self.check(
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
        Ok((*stored, data, tracker_v1))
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
        ensure!((1..=MAX_PAGE).contains(&query.limit), "invalid page limit");
        let Reply::Page(page) = (self.call)(Request::List(query.clone()))? else {
            anyhow::bail!("expected an item page")
        };
        self.check_page(&page, &query)?;
        Ok(page)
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
            grant.body.service == self.provider.id
                && grant.body.scope == target.scope()?
                && grant.body.profile == "ids/2"
                && grant.issuer.id == target.collection().subject,
            "wrong resource grant"
        );
        ensure!(
            matches!((self.call)(Request::Grant(target, Box::new(grant)))?,
            Reply::Granted(id) if id == reference),
            "unrelated grant confirmation"
        );
        Ok(reference)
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
        let Reply::Withdrawn(receipt) = (self.call)(Request::Withdraw(collection, claim))? else {
            anyhow::bail!("expected signed withdrawal confirmation")
        };
        RevocationReceipt::verify(&receipt, self.provider, "ids/2", reference)?;
        Ok(receipt)
    }

    /// A notification-only snapshot has a cursor and no page.
    pub fn snapshot(&mut self, target: Target) -> Result<Snapshot> {
        let Reply::Snapshot(snapshot) = (self.call)(Request::Snapshot(target))? else {
            anyhow::bail!("expected a snapshot")
        };
        if let Some(page) = &snapshot.page {
            self.check_snapshot_page(target, page, None)?;
        }
        Ok(snapshot)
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
        let Reply::Snapshot(snapshot) = (self.call)(Request::Continue(target, cursor, after))?
        else {
            anyhow::bail!("expected a snapshot page")
        };
        ensure!(snapshot.cursor == cursor, "snapshot changed");
        let Some(page) = snapshot.page else {
            anyhow::bail!("missing snapshot page")
        };
        self.check_snapshot_page(target, &page, Some(after))?;
        Ok(page)
    }

    /// Retry with the previous cursor until the batch is durably processed.
    pub fn poll(&mut self, target: Target, cursor: Cursor) -> Result<Changes> {
        let Reply::Changes(batch) = (self.call)(Request::Poll(target, cursor))? else {
            anyhow::bail!("expected change notices")
        };
        ensure!(
            batch.notices.len() <= MAX_PAGE && batch.notices.is_empty() == (batch.cursor == cursor),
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
        Ok(batch)
    }
}
