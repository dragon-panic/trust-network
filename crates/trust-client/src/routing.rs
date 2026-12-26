//! Local destination selection followed by a fresh, authenticated IRS lookup.
mod channel;
use crate::activity::{Category, Direction, Operation, Recipient, Scope, Trace};
use crate::{Authority, ConnectionMethod, ResourceClient, RoutedChannel};
use anyhow::{Context, Result, ensure};
use crypto::{Address, Credential, Id, Signed, Signer};
use protocol::{
    Pattern,
    authorization::CircuitLimit,
    contributions, profiles,
    resolution::{Assignment, Lookup, Resolution},
    resources::{
        Collection, Content, Definition, Exact, Item, Record, Reply, Request, Snapshot, Target,
    },
};
use std::collections::BTreeMap;

/// The caller groups known definitions locally. Owners can rediscover IDs via Authority::assignments.
#[derive(Default)]
pub struct Catalog {
    entries: BTreeMap<Collection, (Definition, String)>,
    defaults: BTreeMap<(Id, String), Collection>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Destination {
    Selected(Collection),
    Choose(Vec<Collection>),
}

impl Catalog {
    pub fn add(&mut self, definition: Definition, group: &str) -> Result<()> {
        definition.validate()?;
        ensure!(
            !group.is_empty() && !self.entries.contains_key(&definition.collection),
            "invalid group or duplicate collection"
        );
        self.entries
            .insert(definition.collection, (definition, group.into()));
        Ok(())
    }

    /// Expand a group or schema into an explicit list before requesting assignments.
    pub fn select(
        &self,
        subject: Id,
        group: Option<&str>,
        schema: Option<&str>,
    ) -> Vec<Collection> {
        self.entries
            .iter()
            .filter_map(|(collection, (def, domain))| {
                (collection.subject == subject
                    && group.is_none_or(|g| g == domain)
                    && schema.is_none_or(|s| def.schemas.iter().any(|accepted| accepted == s)))
                .then_some(*collection)
            })
            .collect()
    }

    pub fn set_default(&mut self, collection: Collection, schema: &str) -> Result<()> {
        self.destination(collection.subject, schema, Some(collection))?;
        self.defaults
            .insert((collection.subject, schema.to_owned()), collection);
        Ok(())
    }

    pub fn destination(
        &self,
        subject: Id,
        schema: &str,
        explicit: Option<Collection>,
    ) -> Result<Destination> {
        let candidates = self.select(subject, None, Some(schema));
        if let Some(chosen) =
            explicit.or_else(|| self.defaults.get(&(subject, schema.into())).copied())
        {
            ensure!(
                candidates.contains(&chosen),
                "destination does not accept this schema"
            );
            return Ok(Destination::Selected(chosen));
        }
        match candidates.as_slice() {
            [] => anyhow::bail!("no collection for this schema"),
            [one] => Ok(Destination::Selected(*one)),
            _ => Ok(Destination::Choose(candidates)),
        }
    }
}

pub struct RoutedCollection {
    lookup: Lookup,
    resolution: Signed<Resolution>,
    channel: RoutedChannel,
    trace: Trace,
}

/// A restricted session bound to one assignment. Persist a signed mutation
/// before calling and retry that same request if the outcome is unknown.
pub struct RoutedContributions {
    route: contributions::Route,
    channel: RoutedChannel,
    trace: Trace,
}

impl RoutedContributions {
    pub fn route(&self) -> contributions::Route {
        self.route
    }

