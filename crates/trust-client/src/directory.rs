//! A caller opens one provider circuit. Peering stays behind the provider.
pub mod topic;
use crate::activity::{
    Category, Claim, Direction, Evidence as Basis, Operation, Recipient, Scope as ObservedScope,
};
use crate::{Authority, RoutedChannel};
use anyhow::{Result, ensure};
use crypto::{Address, Credential, Signed, Signer};
pub use protocol::directory::{
    Busy, Cursor, MAX_TTL, MAX_VALUE, PAGE, Page, Record, TrackerHint, TrackerReply,
    TrackerRequest, tracker_key,
};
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
    provider: Credential,
    tracker: Option<Credential>,
}

#[derive(Debug)]
pub struct Overloaded(pub Signed<Busy>);
impl std::fmt::Display for Overloaded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "tracker busy until {}", self.0.body.retry)
    }
}
impl std::error::Error for Overloaded {}

impl Authority {
    pub fn tracker(&self, actor: &impl Signer, id: crypto::Id) -> Result<DirectoryClient<'_>> {
        let profile = protocol::profiles::TRACKER;
        let provider = self.locate(id, profile)?.credential;
        Ok(DirectoryClient {
            authority: self,
            provider,
            actor: actor.credential(),
            channel: self.channel(actor, provider, profile)?,
            tracker: Some(provider),
        })
    }
    pub fn directory(
        &self,
        actor: &impl Signer,
        provider: Credential,
    ) -> Result<DirectoryClient<'_>> {
        Ok(DirectoryClient {
            authority: self,
            provider,
            actor: actor.credential(),
            channel: self.channel(actor, provider, DIRECTORY)?,
            tracker: None,
        })
    }
}
impl DirectoryClient<'_> {
    fn exchange(&mut self, pattern: Pattern, request: Request) -> Result<Reply> {
        if self.tracker.is_none() {
            return self.channel.call(pattern, &request);
        }
        let key = match &request {
            Request::Lookup { key, .. } => *key,
            Request::Publish(r) | Request::Withdraw(r) => r.body.key,
        };
        match self.tracker_call(pattern, TrackerRequest::Local(request), Some(key))? {
            TrackerReply::Local(reply) => Ok(reply),
            TrackerReply::Full => anyhow::bail!("tracker key full"),
            _ => anyhow::bail!("unexpected tracker reply"),
        }
    }

    fn tracker_call(
        &mut self,
        pattern: Pattern,
        request: TrackerRequest,
        key: Option<Address>,
    ) -> Result<TrackerReply> {
        let peer = self
            .tracker
            .ok_or_else(|| anyhow::anyhow!("expected a tracker"))?;
        let reply = self.channel.call(pattern, &request)?;
        if let TrackerReply::Busy(notice) = reply {
            Busy::check(&notice, peer, self.authority.issuer.id, key, types::now()?)?;
            return Err(Overloaded(notice).into());
        }
        Ok(reply)
    }

    pub fn health(&mut self) -> Result<()> {
        ensure!(
            matches!(
                self.tracker_call(Pattern::Query, TrackerRequest::Health, None)?,
                TrackerReply::Healthy
            ),
            "expected health reply"
        );
        Ok(())
    }

    pub fn publish(&mut self, record: &Signed<Record>) -> Result<Address> {
        ensure!(record.body.value.is_some(), "missing record value");
        self.submit(record, Request::Publish(Box::new(record.clone())))
    }

    pub fn withdraw(&mut self, record: &Signed<Record>) -> Result<Address> {
        ensure!(record.body.value.is_none(), "withdrawal cannot publish");
        self.submit(record, Request::Withdraw(Box::new(record.clone())))
    }

    fn submit(&mut self, record: &Signed<Record>, request: Request) -> Result<Address> {
        Record::verify(
            record,
            self.authority.issuer.id,
            record.body.key,
            self.actor,
            types::now()?,
        )?;
        let Reply::Applied(digest) = self.exchange(Pattern::Command, request)? else {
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
        let Reply::Resolved(page) =
            self.exchange(Pattern::Query, Request::Lookup { key, after })?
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

use protocol::public::{Evidence, History, MirrorReply, MirrorRequest, Scope};

impl DirectoryClient<'_> {
    /// A cached lookup uses this open circuit alone. Persist history before
    /// acting on the result. Missing evidence is never a withdrawal.
    pub fn discover(
        &mut self,
        scope: Scope,
        max_age: u64,
        history: &mut History,
    ) -> Result<Evidence> {
        self.mirror(scope, max_age, history, false)
    }

    pub fn replica(
        &mut self,
        scope: Scope,
        max_age: u64,
        history: &mut History,
    ) -> Result<Evidence> {
        self.mirror(scope, max_age, history, true)
    }

    fn mirror(
        &mut self,
        scope: Scope,
        max_age: u64,
        history: &mut History,
        replica: bool,
    ) -> Result<Evidence> {
        ensure!(self.tracker.is_none(), "expected record Directory");
        let request = if replica {
            MirrorRequest::Replica {
                scope: scope.clone(),
                max_age,
            }
        } else {
            MirrorRequest::Discover {
                scope: scope.clone(),
                max_age,
            }
        };
        let observed = match &scope {
            Scope::Credential(_) => ObservedScope::Persona,
            Scope::Edition(item, _) => ObservedScope::item(*item),
        };
        let recipient = Recipient::Directory(self.provider.id);
        let attempt = self
            .authority
            .trace
            .attempt(Operation::Discover, recipient, observed);
        crate::checked(&attempt, || {
            let reply: MirrorReply = attempt.call(
                &mut self.channel,
                Pattern::Query,
                &request,
                Category::Identifier,
            )?;
            let value = match reply {
                MirrorReply::Inline(e) => e,
                MirrorReply::Digest(hash) => {
                    let bundle =
                        self.authority
                            .trace
                            .attempt(Operation::Bundle, recipient, observed);
                    crate::checked(&bundle, || {
                        let MirrorReply::Inline(e) = bundle.call(
                            &mut self.channel,
                            Pattern::Query,
                            &MirrorRequest::Bundle(hash),
                            Category::Identifier,
                        )?
                        else {
                            anyhow::bail!("missing mirror evidence bundle")
                        };
                        ensure!(e.digest()? == hash, "unrelated mirror bundle");
                        bundle.verified();
                        bundle.access(Direction::In, Category::Metadata);
                        Ok(e)
                    })?
                }
                MirrorReply::Missing => anyhow::bail!("incomplete public lookup"),
            };
            history.accept(
                self.authority.issuer,
                &scope,
                &value,
                types::now()?,
                max_age,
            )?;
            attempt.verified();
            attempt.access(Direction::In, Category::Metadata);
            match &*value {
                Evidence::Credential(_) => {
                    attempt.trust(Claim::Credential, Basis::SignedObservation)
                }
                Evidence::Edition(proof) => {
                    attempt.trust(Claim::PublicStatus, Basis::SignedObservation);
                    if let Some(release) = &proof.observation.body.release {
                        attempt.access(Direction::In, Category::Record);
                        attempt.inspected(&release.pin);
                    }
                }
            }
            Ok(*value)
        })
    }

    /// Relay the original signed evidence. No publisher credential is delegated.
    pub fn seed(&mut self, evidence: Evidence) -> Result<Address> {
        ensure!(self.tracker.is_none(), "expected record Directory");
        evidence.verify(
            self.authority.issuer,
            &evidence.scope(),
            types::now()?,
            protocol::public::WINDOW,
        )?;
        let hash = evidence.digest()?;
        let MirrorReply::Digest(receipt) = self
            .channel
            .call(Pattern::Command, &MirrorRequest::Seed(Box::new(evidence)))?
        else {
            anyhow::bail!("missing mirror acknowledgement")
        };
        ensure!(receipt == hash, "wrong mirror acknowledgement");
        Ok(hash)
    }
}
