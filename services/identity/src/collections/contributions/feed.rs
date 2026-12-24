use super::*;
use crypto::Statement;
use protocol::contributions::{Cursor, Delivery, Notices, Records};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Reader {
    pub grant: Signed<Grant>,
    pub stream: Option<Id>,
    pub closed: bool,
}

pub(super) fn validate(
    grant: &Signed<Grant>,
    owner: Credential,
    network: Credential,
    route: Route,
    now: u64,
) -> Result<()> {
    profiles::find(profiles::CONTRIBUTIONS)
        .context("missing contribution profile")?
        .verify_grant(
            grant,
            owner,
            network,
            route.provider.id,
            &route.collection.scope()?,
        )?;
    ensure!(
        grant.body.through >= now
            && grant
                .body
                .rights
                .permissions()
                .iter()
                .all(|p| matches!(p, Permission::Query(n) if n=="ReadBatches")
                    || matches!(p,Permission::Subscribe(n) if n=="Appended")),
        "expected current reader rights"
    );
    Ok(())
}

// Derive the cursor from the last visible receipt. Neither changes to
// administrative state nor another writer's batches move this boundary.
#[derive(Serialize)]
struct Seed(Route, Credential, Option<Id>, Option<Address>);
impl Statement for Seed {
    const SCHEMA: &'static str = "ids-contributions/feed-seed/1";
}

struct Visible<'a> {
    secret: Address,
    entries: Vec<&'a Accepted>,
}

impl Visible<'_> {
    fn cursor(&self, n: usize) -> Result<Cursor> {
        let last = n.checked_sub(1).map(|i| self.entries[i].receipt.body.batch);
        Ok(Cursor(Address::of(&serde_json::to_vec(&(
            self.secret,
            last,
        ))?)))
    }

    fn position(&self, token: Cursor, recent: bool) -> Result<usize> {
        let start = if recent {
            self.entries.len().saturating_sub(64)
        } else {
            0
        };
        for n in (start..=self.entries.len()).rev() {
            if self.cursor(n)? == token {
                return Ok(n);
            }
        }
        anyhow::bail!("stale contribution cursor")
    }
}

impl Log {
    pub(super) fn feed(
        &self,
        ids: &Collections<'_>,
        caller: Credential,
        owner: Credential,
        request: &Request,
        now: u64,
    ) -> Result<Reply> {
        let (stream, after, limit) = match *request {
            Request::Read {
                stream,
                after,
                limit,
                ..
            }
            | Request::Notices {
                stream,
                after,
                limit,
                ..
            } => (stream, after, limit),
            _ => anyhow::bail!("expected reader request"),
        };
        let route = request.route();
        ensure!(
            Some(route) == self.route && (1..=MAX_PAGE).contains(&limit),
            "invalid contribution page"
        );
        let permission = request.permission();
        ensure!(
            caller == owner
                || self.readers.values().any(|reader| !reader.closed
                    && reader.grant.body.network == ids.network
                    && (reader.stream.is_none() || reader.stream == stream)
                    && reader.grant.body.covers(caller.id, &permission, now)),
            "reader not authorized"
        );
        // A retirement outside the selected stream cannot invalidate a
        // subscriber cursor or change its coverage indicator.
        let epoch = match stream {
            None => self.epoch,
            Some(s) => self
                .writers
                .values()
                .find(|w| w.terms.stream == s && w.retired > 0)
                .map(|w| Address::of(&w.retired.to_be_bytes())),
        };
        let visible = Visible {
            secret: ids
                .provider
                .sign(Seed(route, caller, stream, epoch))?
                .reference()?,
            entries: self
                .entries
                .iter()
                .filter(|a| stream.is_none_or(|s| self.writers[&a.grant].terms.stream == s))
                .collect(),
        };
        let current = visible.entries.len();
        let count = usize::from(limit);
        let digest = request.digest()?;
        if let Request::Read { through, .. } = *request {
            let cutoff = through
                .map(|token| visible.position(token, true))
                .transpose()?
                .unwrap_or(current);
            // A fixed snapshot may take more than 64 entries to enumerate.
            // It expires on 65 newer visible commits beyond its cutoff.
            let start = after
                .map(|token| visible.position(token, through.is_none()))
                .transpose()?
                .unwrap_or(0);
            ensure!(start <= cutoff, "cursor beyond snapshot");
            let end = (start + count).min(cutoff);
            let entries: Vec<Delivery> = visible.entries[start..end]
                .iter()
                .map(|a| {
                    let entry = ids.load_entry(route.collection, a)?;
                    Ok(Delivery {
                        batch: entry.batch,
                        receipt: entry.receipt,
                    })
                })
                .collect::<Result<_>>()?;
            let page = Records {
                retired: epoch.is_some(),
                summaries: entries
                    .iter()
                    .map(|e| e.receipt.body.batch)
                    .filter(|d| self.summaries.contains_key(d))
                    .collect(),
                request: digest,
                schema: self.policy()?.schema.clone(),
                entries,
                through: visible.cursor(cutoff)?,
                next: if end < cutoff {
                    Some(visible.cursor(end)?)
                } else {
                    None
                },
            };
            return Ok(Reply::Read(Box::new(ids.provider.sign(page)?)));
        }
        let start = after
            .map(|token| visible.position(token, true))
            .transpose()?
            .unwrap_or(current);
        let end = (start + count).min(current);
        let page = Notices {
            retired: epoch.is_some(),
            request: digest,
            through: visible.cursor(end)?,
            more: end < current,
            digests: visible.entries[start..end]
                .iter()
                .map(|entry| entry.receipt.body.batch)
                .collect(),
        };
        Ok(Reply::Notices(Box::new(ids.provider.sign(page)?)))
    }
}

#[test]
fn snapshot_cutoff_ages_independently_of_the_page_being_read() -> Result<()> {
    let provider = Wallet::new()?;
    let route = Route {
        network: Id::new()?,
        provider: provider.credential(),
        collection: Collection::named(Id::new()?, "weather"),
        assignment: 1,
    };
    let entries = (1u64..=130)
        .map(|index| -> Result<_> {
            Ok(Accepted {
                route,
                index,
                grant: Address::of(b"grant"),
                sequence: index,
                bytes: 1,
                accepted: index,
                retry_through: index + 1,
                receipt: provider.sign(Receipt {
                    batch: Address::of(&index.to_be_bytes()),
                })?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let mut view = Visible {
        secret: Address::of(b"stream one"),
        entries: entries.iter().collect(),
    };
    let first = view.cursor(1)?;
    let cutoff = view.cursor(66)?;
    assert_eq!(view.position(cutoff, true)?, 66);
    assert!(view.position(view.cursor(65)?, true).is_err());
    assert!(view.position(first, true).is_err());
    assert_eq!(view.position(first, false)?, 1);
    view.secret = Address::of(b"other reader");
    assert!(view.position(first, false).is_err());
    Ok(())
}