    /// Verify the provider's reply against the exact request before returning it.
    pub fn call(&mut self, request: contributions::Request) -> Result<contributions::Reply> {
        ensure!(request.route() == self.route, "wrong contribution route");
        let operation =
            Operation::contribution(request.operation()).context("unknown operation")?;
        let attempt = self.trace.attempt(
            operation,
            Recipient::Contributions(self.route.provider.id),
            Scope::Collection(self.route.collection.collection),
        );
        let (outgoing, incoming) = match request {
            contributions::Request::Change(_) => (Category::Statement, Category::Receipt),
            contributions::Request::Append(_) => (Category::Record, Category::Receipt),
            contributions::Request::Notices { .. } => (Category::Identifier, Category::Metadata),
            contributions::Request::Read { .. } | contributions::Request::History { .. } => {
                (Category::Identifier, Category::Record)
            }
        };
        crate::checked(&attempt, || {
            let reply: contributions::Reply =
                attempt.call(&mut self.channel, request.pattern(), &request, outgoing)?;
            reply.verify(&request)?;
            attempt.verified();
            attempt.access(Direction::In, incoming);
            Ok(reply)
        })
    }
}

impl RoutedCollection {
    pub fn resolution(&self) -> &Signed<Resolution> {
        &self.resolution
    }
    pub fn revision(&self) -> u64 {
        self.resolution
            .body
            .assignment
            .as_ref()
            .expect("verified assignment")
            .revision
    }

    /// The circuit stays pinned to one host and one addressed collection.
    pub fn client(&mut self) -> ResourceClient<impl FnMut(Request) -> Result<Reply> + '_> {
        let network = self.resolution.issuer;
        let assignment = self
            .resolution
            .body
            .assignment
            .clone()
            .expect("verified assignment");
        let provider = assignment.locator.ids;
        let trace = self.trace.clone();
        ResourceClient::with_observer(network, provider, move |request, pending| {
            let collection = request.collection();
            ensure!(
                collection.subject == self.lookup.subject
                    && Some(collection.collection) == self.lookup.collection,
                "request outside selected collection"
            );
            if let Some((attempt, _)) = &pending
                && let Some(verified) = &self.resolution.body.assignment
            {
                attempt.routed(collection.subject, verified);
            }
            crate::resources::call(&mut self.channel, network, request, pending)
        })
        .routed(assignment)
        .observed(&trace)
    }
}

pub struct Source {
    pub target: Target,
    /// An error is an incomplete source. An empty page is a successful result.
    pub result: Result<Snapshot>,
}

fn assignment(resolution: &Resolution, expected: Option<Credential>) -> Result<&Assignment> {
    let assignment = resolution
        .assignment
        .as_ref()
        .context("missing assignment")?;
    ensure!(
        expected.is_none_or(|pin| pin == assignment.locator.ids),
        "assignment differs from preferred provider"
    );
    Ok(assignment)
}

fn limited_scope(profile: &str, target: Target, limit: &CircuitLimit) -> Result<Scope> {
    ensure!(limit.supported(profile), "unsupported IDS circuit limit");
    let (selected, scope) = match target {
        Target::Item(item) => (item.scope()?, Scope::item(item)),
        _ => (
            target.collection().scope()?,
            Scope::Collection(target.collection().collection),
        ),
    };
    ensure!(
        limit
            .capabilities
            .iter()
            .all(|(_, scope)| *scope == selected),
        "circuit limit outside selected target"
    );
    Ok(scope)
}

impl Authority {
    /// Resolve exactly one collection, then retain only the assigned
    /// IDS channel with a confirmed Read limit on the requested item.
    pub fn open_item_read(&self, actor: &impl Signer, item: Item) -> Result<RoutedCollection> {
        self.open_limited_target(actor, Target::Item(item), None, &CircuitLimit::item(item)?)
    }

    /// Resolve only the selected collection at the IRS, check the provider
    /// pin, then require the IDS to confirm the exact limit, even when empty.
    pub fn open_limited_collection(
        &self,
        actor: &impl Signer,
        collection: Collection,
        expected: Option<Credential>,
        limit: &CircuitLimit,
    ) -> Result<RoutedCollection> {
        self.open_limited_target(actor, Target::Collection(collection), expected, limit)
    }

    /// Verify even opaque item scopes against the concrete target before
    /// sending a lookup or opening a connection to its assigned provider.
    pub fn open_limited_target(
        &self,
        actor: &impl Signer,
        target: Target,
        expected: Option<Credential>,
        limit: &CircuitLimit,
    ) -> Result<RoutedCollection> {
        self.open_checked(actor, target, expected, limit, |_, _, _| Ok(()))
    }

