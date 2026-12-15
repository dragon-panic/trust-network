//! A caller opens one provider circuit. Peering stays behind the provider.
use crate::{Authority, RoutedChannel};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Signed, Signer};
pub use protocol::directory::{Cursor, MAX_TTL, MAX_VALUE, PAGE, Page, Record};
use protocol::{
    Pattern,
    directory::{Reply, Request},
    profiles::DIRECTORY,
};
use std::collections::BTreeMap;

pub struct DirectoryClient<'a> {
    authority: &'a Authority,
    actor: Credential,
    channel: RoutedChannel,
}

impl Authority {
    pub fn directory(
        &self,
        actor: &impl Signer,
        provider: Credential,
    ) -> Result<DirectoryClient<'_>> {
        Ok(DirectoryClient {
            authority: self,
            actor: actor.credential(),
            channel: self.channel(actor, provider, DIRECTORY)?,
        })
    }
}
impl DirectoryClient<'_> {
    pub fn publish(&mut self, record: &Signed<Record>) -> Result<Address> {
        ensure!(record.body.value.is_some(), "missing record value");
        self.submit(record, Request::Publish(record.clone()))
    }

    pub fn withdraw(&mut self, record: &Signed<Record>) -> Result<Address> {
        ensure!(record.body.value.is_none(), "withdrawal cannot publish");
        self.submit(record, Request::Withdraw(record.clone()))
    }

    fn submit(&mut self, record: &Signed<Record>, request: Request) -> Result<Address> {
        Record::verify(
            record,
            self.authority.issuer.id,
            record.body.key,
            self.actor,
            types::now()?,
        )?;
        let Reply::Applied(digest) = self.channel.call(Pattern::Command, &request)? else {
            anyhow::bail!("expected directory decision")
        };
        ensure!(
            digest == record.reference()?,
            "unrelated directory decision"
        );
        Ok(digest)
    }

    /// Each page is an independent observation. An incomplete page can
    /// contain verified results even when another part of the lookup failed.
    pub fn lookup(&mut self, key: Address, after: Option<Cursor>) -> Result<Page> {
        let Reply::Resolved(page) = self
            .channel
            .call(Pattern::Query, &Request::Lookup { key, after })?
        else {
            anyhow::bail!("expected directory page")
        };
        ensure!(
            page.key == key && page.records.len() <= PAGE,
            "wrong directory page"
        );
        let mut previous = after;
        let mut recognized = BTreeMap::new();
        for record in &page.records {
            let r = &record.body;
            ensure!(
                previous.is_none_or(|p| p < r.cursor()),
                "unordered directory page"
            );
            if let std::collections::btree_map::Entry::Vacant(entry) = recognized.entry(r.publisher)
            {
                entry.insert(self.authority.resolve(r.publisher)?.credential);
            }
            Record::verify(
                record,
                self.authority.issuer.id,
                key,
                recognized[&r.publisher],
                types::now()?,
            )?;
            previous = Some(r.cursor());
        }
        let now = types::now()?;
        ensure!(
            page.records.iter().all(|r| r.body.live(now)),
            "expired or withdrawn directory value"
        );
        ensure!(
            page.next.is_none() || (page.records.len() == PAGE && page.next == previous),
            "invalid directory continuation"
        );
        Ok(page)
    }
}
