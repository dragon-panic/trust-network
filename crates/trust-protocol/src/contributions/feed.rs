//! Subscriber messages contain only visible positions. Neither notices
//! nor a stream-filtered page disclose the collection's high-water mark.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor(pub Address);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delivery {
    pub batch: Signed<Batch>,
    pub receipt: Signed<Receipt>,
}

impl Delivery {
    pub fn verify(&self, route: Route, stream: Option<Id>, schema: &str) -> Result<()> {
        ensure!(
            self.batch.body.route.retained_at(route)
                && stream.is_none_or(|s| s == self.batch.body.stream),
            "wrong delivery target"
        );
        self.receipt.verify(self.batch.body.route.provider)?;
        ensure!(
            self.receipt.body.batch == self.batch.reference()?,
            "unrelated batch receipt"
        );
        let owner = self.batch.issuer;
        ensure!(owner.id == route.collection.subject, "wrong log owner");
        self.batch.verify(owner)?;
        self.batch.body.validate_members(owner, schema)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Records {
    /// Some earlier material in this view has been retired.
    pub retired: bool,
    pub summaries: Vec<Address>,
    pub request: Address,
    pub schema: String,
    pub through: Cursor,
    pub next: Option<Cursor>,
    pub entries: Vec<Delivery>,
}
impl Statement for Records {
    const SCHEMA: &'static str = "ids-contributions/records/1";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notices {
    pub retired: bool,
    pub request: Address,
    pub through: Cursor,
    pub more: bool,
    pub digests: Vec<Address>,
}
impl Statement for Notices {
    const SCHEMA: &'static str = "ids-contributions/notices/1";
}

impl Records {
    pub(super) fn verify(&self, request: &Request) -> Result<()> {
        let Request::Read {
            route,
            stream,
            after,
            through,
            limit,
        } = request
        else {
            anyhow::bail!("expected records")
        };
        ensure!(
            self.request == request.digest()?
                && versioned(&self.schema)
                && (1..=MAX_PAGE).contains(limit)
                && self.entries.len() <= usize::from(*limit)
                && self.summaries.len() <= self.entries.len()
                && self
                    .summaries
                    .iter()
                    .enumerate()
                    .all(|(i, d)| !self.summaries[..i].contains(d)
                        && self.entries.iter().any(|e| e.receipt.body.batch == *d))
                && through.is_none_or(|t| t == self.through)
                && after.is_none_or(|a| (a == self.through) == self.entries.is_empty())
                && self.next.is_none_or(|n| Some(n) != *after
                    && n != self.through
                    && self.entries.len() == usize::from(*limit)),
            "invalid records page"
        );
        let mut previous = std::collections::BTreeMap::new();
        for entry in &self.entries {
            entry.verify(*route, *stream, &self.schema)?;
            ensure!(
                previous
                    .insert(entry.batch.body.stream, entry.batch.body.sequence)
                    .is_none_or(|last: u64| last.checked_add(1) == Some(entry.batch.body.sequence)),
                "invalid contribution order"
            );
        }
        Ok(())
    }
}

impl Notices {
    pub(super) fn verify(&self, request: &Request) -> Result<()> {
        let Request::Notices { after, limit, .. } = request else {
            anyhow::bail!("expected notices")
        };
        ensure!(
            self.request == request.digest()?
                && (1..=MAX_PAGE).contains(limit)
                && self.digests.len() <= usize::from(*limit)
                && (!self.more || self.digests.len() == usize::from(*limit))
                && after.map_or_else(
                    || self.digests.is_empty(),
                    |c| (self.through == c) == self.digests.is_empty()
                )
                && self
                    .digests
                    .iter()
                    .enumerate()
                    .all(|(i, d)| !self.digests[..i].contains(d)),
            "invalid contribution notices"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_notices_follow_one_stream_across_pages() -> Result<()> {
        let bytes = include_bytes!("../../../../interop/contribution_notices.json");
        let polls: [(Request, Reply); 4] = serde_json::from_slice(bytes)?;
        assert_eq!(serde_json::to_vec(&polls)?, &bytes[..bytes.len() - 1]);
        let (request, reply) = &polls[2];
        let Request::Notices {
            route,
            stream,
            after,
            ..
        } = *request
        else {
            anyhow::bail!("expected a notice request")
        };
        assert!(stream.is_some());
        let poll = |stream, after, limit| Request::Notices {
            route,
            stream,
            after,
            limit,
        };
        assert_eq!(
            request.permission(),
            Permission::Subscribe("Appended".into())
        );
        let mut previous = None;
        let mut batches = Vec::new();
        for (i, (request, reply)) in polls.iter().enumerate() {
            assert_eq!(*request, poll(stream, previous, 1));
            reply.verify(request)?;
            let Reply::Notices(page) = reply else {
                anyhow::bail!("expected signed notices")
            };
            assert!(page.body.retired);
            assert_eq!(page.body.more, i == 1);
            assert_eq!(page.body.digests.is_empty(), i == 0 || i == 3);
            batches.extend_from_slice(&page.body.digests);
            previous = Some(page.body.through);
        }
        assert_eq!(
            batches,
            [
                Address::of(b"first visible batch"),
                Address::of(b"second visible batch")
            ]
        );

        // The last nonempty page would fit a wider request. Its signature
        // still binds the original stream, starting cursor and page size.
        let other = Some(Cursor(Address::of(b"different starting point")));
        assert!(reply.verify(&poll(None, after, 1)).is_err());
        assert!(reply.verify(&poll(stream, other, 1)).is_err());
        assert!(reply.verify(&poll(stream, after, 2)).is_err());
        let mut changed = reply.clone();
        if let Reply::Notices(page) = &mut changed {
            page.body.retired = false;
        }
        assert!(changed.verify(request).is_err());
        Ok(())
    }
}