    /// Recheck host policy before the lookup and at the verified destination
    /// before opening the assigned service circuit.
    pub fn open_checked(
        &self,
        actor: &impl Signer,
        target: Target,
        expected: Option<Credential>,
        limit: &CircuitLimit,
        mut approve: impl FnMut(Credential, &'static str, &CircuitLimit) -> Result<()>,
    ) -> Result<RoutedCollection> {
        let scope = limited_scope(profiles::IDS, target, limit)?;
        let (lookup, resolution) = self.limited_lookup(actor, target.collection(), &mut approve)?;
        let locator = &assignment(&resolution.body, expected)?.locator;
        approve(locator.ids, profiles::IDS, limit)?;
        let channel = self.introduce(
            actor,
            locator.ids,
            profiles::IDS,
            Some((limit, scope)),
            || self.assigned(locator)?.open(),
        )?;
        Ok(RoutedCollection {
            lookup,
            resolution,
            channel,
            trace: self.trace.clone(),
        })
    }

    fn limited_lookup(
        &self,
        actor: &impl Signer,
        collection: Collection,
        approve: impl FnOnce(Credential, &'static str, &CircuitLimit) -> Result<()>,
    ) -> Result<(Lookup, Signed<Resolution>)> {
        let lookup = Lookup::new(collection.subject, Some(collection.collection))?;
        let lookup_limit = CircuitLimit::lookup(collection)?;
        approve(self.issuer, profiles::IRS, &lookup_limit)?;
        let mut irs = self.introduce(
            actor,
            self.issuer,
            profiles::IRS,
            Some((&lookup_limit, Scope::Collection(collection.collection))),
            || self.open(),
        )?;
        let resolution = self.resolve_with(&lookup, |attempt| {
            attempt.call(&mut irs, Pattern::Query, &lookup, Category::Identifier)
        })?;
        Ok((lookup, resolution))
    }

    /// Check every candidate's private assignment before disclosing the member
    /// to one group provider. The response belongs only to this fresh request.
    pub fn group(
        &self,
        actor: &impl Signer,
        expected: Credential,
        request: &protocol::group::Request,
    ) -> Result<protocol::group::Reply> {
        use protocol::group::{self, Reply, Request};
        let policy = self.policy()?;
        ensure!(
            matches!(policy, crate::Policy::Local(_)),
            "local IDS required"
        );
        let limit = request.limit()?;
        let groups = request.groups()?;
        let mut destination = None;
        let mut signer = None;
        for &id in &groups {
            let (_, resolution) =
                self.limited_lookup(actor, group::collection(id), |_, _, _| Ok(()))?;
            let assignment = assignment(&resolution.body, Some(expected))?;
            ensure!(assignment.revision == 1, "group handoff unavailable");
            let method = ConnectionMethod::decode(&assignment.locator.access_point)?;
            ensure!(
                destination.as_ref().is_none_or(|d| *d == method),
                "different group providers"
            );
            destination = Some(method);
            signer = Some(resolution.body.credential);
            if let Request::Apply(change) = request {
                change.verify(resolution.body.credential)?;
                ensure!(
                    change.body.network == self.issuer
                        && change.body.provider == expected
                        && change.body.actor == actor.id(),
                    "wrong group change"
                );
            }
        }
        let profile = profiles::GROUP;
        let method = destination.context("missing group")?;
        let mut channel = self.introduce(
            actor,
            expected,
            profile,
            Some((&limit, Scope::Session)),
            || policy.open(expected, profile, &method, self.delivery),
        )?;
        let reply = channel.call(request.permission().pattern(), request)?;
        let matches = match (request, &reply) {
            (Request::Apply(change), Reply::Applied(reference)) => {
                change.reference()? == *reference
            }
            (Request::Check { .. } | Request::CheckGroups { .. }, Reply::Eligible(answers)) => {
                answers.len() == groups.len()
            }
            (Request::Roster { .. }, Reply::Roster { members, .. }) => {
                members.len() <= group::MAX_MEMBERS && members.windows(2).all(|w| w[0] < w[1])
            }
            (Request::Changes { group, after }, Reply::Changes(changes)) => {
                ensure!(changes.len() <= group::MAX_PAGE, "oversized group page");
                let mut previous = *after;
                for change in changes {
                    change.verify(signer.context("missing group signer")?)?;
                    let body = &change.body;
                    ensure!(
                        change.issuer.id == *group
                            && body.group == *group
                            && body.provider == expected
                            && body.network == self.issuer
                            && previous.checked_add(1) == Some(body.revision),
                        "wrong roster history"
                    );
                    previous = body.revision;
                }
                true
            }
            _ => false,
        };
        ensure!(matches, "unrelated group reply");
        Ok(reply)
    }

    /// Resolve one collection and require the assigned local IDS to confirm
    /// the contribution profile and its exact limits before any submission.
    pub fn open_contributions(
        &self,
        actor: &impl Signer,
        collection: Collection,
        expected: Option<Credential>,
        limit: &CircuitLimit,
    ) -> Result<RoutedContributions> {
        let profile = profiles::CONTRIBUTIONS;
        let scope = limited_scope(profile, Target::Collection(collection), limit)?;
        let policy = self.policy()?;
        ensure!(
            matches!(policy, crate::Policy::Local(_)),
            "local IDS required"
        );
        let (_, resolution) = self.limited_lookup(actor, collection, |_, _, _| Ok(()))?;
        let assignment = assignment(&resolution.body, expected)?;
        let locator = &assignment.locator;
        let channel = self.introduce(actor, locator.ids, profile, Some((limit, scope)), || {
            let method = ConnectionMethod::decode(&locator.access_point)?;
            policy.open(locator.ids, profile, &method, self.delivery)
        })?;
        Ok(RoutedContributions {
            route: contributions::Route {
                network: self.issuer.id,
                collection,
                provider: locator.ids,
                assignment: assignment.revision,
            },
            channel,
            trace: self.trace.clone(),
        })
    }

    pub fn open_collection(
        &self,
        actor: &impl Signer,
        collection: Collection,
    ) -> Result<RoutedCollection> {
        self.open_collection_at(actor, collection, None)
    }

    /// Enforce an optional provider pin against the same fresh lookup used
    /// for the introduction. Never contact a substitute on mismatch.
    pub fn open_collection_at(
        &self,
        actor: &impl Signer,
        collection: Collection,
        expected: Option<Credential>,
    ) -> Result<RoutedCollection> {
        let lookup = Lookup::new(collection.subject, Some(collection.collection))?;
        let resolution = self.private_lookup(actor, &lookup)?;
        let assignment = assignment(&resolution.body, expected)?;
        let locator = &assignment.locator;
        let channel = self.introduce(actor, locator.ids, profiles::IDS, None, || {
            self.assigned(locator)?.open()
        })?;
        Ok(RoutedCollection {
            lookup,
            resolution,
            channel,
            trace: self.trace.clone(),
        })
    }

    /// Start each requested source independently. A continuation uses that
    /// source's target and cursor, even after another source becomes available.
    pub fn snapshots(
        &self,
        actor: &impl Signer,
        targets: impl IntoIterator<Item = Target>,
    ) -> Vec<Source> {
        targets
            .into_iter()
            .map(|target| {
                let result = self
                    .open_collection(actor, target.collection())
                    .and_then(|mut route| route.client().snapshot(target));
                Source { target, result }
            })
            .collect()
    }
}

pub enum Save {
    Committed(Exact),
    Choose(Vec<Collection>),
}

/// An owner edit is signed only after the local destination is unambiguous.
pub struct Edit {
    pub key: Address,
    pub schema: String,
    pub revision: u64,
    pub content: Content,
}

impl Edit {
    pub fn save(
        self,
        catalog: &Catalog,
        network: &Authority,
        owner: &impl Signer,
        explicit: Option<Collection>,
    ) -> Result<Save> {
        let selected = catalog.destination(owner.id(), &self.schema, explicit)?;
        let collection = match selected {
            Destination::Choose(candidates) => return Ok(Save::Choose(candidates)),
            Destination::Selected(collection) => collection,
        };
        let mut route = network.open_collection(owner, collection)?;
        let revision = route.revision();
        let signed = owner.sign(Record {
            item: collection.item(self.key),
            schema: self.schema,
            revision: self.revision,
            content: self.content,
        })?;
        let exact = route.client().submit(revision, signed)?;
        Ok(Save::Committed(exact))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::{Capture, Operation, Source};
    use crypto::Wallet;
    use protocol::resolution::Locator;

    #[test]
    fn limited_opening_keeps_the_selected_scope() -> Result<()> {
        let notes = Collection::named(Id::new()?, "notes");
        let friday = notes.item(Address::of(b"Friday"));
        let mut editor = CircuitLimit::item(friday)?;
        assert_eq!(
            limited_scope(profiles::IDS, Target::Item(friday), &editor)?,
            Scope::item(friday)
        );
        editor
            .capabilities
            .push((Target::Item(friday).submit(), friday.scope()?));
        assert_eq!(
            limited_scope(profiles::IDS, Target::Item(friday), &editor)?,
            Scope::item(friday)
        );

        let saturday = notes.item(Address::of(b"Saturday"));
        editor
            .capabilities
            .push((Target::Item(saturday).read(), saturday.scope()?));
        assert!(limited_scope(profiles::IDS, Target::Item(friday), &editor).is_err());
        editor.capabilities.clear();
        assert_eq!(
            limited_scope(profiles::IDS, Target::Collection(notes), &editor)?,
            Scope::Collection(notes.collection)
        );
        Ok(())
    }

    #[test]
    fn wrong_profile_or_collection_stops_before_lookup() -> Result<()> {
        let actor = Wallet::new()?;
        let notes = Collection::named(actor.id(), "notes");
        let activity = Collection::named(actor.id(), "activity");
        let list = CircuitLimit {
            capabilities: vec![(Target::Collection(activity).read(), activity.scope()?)],
        };
        assert_eq!(
            limited_scope(profiles::IDS, Target::Collection(activity), &list)?,
            Scope::Collection(activity.collection)
        );
        let capture = Capture::new(Source::SdkTrial, 16);
        let trace = capture.action(None, Operation::List, None, Some(actor.id()));
        let network = Authority::local(Wallet::new()?.credential(), "/unused/endpoint".as_ref())?
            .observed(&trace);
        let before = capture.snapshot();
        let append = contributions::limit(activity, &["Append"])?;
        assert!(
            network
                .open_limited_collection(&actor, activity, None, &append)
                .is_err()
        );
        for (target, limit) in [(activity, &list), (notes, &append)] {
            assert!(
                network
                    .open_contributions(&actor, target, None, limit)
                    .is_err()
            );
        }
        let service = Wallet::new()?.credential();
        assert!(
            network
                .channel(&actor, service, profiles::CONTRIBUTIONS)
                .is_err()
        );
        assert!(
            network
                .limited_channel(&actor, service, profiles::CONTRIBUTIONS, &append)
                .is_err()
        );
        let key = Address::of(b"Friday");
        let unrelated = CircuitLimit::item(activity.item(key))?;
        assert!(
            network
                .open_limited_target(&actor, Target::Item(notes.item(key)), None, &unrelated)
                .is_err()
        );
        for limit in [CircuitLimit::lookup(notes)?, list, unrelated] {
            assert!(
                network
                    .open_limited_collection(&actor, notes, None, &limit)
                    .is_err()
            );
        }
        assert_eq!(capture.snapshot(), before);
        Ok(())
    }

    #[test]
    fn provider_pin_checks_the_entire_credential() -> Result<()> {
        let ids = Wallet::new()?.credential();
        let mut resolution = Resolution {
            request: Address::of(b"lookup"),
            credential: Wallet::new()?.credential(),
            credential_revision: 1,
            assignment: None,
            service_revision: 0,
            services: vec![],
        };
        assert!(assignment(&resolution, None).is_err());
        resolution.assignment = Some(Assignment {
            collection: Id::new()?,
            locator: Locator {
                ids,
                access_point: "unused".into(),
            },
            revision: 1,
        });
        assert_eq!(assignment(&resolution, Some(ids))?.locator.ids, ids);
        let previous = Credential {
            key: Wallet::new()?.credential().key,
            ..ids
        };
        assert!(assignment(&resolution, Some(previous)).is_err());
        Ok(())
    }
}
